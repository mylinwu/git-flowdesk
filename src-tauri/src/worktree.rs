use crate::{process::*, repository::*, store::*};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Create {
    pub kind: String,
    pub base: String,
    pub branch: String,
    pub title: String,
    pub target: String,
    pub share: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub path: String,
    pub branch: String,
    pub notice: String,
}
#[cfg(windows)]
pub fn is_link(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & 0x400 != 0)
}
#[cfg(not(windows))]
pub fn is_link(path: &Path) -> bool {
    path.is_symlink()
}
fn link(source: &Path, target: &Path) -> Res<()> {
    #[cfg(windows)]
    {
        junction::create(source, target).map_err(ioerr)?;
    }
    #[cfg(not(windows))]
    {
        std::os::unix::fs::symlink(source, target).map_err(ioerr)?;
    }
    Ok(())
}
fn unlink(dest: &Path) -> Res<()> {
    if !is_link(dest) {
        return Err("目录不是已登记的链接。".into());
    }
    #[cfg(windows)]
    {
        junction::delete(dest).map_err(ioerr)?;
        // Windows 移除重解析点后还留有一个空目录。只移除该空目录，不递归处理任何内容。
        if dest.try_exists().map_err(ioerr)? {
            if is_link(dest) {
                return Err("依赖目录仍为链接，已停止。".into());
            }
            fs::remove_dir(dest).map_err(|e| {
                format!("已解除依赖共享，空目录暂时无法移除。请确认目录是否被占用。{e}")
            })?;
        }
    }
    #[cfg(not(windows))]
    {
        fs::remove_file(dest).map_err(ioerr)?;
    }
    Ok(())
}
fn share_modules(source: &Path, target: &Path) -> Res<String> {
    let cache = source.join("node_modules");
    let dir = target.join("node_modules");
    if !cache.is_dir() {
        return Err("主工作树没有 node_modules，已跳过依赖关联。".into());
    }
    if dir.symlink_metadata().is_ok() {
        return Err("目标已有 node_modules，已跳过关联。".into());
    }
    if !git(target, &["ls-files", "--", "node_modules"])?.is_empty() {
        return Err("仓库跟踪了依赖目录，未建立链接。".into());
    }
    // check-ignore does not support Git's global literal pathspec flag. The path is constant.
    let mut probe = git_command(target);
    probe
        .env_remove("GIT_LITERAL_PATHSPECS")
        .args(["check-ignore", "-q", "--", "node_modules/"]);
    if execute(probe, None, 15, None)?.code != 0 {
        return Err("请先在 .gitignore 中忽略 node_modules/，避免将链接误提交。".into());
    }
    compatible_manifests(source, target)
        .map_err(|e| format!("{e}，已跳过依赖共享。没有重新安装。"))?;
    let real = canonical(&cache)?;
    if real.starts_with(target) || target.starts_with(&real) {
        return Err("依赖源与工作树路径重叠，未创建共享链接。".into());
    }
    link(&real, &dir)?;
    Ok(path_label(&real))
}

fn compatible_manifests(source: &Path, target: &Path) -> Res<()> {
    for f in [
        "package.json",
        "pnpm-lock.yaml",
        "package-lock.json",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
        "pnpmfile.cjs",
        ".pnpmfile.cjs",
        "pnpm-workspace.yaml",
        ".npmrc",
        ".nvmrc",
    ] {
        let a = source.join(f);
        let b = target.join(f);
        if !(a.exists() || b.exists()) {
            continue;
        }
        if !a.is_file()
            || is_link(&a)
            || !b.is_file()
            || is_link(&b)
            || fs::metadata(&a).map_err(ioerr)?.len() > 32 * 1024 * 1024
            || fs::metadata(&b).map_err(ioerr)?.len() > 32 * 1024 * 1024
            || fs::read(&a).map_err(ioerr)? != fs::read(&b).map_err(ioerr)?
        {
            return Err(format!("{f} 不一致或不可比较"));
        }
    }
    Ok(())
}
pub fn check_sharing(repo: &Repo, dir: &Path, shared: &str) -> Res<()> {
    let dest = dir.join("node_modules");
    if !is_link(&dest) || canonical(&dest)?.as_path() != Path::new(shared) {
        return Err("依赖链接与登记位置不符，请先检查实际目录。".into());
    }
    if canonical(&repo.path().join("node_modules"))?.as_path() != Path::new(shared) {
        return Err("主工作树的依赖目录已改变，建议先解除共享。".into());
    }
    compatible_manifests(repo.path(), dir)
        .map_err(|error| format!("{error}。建议解除共享后再管理依赖。"))
}

