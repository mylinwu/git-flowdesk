use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub type Res<T> = Result<T, String>;
pub type Cancel = Arc<AtomicBool>;
pub const MAX: usize = 12 * 1024 * 1024;

pub fn digest(input: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(input))
}
pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches(['\n', '\r'])
        .to_string()
}
pub fn checked_utf8(bytes: &[u8]) -> Res<String> {
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "路径或输出包含非 UTF-8 字节，为避免误操作已停止。".into())
}
pub fn token() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn path_str(p: &Path) -> Res<&str> {
    p.to_str().ok_or_else(|| "文件路径无法转换成文本。".into())
}
pub fn path_label(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches("//?/")
        .to_string()
}
pub fn canonical(p: &Path) -> Res<PathBuf> {
    let p = p
        .canonicalize()
        .map_err(|e| format!("目录不可访问 · {e}"))?;
    Ok(PathBuf::from(path_label(&p)))
}
pub fn ioerr(e: std::io::Error) -> String {
    e.to_string()
}
pub fn hide(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
}
fn redact_addresses(mut rest: &str) -> String {
    let mut result = String::new();
    while let Some(start) = rest.find("://") {
        let prefix = &rest[..start];
        result.push_str(&rest[..start + 3]);
        rest = &rest[start + 3..];
        let allowed = prefix
            .rsplit(|c: char| !c.is_ascii_alphabetic())
            .next()
            .unwrap_or_default();
        if !matches!(
            allowed.to_ascii_lowercase().as_str(),
            "https" | "http" | "ssh" | "git"
        ) {
            continue;
        }
        let end = rest
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '\'' | '"' | '<' | '>' | '(' | ')' | '，' | '。')
            })
            .unwrap_or(rest.len());
        let address = &rest[..end];
        let visible = address.split(['?', '#']).next().unwrap_or_default();
        let authority = visible.split('/').next().unwrap_or_default();
        result.push_str(&visible[authority.rfind('@').map_or(0, |n| n + 1)..]);
        rest = &rest[end..];
    }
    result.push_str(rest);
    result
}

pub fn clean_error(s: &str) -> String {
    let mut out = String::new();
    for line in s.lines().take(10) {
        let line = redact_addresses(line);
        if !out.is_empty() {
            out.push('\n');
        }
        if crate::agent::check_prompt(&line).is_err() {
            out.push_str("已隐藏可能包含凭据的输出。");
        } else {
            out.extend(line.chars().take(350));
        }
    }
    out
}

#[derive(Debug)]
pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}
impl Output {
    pub fn string(&self) -> String {
        text(&self.stdout)
    }
    pub fn err(&self) -> String {
        let e = text(&self.stderr);
        let msg = if e.trim().is_empty() {
            self.string()
        } else {
            e
        };
        if msg.is_empty() {
            return format!("进程退出，代码 {}", self.code);
        }
        clean_error(&msg)
    }
    pub fn success(self) -> Res<Self> {
        if self.code == 0 {
            Ok(self)
        } else {
            Err(self.err())
        }
    }
}
fn collect(mut r: impl Read) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut buf = [0u8; 16384];
    let mut overflow = false;
    while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
            break;
        }
        if out.len() + n <= MAX {
            out.extend_from_slice(&buf[..n])
        } else {
            overflow = true
        }
    }
    (out, overflow)
}

