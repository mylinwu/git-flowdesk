use crate::{process::*, store::*};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
    thread,
};

pub const PROVIDERS: [(&str, &str, &str); 4] = [
    ("codex", "Codex CLI", "gpt-6-luna"),
    ("claude", "Claude Code", "haiku"),
    ("droid", "Factory CLI", "gpt-6-luna"),
    ("qodercli", "Qoder CLI", "DeepSeek-Flash"),
];
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub path: String,
    pub model: String,
    pub detected: bool,
    pub status: String,
}
fn lookup(key: &str, conf: &AgentConfig) -> Option<PathBuf> {
    if let Some(s) = conf.binaries.get(key).filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(s);
        return p.is_file().then_some(p);
    }
    #[cfg(not(windows))]
    if let Some(p) = find_program(key) {
        return Some(p);
    }
    let suffix=match key{
 "codex"=>"node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe",
 "claude"=>"node_modules/@anthropic-ai/claude-code/bin/claude.exe",
 "qodercli"=>"node_modules/@qoder-ai/qodercli/bundle/qodercli.js",
 _=>return find_program(key)
 };
    for root in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if !root.is_absolute() {
            continue;
        }
        let native = root.join(key).with_extension("exe");
        if native.is_file() {
            return Some(native);
        }
        let p = root.join(suffix);
        if p.is_absolute() && p.is_file() {
            return Some(p);
        }
    }
    None
}
pub fn validate(c: &AgentConfig) -> Res<()> {
    if !PROVIDERS.iter().any(|a| a.0 == c.provider) {
        return Err("未识别的 AI 服务。".into());
    }
    for value in c.models.values() {
        if value.len() > 120
            || value.starts_with('-')
            || value.chars().any(|x| x.is_whitespace() || x.is_control())
        {
            return Err("模型名称不正确。".into());
        }
    }
    for (key, f) in &c.binaries {
        if f.trim().is_empty() {
            continue;
        }
        let p = Path::new(f);
        if !p.is_absolute() || !p.is_file() {
            return Err("请指定已安装的本机 CLI 文件。".into());
        }
        let stem = p.file_stem().and_then(|a| a.to_str()).unwrap_or("");
        if !stem.eq_ignore_ascii_case(key)
            || !matches!(
                p.extension().and_then(|s| s.to_str()),
                Some("exe") | Some("js")
            ) && (cfg!(windows) || p.extension().is_some())
        {
            return Err(format!("请选择 {key} 的原生可执行文件或 JS 入口。"));
        }
    }
    Ok(())
}
fn program(p: &Path) -> Res<Command> {
    if p.extension().is_some_and(|s| s == "js") {
        let mut c = Command::new(find_program("node").ok_or("需要 Node.js 运行此 CLI")?);
        c.arg(p);
        Ok(c)
    } else {
        Ok(Command::new(p))
    }
}
fn auth(key: &str, path: &Path, cwd: &Path) -> Res<String> {
    let mut c = program(path)?;
    c.current_dir(cwd);
    match key {
        "codex" => {
            c.args(["login", "status"]);
        }
        "claude" => {
            c.args(["auth", "status", "--json"]);
        }
        "qodercli" => {
            c.args(["status", "-o", "json"]);
        }
        _ => return Ok("待验证".into()),
    };
    let out = execute(c, None, 18, None)?;
    let ok = if key == "codex" {
        out.code == 0
            && (out.string() + &text(&out.stderr))
                .to_lowercase()
                .contains("logged in")
    } else {
        let v = serde_json::from_slice::<serde_json::Value>(&out.stdout)
            .map_err(|_| "未返回登录状态")?;
        v[if key == "claude" {
            "loggedIn"
        } else {
            "logged_in"
        }]
        .as_bool()
        .unwrap_or(false)
    };
    Ok(if ok { "已登录" } else { "未登录" }.into())
}
pub fn providers(core: &Core, check: bool) -> Res<Vec<Provider>> {
    let conf = core.store()?.agent;
    Ok(thread::scope(|s| {
        let mut jobs = vec![];
        for (key, name, model) in PROVIDERS {
            let conf = &conf;
            jobs.push(s.spawn(move || {
                let path = lookup(key, conf);
                Provider {
                    id: key.into(),
                    name: name.into(),
                    model: model.into(),
                    detected: path.is_some(),
                    status: match &path {
                        None => "未发现".into(),
                        Some(p) if check => auth(key, p, &core.home).unwrap_or("状态未知".into()),
                        _ => "已安装".into(),
                    },
                    path: path.map(|p| path_label(&p)).unwrap_or_default(),
                }
            }))
        }
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    }))
}
pub fn login(core: &Core, key: &str) -> Res<()> {
    if !PROVIDERS.iter().any(|p| p.0 == key) {
        return Err("未知 CLI".into());
    }
    let bin = lookup(key, &core.store()?.agent).ok_or("未发现 CLI")?;
    let mut c = program(&bin)?;
    c.current_dir(&core.home);
    match key {
        "claude" => {
            c.args(["auth", "login"]);
        }
        "droid" => {}
        _ => {
            c.arg("login");
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x10);
    }
    let mut child = c.spawn().map_err(ioerr)?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn sensitive(path: &str) -> bool {
    let filename = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    filename.starts_with(".env")
        || [
            "id_rsa",
            "id_ed25519",
            ".npmrc",
            ".netrc",
            "credentials",
            "credentials.json",
            ".pypirc",
            "id_ecdsa",
            "secrets.json",
            "secrets.yml",
            "secrets.yaml",
            "service-account.json",
            ".git-credentials",
            ".yarnrc",
            ".yarnrc.yml",
            "auth.json",
        ]
        .contains(&filename.as_str())
        || [".p12", ".pfx", ".pem", ".key", ".jks"]
            .iter()
            .any(|x| filename.ends_with(x))
}
// 这是额外的拦截层，不能替代项目自己的敏感信息审查。
pub fn check_prompt(s: &str) -> Res<()> {
    let blocked = s.lines().any(|line| {
        (line.contains("-----BEGIN ") && line.contains("PRIVATE KEY-----"))
            || [
                "ghp_",
                "github_pat_",
                "sk-proj-",
                "sk-ant-",
                "xoxb-",
                "xoxp-",
            ]
            .iter()
            .any(|mark| {
                line.split_once(mark).is_some_and(|(_, tail)| {
                    tail.bytes()
                        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                        .count()
                        > 18
                })
            })
            || line.contains("Authorization: Bearer ")
                && line
                    .split_once("Bearer ")
                    .is_some_and(|(_, v)| v.trim().len() > 24)
    });
    if blocked {
        return Err("内容中检测到可能的密钥或令牌，未发送给 AI。请排除相关文件或手动处理。".into());
    }
    Ok(())
}
pub const AI_DISABLED: &str = "此仓库已关闭 AI。请手动处理，或在「设置 → AI」中为此仓库开启。";
pub fn ask(core: &Core, repo: &Repo, prompt: &str, cancel: &Cancel) -> Res<String> {
    // 每批数据在启动 CLI 之前都重新核实仓库授权，避免依赖可能已过时的 WebView 设置。
    let state = core.store()?;
    if repo.prefs.ai_disabled
        || !state
            .repos
            .iter()
            .any(|r| r.id == repo.id && !r.prefs.ai_disabled)
    {
        return Err(AI_DISABLED.into());
    }
    check_prompt(prompt)?;
    let conf = state.agent;
    validate(&conf)?;
    let key = conf.provider.as_str();
    let bin = lookup(key, &conf).ok_or("未发现选中的 CLI，请打开设置选择本机已安装的工具。")?;
    let default = PROVIDERS.iter().find(|p| p.0 == key).ok_or("未知 CLI")?.2;
    let model = conf
        .models
        .get(key)
        .filter(|s| !s.is_empty())
        .map(|s| s.as_str())
        .unwrap_or(default);
    let scratch = core.home.join("sessions").join(token());
    std::fs::create_dir_all(&scratch).map_err(ioerr)?;
    let mut cmd = program(&bin)?;
    cmd.current_dir(&scratch);
    let out_path = scratch.join("answer.txt");
    let run = || -> Res<String> {
        let mut stdin = Some(prompt.as_bytes());
        match key {
            "codex" => {
                cmd.args([
                    "exec",
                    "--skip-git-repo-check",
                    "--ephemeral",
                    "--ignore-user-config",
                    "--no-read-memories",
                    "--no-subagents",
                    "--web-search",
                    "disabled",
                    "-m",
                    model,
                    "--effort",
                    "low",
                    "-s",
                    "read-only",
                    "--color",
                    "never",
                    "-o",
                ])
                .arg(&out_path)
                .arg("-");
            }
            "claude" => {
                cmd.args([
                    "-p",
                    "--model",
                    model,
                    "--no-session-persistence",
                    "--tools",
                    "",
                    "--strict-mcp-config",
                    "--setting-sources",
                    "",
                    "--output-format",
                    "text",
                ]);
            }
            "qodercli" => {
                cmd.args([
                    "-p",
                    "--model",
                    model,
                    "--tools",
                    "",
                    "--strict-mcp-config",
                    "--no-session-persistence",
                    "--output-format",
                    "text",
                ]);
            }
            "droid" => {
                std::fs::write(scratch.join("input.txt"), prompt).map_err(ioerr)?;
                cmd.args([
                    "exec",
                    "--no-cloud-sync",
                    "--disable-builtin-skills",
                    "-m",
                    model,
                    "-r",
                    "low",
                    "-o",
                    "text",
                    "--only-tools",
                    "Read",
                    "-f",
                    "input.txt",
                ]);
                stdin = None;
            }
            _ => return Err("未知工具。".into()),
        }
        let o = execute(cmd, stdin, 180, Some(cancel))?;
        if o.code != 0 {
            return Err(format!(
                "{} 调用失败（{}）。请在设置里检查登录、额度及模型。",
                key, o.code
            ));
        }
        let s = if key == "codex" {
            std::fs::read_to_string(&out_path).map_err(ioerr)?
        } else {
            checked_utf8(&o.stdout)?
        };
        if s.trim().is_empty() {
            return Err("模型没有返回内容。".into());
        }
        Ok(s.trim().to_string())
    };
    let result = run();
    for p in ["input.txt", "answer.txt"] {
        let _ = std::fs::remove_file(scratch.join(p));
    }
    let _ = std::fs::remove_dir(&scratch);
    result
}