pub fn save_info(
    core: &Core,
    r: &Repo,
    mut info: WorkInfo,
    expected: &str,
    share: bool,
) -> Res<()> {
    let dir = Path::new(&info.path);
    let modules = dir.join("node_modules");
    let old = info.shared.clone();
    if old != expected {
        return Err("共享设置有变化，请刷新后重试。".into());
    }
    let attaching = share && old.is_empty();
    let detaching = !share && !old.is_empty();
    let mut unlinked = false;
    if attaching || detaching {
        let tree = get_tree(r, &info.path)?;
        if tree.main || tree.locked || tree.branch != info.branch {
            return Err("工作树无法调整依赖共享。".into());
        }
        no_operation(dir)?;
        if attaching {
            info.shared = share_modules(r.path(), dir)?;
        } else {
            match fs::symlink_metadata(&modules) {
                Ok(_) if is_link(&modules) && canonical(&modules)?.as_path() == Path::new(&old) => {
                    unlink(&modules)?;
                    unlinked = true;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                _ => return Err("现有目录与登记的依赖链接不符，未修改任何内容。".into()),
            }
            info.shared.clear();
        }
    }
    let result = core.update(r, |repo| {
        repo.works.retain(|w| w.path != info.path);
        repo.works.push(info.clone());
    });
    if let Err(e) = result {
        if attaching
            && is_link(&modules)
            && canonical(&modules).as_deref() == Ok(Path::new(&info.shared))
        {
            let _ = unlink(&modules);
        } else if unlinked && modules.symlink_metadata().is_err() {
            let _ = link(Path::new(&old), &modules);
        }
        return Err(format!("保存工作树关联失败，请刷新后检查依赖链接。\n{e}"));
    }
    if attaching || detaching {
        core.record(
            r,
            if attaching {
                "共享依赖"
            } else {
                "解除共享"
            },
            &info.branch,
            true,
            "",
            "",
            "",
        );
    }
    Ok(())
}
fn name_for_dir(s: &str) -> String {
    let clean = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .take(54)
        .collect::<String>();
    format!("{}-{}", clean.trim_end_matches('.'), &digest(s)[..6])
}
/// 用户明确选择“带改动新建分支”时才切换这一处目录。保持原 HEAD 内容，不 stash、不重置索引。
pub fn carry(
    core: &Core,
    r: &Repo,
    path: &str,
    original: &str,
    stamp: &str,
    name: &str,
) -> Res<()> {
    ensure_branch(r.path(), name)?;
    if protected(name) || matches!(name.to_ascii_lowercase().as_str(), "dev" | "test" | "prod") {
        return Err("请选择新的任务分支名。".into());
    }
    if branches(r.path())?
        .iter()
        .any(|b| !b.remote && b.name.eq_ignore_ascii_case(name))
    {
        return Err("分支已存在，请使用一个新的分支名。".into());
    }
    let t = get_tree(r, path)?;
    if t.locked
        || t.oid.is_empty()
        || t.branch != original
        || (!t.branch.is_empty() && !protected(&t.branch))
    {
        return Err("仅支持在主干或游离 HEAD 上带改动创建分支。请刷新后检查所选工作树。".into());
    }
    let cwd = Path::new(path);
    visible_index(cwd)?;
    let before = crate::commit::working(r, path)?;
    if !before.busy.is_empty()
        || before.stamp != stamp
        || before.branch != t.branch
        || before.files.is_empty()
        || before.oid != t.oid
    {
        return Err("原分支或改动已有变化，请刷新后重试。".into());
    }
    let res = git(
        cwd,
        &[
            "switch",
            "--no-track",
            "--no-recurse-submodules",
            "-c",
            name,
            &t.oid,
        ],
    );
    if git(cwd, &["symbolic-ref", "-q", "HEAD"]).unwrap_or_default() != local(name)
        || head(cwd) != t.oid
    {
        return Err(res
            .err()
            .unwrap_or_else(|| "目录状态和预期不同，请刷新确认。".into()));
    }
    let mut info = t.info.unwrap_or_default();
    info.branch = name.to_owned();
    info.path = t.path.clone();
    info.back.clear();
    info.base = if original.is_empty() {
        String::new()
    } else {
        local(original)
    };
    info.base_oid = t.oid.clone();
    info.created = now();
    core.update(r, |repo| {
        repo.works.retain(|v| v.path != path);
        repo.works.push(info);
    })?;
    core.record(
        r,
        "带改动新建分支",
        &format!(
            "{} → {name}",
            if original.is_empty() {
                "游离 HEAD"
            } else {
                original
            }
        ),
        true,
        &t.oid,
        &t.oid,
        "",
    );
    if let Err(e) = res {
        return Err(format!(
            "已切换到 {name}，Git 钩子返回异常。请核对工作区。\n{e}"
        ));
    }
    Ok(())
}
pub fn create(core: &Core, r: &Repo, s: &Create) -> Res<Created> {
    ensure_branch(r.path(), &s.branch)?;
    if protected(&s.branch) {
        return Err("请选择普通任务分支。".into());
    }
    if !s.target.is_empty() {
        ensure_branch(r.path(), &s.target)?;
        if protected(&s.target) {
            return Err("主干受保护，请指定提测分支。".into());
        }
    }
    if !matches!(s.kind.as_str(), "existing" | "temp" | "new") {
        return Err("未识别的工作方式。".into());
    }
    let existing = s.kind == "existing";
    let back = if s.kind == "temp" {
        s.base
            .strip_prefix("refs/heads/")
            .filter(|a| !protected(a) && !matches!(*a, "test" | "dev" | "prod"))
            .ok_or("临时分支需要选择可回合的本地任务分支。")?
    } else {
        ""
    };
    let base_ref = if existing {
        local(&s.branch)
    } else {
        s.base.clone()
    };
    let base = resolve(r.path(), &base_ref)?;
    let trees = list_trees(r)?;
    if let Some(t) = trees
        .iter()
        .find(|t| t.branch.eq_ignore_ascii_case(&s.branch))
    {
        return Err(format!("该分支已经被工作树使用，可直接打开。\n{}", t.path));
    }
    if !existing
        && branches(r.path())?
            .iter()
            .any(|b| !b.remote && b.name.eq_ignore_ascii_case(&s.branch))
    {
        return Err("分支已存在。可以选择「已有分支」。".into());
    }
    let parent = r.workspace()?;
    fs::create_dir_all(&parent).map_err(ioerr)?;
    if is_link(&parent) || canonical(&parent)? != parent {
        return Err("工作树父目录为链接或已重定向，请检查目录。".into());
    }
    let dest = parent.join(name_for_dir(&s.branch));
    if dest.symlink_metadata().is_ok() {
        return Err(format!("目录已存在，未覆盖。\n{}", path_label(&dest)));
    }
    let dst = path_label(&dest);
    if existing {
        git(r.path(), &["worktree", "add", "--", &dst, &s.branch])?;
    } else {
        git(
            r.path(),
            &[
                "worktree",
                "add",
                "--no-track",
                "-b",
                &s.branch,
                "--",
                &dst,
                &base,
            ],
        )?;
    }
    let mut entry = WorkInfo {
        path: dst.clone(),
        title: s.title.trim().to_string(),
        branch: s.branch.clone(),
        base: if existing { String::new() } else { base_ref },
        base_oid: base,
        back: back.into(),
        target: s.target.clone(),
        shared: String::new(),
        created: now(),
    };
    core.update(r, |repo| {
        repo.works.retain(|w| w.path != dst);
        repo.works.push(entry.clone());
    })?;
    let mut notice = String::new();
    if s.share {
        match share_modules(r.path(), &dest) {
            Ok(p) => {
                entry.shared = p;
                if let Err(e) = core.update(r, |repo| {
                    if let Some(w) = repo.works.iter_mut().find(|w| w.path == dst) {
                        w.shared = entry.shared.clone()
                    }
                }) {
                    let _ = unlink(&dest.join("node_modules"));
                    return Err(format!("工作树已创建，记录链接失败。{e}"));
                }
            }
            Err(e) => notice = e,
        }
    }
    core.record(
        r,
        "创建工作树",
        &format!("{} · {}", s.branch, dst),
        true,
        "",
        &entry.base_oid,
        "",
    );
    Ok(Created {
        path: dst,
        branch: s.branch.clone(),
        notice,
    })
}
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub path: String,
    pub branch: String,
    pub head: String,
    pub shared: String,
    pub blocks: Vec<String>,
    pub preserved: String,
}
pub fn inspect(r: &Repo, path: &str) -> Res<Check> {
    let t = get_tree(r, path)?;
    let dir = Path::new(path);
    let mut blocks = vec![];
    if t.main || dir == r.path() {
        blocks.push("主工作树不能移除。".into())
    }
    if t.locked {
        blocks.push("此工作树已锁定。".into())
    }
    if t.branch.is_empty() || t.oid.is_empty() {
        blocks.push("游离 HEAD 或没有提交，先为改动创建保留分支。".into())
    }
    if protected(&t.branch) {
        blocks.push("主干工作树受保护。".into())
    }
    if let Err(e) = no_operation(dir) {
        blocks.push(e)
    }
    if let Err(e) = visible_index(dir) {
        blocks.push(e)
    }
    if dirty(dir)? {
        blocks.push("有未提交、未跟踪或冲突文件，请先处理。".into())
    }
    if git(dir, &["ls-files", "--stage"])?
        .lines()
        .any(|l| l.starts_with("160000 "))
    {
        blocks.push("包含子模块，需在 Git 中单独确认。".into())
    }
    let shared = t
        .info
        .as_ref()
        .map(|i| i.shared.clone())
        .unwrap_or_default();
    let modules = dir.join("node_modules");
    if !shared.is_empty() {
        if !is_link(&modules) || canonical(&modules).ok().as_deref() != Some(Path::new(&shared)) {
            blocks.push("依赖链接与创建时不符，已停止。".into())
        }
    } else if modules.symlink_metadata().is_ok() {
        blocks.push("存在非本工具管理的 node_modules，请先确认目录内容。".into())
    }
    let untracked = raw(dir, ["ls-files", "--others", "--directory", "-z"])?.success()?;
    let mut unknown = vec![];
    for file in untracked
        .stdout
        .split(|b| *b == 0)
        .filter(|x| !x.is_empty())
    {
        let name = checked_utf8(file)?;
        if !shared.is_empty() && name.trim_end_matches('/') == "node_modules" {
            continue;
        }
        unknown.push(name);
        if unknown.len() >= 4 {
            break;
        }
    }
    if !unknown.is_empty() {
        blocks.push(format!(
            "含未托管的本地文件（包括被忽略项）· {}",
            unknown.join("、")
        ))
    }
    let mut preserved = String::new();
    if !t.oid.is_empty() && !t.branch.is_empty() {
        if resolve(dir, &local(&t.branch))? != t.oid {
            blocks.push("分支在检查过程中已改变。".into())
        }
        let back = t.info.as_ref().map(|i| i.back.as_str()).unwrap_or("");
        if !back.is_empty() {
            if resolve(dir, &local(back))
                .is_ok_and(|oid| contains(dir, &t.oid, &oid).unwrap_or(false))
            {
                preserved = back.into()
            } else {
                blocks.push(format!("还有提交未合回 {back}，请先合回来源。"))
            }
        } else {
            let list = branches(dir)?;
            let br = list.iter().find(|b| !b.remote && b.name == t.branch);
            let tracking = br.map(|b| b.upstream.as_str()).unwrap_or_default();
            let base = t.info.as_ref().map(|i| i.base.as_str()).unwrap_or("");
            for b in list.iter().filter(|b| {
                b.remote && b.name == tracking
                    || !base.is_empty() && b.reference == base && b.reference != local(&t.branch)
                    || !b.remote
                        && b.name != t.branch
                        && matches!(b.name.as_str(), "master" | "main" | "dev" | "test" | "prod")
            }) {
                if contains(dir, &t.oid, &b.oid)? {
                    preserved = b.name.clone();
                    break;
                }
            }
            if preserved.is_empty() {
                blocks.push("当前提交尚未推送或合入已知目标。请先保留到另一分支。".into())
            }
        }
    }
    Ok(Check {
        path: t.path,
        branch: t.branch,
        head: t.oid,
        shared,
        blocks,
        preserved,
    })
}
pub fn remove(core: &Core, r: &Repo, path: &str, expected: &str) -> Res<()> {
    let c = inspect(r, path)?;
    if !c.blocks.is_empty() {
        return Err(c.blocks.join("\n"));
    }
    if c.head != expected {
        return Err("工作树有新提交，清理已取消。".into());
    }
    let dest = Path::new(path).join("node_modules");
    if !c.shared.is_empty() {
        unlink(&dest)?;
    }
    let res = git(r.path(), &["worktree", "remove", "--", path]);
    if let Err(e) = res {
        if !c.shared.is_empty() && Path::new(path).is_dir() && !dest.exists() {
            let _ = link(Path::new(&c.shared), &dest);
        }
        return Err(e);
    }
    core.update(r, |repo| repo.works.retain(|w| w.path != path))?;
    core.record(
        r,
        "移除工作树",
        &format!("已保留分支 {}", c.branch),
        true,
        &c.head,
        &c.head,
        "",
    );
    Ok(())
}