pub fn execute(
    mut cmd: Command,
    stdin: Option<&[u8]>,
    timeout: u64,
    cancel: Option<&Cancel>,
) -> Res<Output> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err("已停止操作。".into());
    }
    hide(&mut cmd);
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 {} · {e}", cmd.get_program().to_string_lossy()))?;
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let o = thread::spawn(move || collect(out));
    let e = thread::spawn(move || collect(err));
    if let Some(content) = stdin {
        let mut pipe = child.stdin.take().unwrap();
        let data = content.to_vec();
        thread::spawn(move || {
            let _ = pipe.write_all(&data);
        });
    }
    let start = Instant::now();
    let code = loop {
        if let Some(status) = child.try_wait().map_err(ioerr)? {
            break status.code().unwrap_or(-1);
        }
        let stop = cancel.is_some_and(|c| c.load(Ordering::Relaxed));
        if stop || start.elapsed() > Duration::from_secs(timeout) {
            #[cfg(windows)]
            {
                let mut t = Command::new("taskkill.exe");
                hide(&mut t);
                let _ = t
                    .args(["/pid", &child.id().to_string(), "/t", "/f"])
                    .output();
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err(if stop {
                "操作已停止。".into()
            } else {
                format!("等待进程超过 {timeout} 秒，已停止。请刷新状态后重试。")
            });
        }
        thread::sleep(Duration::from_millis(
            if start.elapsed().as_millis() < 160 {
                8
            } else {
                35
            },
        ));
    };
    let (stdout, too_long) = o.join().map_err(|_| "读取输出失败")?;
    let (stderr, _) = e.join().map_err(|_| "读取错误信息失败")?;
    if too_long {
        return Err("输出超过 12 MB，请缩小文件范围或在编辑器内查看。".into());
    }
    Ok(Output {
        code,
        stdout,
        stderr,
    })
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&paths).filter(|p| p.is_absolute()) {
        let f = dir.join(name);
        if (!cfg!(windows) || f.extension().is_some()) && f.is_file() {
            return Some(f);
        }
        #[cfg(windows)]
        if f.extension().is_none() && f.with_extension("exe").is_file() {
            return Some(f.with_extension("exe"));
        }
    }
    None
}
fn git_binary() -> &'static Path {
    static GIT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    GIT.get_or_init(|| find_program("git").unwrap_or_else(|| PathBuf::from("git")))
}
// Git for Windows 的 cmd/git.exe 是启动器。高频本地查询可直接使用同一套安装
// 里的原生程序。提交、合并、钩子、联网仍经过系统安装的常规入口。
fn query_binary() -> &'static Path {
    static NATIVE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    NATIVE.get_or_init(|| {
        let path = git_binary();
        #[cfg(windows)]
        if let Some(bin) = path.parent() {
            if bin.ends_with("cmd") {
                if let Some(root) = bin.parent() {
                    let real = root.join("mingw64/bin/git.exe");
                    if real.is_file() && root.join("mingw64/libexec/git-core").is_dir() {
                        return real;
                    }
                }
            }
        }
        path.to_path_buf()
    })
}
pub fn git_command(dir: &Path) -> Command {
    command_at(dir, git_binary())
}
fn command_at(dir: &Path, binary: &Path) -> Command {
    let mut c = Command::new(binary);
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            c.env_remove(k);
        }
    }
    c.current_dir(dir)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "Never")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .args([
            "--no-pager",
            "-c",
            "color.ui=false",
            "-c",
            "core.quotePath=false",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "log.showSignature=false",
            "-c",
            "i18n.logOutputEncoding=utf-8",
        ]);
    c
}
pub fn raw<I, S>(dir: &Path, args: I) -> Res<Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut args = args.into_iter().peekable();
    let fast = args
        .peek()
        .and_then(|k| k.as_ref().to_str())
        .is_some_and(|k| {
            matches!(
                k,
                "rev-parse"
                    | "rev-list"
                    | "merge-base"
                    | "for-each-ref"
                    | "diff"
                    | "ls-files"
                    | "status"
                    | "log"
                    | "config"
                    | "check-ref-format"
                    | "symbolic-ref"
                    | "reflog"
                    | "show-ref"
            )
        });
    let mut c = command_at(dir, if fast { query_binary() } else { git_binary() });
    c.args(args);
    execute(c, None, 90, None)
}
pub fn git(dir: &Path, args: &[&str]) -> Res<String> {
    Ok(raw(dir, args)?.success()?.string())
}
pub fn input(dir: &Path, args: &[&str], buf: &[u8]) -> Res<String> {
    let mut c = git_command(dir);
    c.args(args);
    Ok(execute(c, Some(buf), 90, None)?.success()?.string())
}
pub fn parse_oid(id: &str) -> Res<&str> {
    if matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit()) {
        Ok(id)
    } else {
        Err("提交标识不正确。".into())
    }
}
pub fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "--verify", "HEAD"]).unwrap_or_default()
}
pub fn resolve(dir: &Path, reference: &str) -> Res<String> {
    if !reference.starts_with("refs/heads/") && !reference.starts_with("refs/remotes/") {
        return Err("请选择本地分支或远程跟踪分支。".into());
    }
    git(dir, &["check-ref-format", reference])?;
    let id = git(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
    )?;
    parse_oid(&id)?;
    Ok(id)
}
pub fn contains(dir: &Path, commit: &str, target: &str) -> Res<bool> {
    let p = raw(
        dir,
        [
            "merge-base",
            "--is-ancestor",
            parse_oid(commit)?,
            parse_oid(target)?,
        ],
    )?;
    match p.code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(p.err()),
    }
}
pub fn ensure_branch(dir: &Path, name: &str) -> Res<()> {
    if name.starts_with('-')
        || name.starts_with("refs/")
        || name == "HEAD"
        || name.trim() != name
        || name.is_empty()
        || name.starts_with('@')
        || name.contains('\0')
    {
        return Err("分支名不合法。".into());
    }
    git(dir, &["check-ref-format", &format!("refs/heads/{name}")])
        .map_err(|_| "请使用 Git 支持的分支名。".to_string())?;
    Ok(())
}
pub fn local(name: &str) -> String {
    format!("refs/heads/{name}")
}
pub fn protected(name: &str) -> bool {
    ["master", "main"]
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name))
}
pub fn no_operation(dir: &Path) -> Res<()> {
    operation(dir, false)
}
pub fn operation(dir: &Path, allow_merge: bool) -> Res<()> {
    let gd = git(dir, &["rev-parse", "--absolute-git-dir"])?;
    if let Some(state) = operation_at(Path::new(&gd), allow_merge) {
        return Err(operation_error(state));
    }
    Ok(())
}
pub fn operation_error(state: &str) -> String {
    format!("工作树存在未结束的 Git 操作（{state}）。请先在原目录处理。")
}
pub fn operation_at(git_dir: &Path, allow_merge: bool) -> Option<&'static str> {
    [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-merge",
        "rebase-apply",
        "sequencer",
        "BISECT_LOG",
        "MERGE_AUTOSTASH",
        "index.lock",
    ]
    .into_iter()
    .find(|state| !(allow_merge && *state == "MERGE_HEAD") && git_dir.join(state).exists())
}
pub fn verify_head(dir: &Path, expected: &str) -> Res<()> {
    if head(dir) != expected {
        return Err("分支已更新。请刷新后重新确认。".into());
    }
    Ok(())
}
pub fn check_file(path: &str) -> Res<()> {
    if path.is_empty()
        || path.contains(['\0', '\\', ':'])
        || path.split('/').any(|c| {
            c == ".."
                || c == "."
                || c.is_empty()
                || c.trim_end_matches([' ', '.']).eq_ignore_ascii_case(".git")
        })
    {
        return Err("文件超出允许范围。".into());
    }
    Ok(())
}
pub fn dirty(dir: &Path) -> Res<bool> {
    Ok(!git(
        dir,
        &[
            "status",
            "--porcelain",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ],
    )?
    .is_empty())
}

// Git status 有意跳过这两种索引标记。更新已检出的目标、清理目录前不能把它们当作干净文件。
pub fn visible_index(dir: &Path) -> Res<()> {
    let files = raw(dir, ["ls-files", "-v", "-z"])?.success()?;
    if let Some(path) = files.stdout.split(|b| *b == 0).find(|entry| {
        entry
            .first()
            .is_some_and(|c| *c == b'S' || c.is_ascii_lowercase())
    }) {
        let file = checked_utf8(path.get(2..).unwrap_or_default())?;
        return Err(format!("Git 跳过了部分文件的检查（如 {file}）。请先确认稀疏检出、skip-worktree 或 assume-unchanged 设置，已保留工作树。"));
    }
    Ok(())
}
