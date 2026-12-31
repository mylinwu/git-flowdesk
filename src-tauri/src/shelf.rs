//! 搁置与提交暂存区是两个概念。使用原生 refs/stash，在 Git 工作树间共享。
//! 预览绑定目标分支、路径和现场。所有实际恢复按不可变对象 ID 读取。
use crate::{
    commit,
    merge::{self, Outcome, Progress},
    process::*,
    remote,
    repository::*,
    store::*,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::atomic::Ordering};
mod replay;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub path: String,
    pub branch: String,
    pub stamp: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub site: Site,
    pub count: usize,
    pub staged: usize,
    pub untracked: usize,
    pub sensitive: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub oid: String,
    pub slot: usize,
    pub branch: String,
    pub note: String,
    pub created: i64,
    pub automatic: bool,
    #[serde(skip)]
    marker: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Restore {
    pub site: Site,
    pub oid: String,
    pub remove: bool,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub name: String,
    pub before: String,
    pub after: String,
    pub files: Vec<FileChange>,
    pub count: usize,
}
pub fn list(repo: &Repo) -> Res<Vec<Entry>> {
    let output = raw(
        repo.path(),
        ["stash", "list", "-z", "--format=%H%x00%ct%x00%gs"],
    )?
    .success()?;
    if output.stdout.is_empty() {
        return Ok(vec![]);
    }
    let bytes = output.stdout.strip_suffix(&[0]).unwrap_or(&output.stdout);
    let fields: Vec<_> = bytes.split(|b| *b == 0).collect();
    let mut entries = vec![];
    for (slot, chunk) in fields.chunks(3).enumerate() {
        let [oid, ts, line] = chunk else {
            return Err("无法读取搁置记录，请检查 Git 版本。".into());
        };
        let oid = parse_oid(&checked_utf8(oid)?)?.to_owned();
        let line = text(line);
        let (title, body) = line.split_once(": ").unwrap_or(("", &line));
        let branch = title
            .strip_prefix("On ")
            .or_else(|| title.strip_prefix("WIP on "))
            .unwrap_or("")
            .to_owned();
        let automatic = body.starts_with("[FlowDesk:auto:");
        let note = if automatic || body.starts_with("[FlowDesk:save:") {
            body.split_once("] ").map(|(_, n)| n).unwrap_or(body)
        } else {
            body
        };
        let marker = body
            .split_once("] ")
            .map(|(a, _)| format!("{a}]"))
            .unwrap_or_default();
        entries.push(Entry {
            oid,
            slot,
            marker,
            branch,
            note: note.into(),
            created: text(ts).parse().unwrap_or_default(),
            automatic,
        });
    }
    Ok(entries)
}

fn find(repo: &Repo, oid: &str) -> Res<Entry> {
    parse_oid(oid)?;
    list(repo)?
        .into_iter()
        .find(|s| s.oid == oid)
        .ok_or_else(|| "搁置已被移除或变更，请刷新记录。".into())
}

pub fn inspect(repo: &Repo, oid: &str) -> Res<Vec<Part>> {
    find(repo, oid)?;
    let d = repo.path();
    let saved = replay::Saved::read(d, oid)?;
    let mut pairs = vec![
        ("已暂存", saved.head.clone(), saved.index.clone()),
        ("未暂存", saved.index, oid.to_string()),
    ];
    if let Some(extra) = saved.extra {
        let empty = input(d, &["hash-object", "-w", "-t", "tree", "--stdin"], b"")?;
        pairs.push(("未跟踪", empty, extra))
    }
    let mut parts = vec![];
    for (name, before, after) in pairs {
        let mut files = files_between(d, &before, &after)?;
        if !files.is_empty() {
            let count = files.len();
            files.truncate(crate::comparison::MAX_FILES);
            parts.push(Part {
                name: name.to_string(),
                before,
                after,
                files,
                count,
            })
        }
    }
    Ok(parts)
}

// 预检只读取一次状态。真正写入前再核对工作树归属、分支、锁和预览指纹。
fn target_state(repo: &Repo, path: &str) -> Res<commit::Working> {
    let (t, git_dir) = tree_with_git_dir(repo, path)?;
    if t.locked || t.branch.is_empty() || t.oid.is_empty() {
        return Err("工作树已锁定、未关联分支或尚未初始化，请重新选择。".into());
    }
    visible_index(Path::new(path))?;
    let w = commit::read_working(t, &git_dir)?;
    if !w.busy.is_empty() {
        return Err(w.busy);
    }
    if w.files.iter().any(|f| f.status == "U") {
        return Err("请先结束工作树内已有的 Git 操作。".into());
    }
    Ok(w)
}

pub(crate) fn verify(repo: &Repo, site: &Site) -> Res<commit::Working> {
    let w = target_state(repo, &site.path)?;
    let t = get_tree(repo, &site.path)?;
    if t.locked
        || t.branch != site.branch
        || w.branch != site.branch
        || w.stamp != site.stamp
        || w.oid != t.oid
    {
        return Err("预览后工作树、文件或暂存区已经变化，未继续。请刷新后重试。".into());
    }
    Ok(w)
}

pub fn preview(repo: &Repo, tree: &Tree) -> Res<Option<Preview>> {
    if tree.locked || tree.missing {
        return Err("目标工作树不可用或已锁定。".into());
    }
    let w = target_state(repo, &tree.path)?;
    if w.branch != tree.branch || w.oid != tree.oid {
        return Err("目标工作树发生变化，请重新预检。".into());
    }
    if w.files.is_empty() {
        return Ok(None);
    }
    can_save(Path::new(&tree.path), &w, true)?;
    let site = Site {
        path: tree.path.clone(),
        branch: w.branch,
        stamp: w.stamp,
    };
    Ok(Some(Preview {
        site,
        count: w.files.len(),
        staged: w.files.iter().filter(|f| !f.stage.is_empty()).count(),
        untracked: w.files.iter().filter(|f| f.work == "?").count(),
        sensitive: w.files.iter().filter(|f| f.sensitive).count(),
    }))
}

fn can_save(dir: &Path, w: &commit::Working, include: bool) -> Res<()> {
    if !w.busy.is_empty() || w.oid.is_empty() || w.branch.is_empty() {
        return Err("请先结束现有 Git 操作，并确认工作树关联了本地分支。".into());
    }
    if !w.files.iter().any(|f| include || f.work != "?") {
        return Err("没有可搁置的改动，请检查是否需要包含未跟踪文件。".into());
    }
    let root = canonical(dir)?;
    for f in &w.files {
        // 已暂存删除后在同一路径新建的文件，即使被忽略或不选未跟踪文件，
        // Git 也可能在清理索引时将它替换为 HEAD 版本。必须在过滤未跟踪文件前拦截。
        if f.work == "?" && !include && f.stage.is_empty() {
            continue;
        }
        check_file(&f.path)?;
        let path = dir.join(&f.path);
        let exists = path.try_exists().map_err(ioerr)?;
        if f.stage == "D" && (exists || f.work == "?") {
            return Err(format!(
                "{} 已暂存删除，但原路径又有新文件。请先移走新文件或取消暂存删除。",
                f.path
            ));
        }
        if f.status == "U" || path.is_dir() || crate::worktree::is_link(&path) {
            return Err(format!(
                "{} 包含未完成的冲突、目录或链接。请在原工作树处理后再搁置。",
                f.path
            ));
        }
        if exists && !canonical(&path)?.starts_with(&root) {
            return Err("改动指向工作树外部，未搁置。".into());
        }
    }
    Ok(())
}
pub fn save(
    core: &Core,
    repo: &Repo,
    site: &Site,
    note: &str,
    include: bool,
    auto: bool,
) -> Res<Entry> {
    let note = note.trim();
    if note.chars().count() > 160 || note.chars().any(char::is_control) {
        return Err("搁置说明请用不超过 160 个字的一行文本。".into());
    }
    let working = verify(repo, site)?;
    let dir = Path::new(&site.path);
    can_save(dir, &working, include)?;
    let kind = if auto { "auto" } else { "save" };
    let marker = format!("[FlowDesk:{kind}:{}]", token());
    let title = if note.is_empty() {
        "未完成的改动"
    } else {
        note
    };
    let message = format!("{marker} {title}");
    let mut args = vec![
        "stash",
        "push",
        "--quiet",
        "--no-keep-index",
        "-m",
        &message,
    ];
    if include {
        args.push("--include-untracked")
    }
    // stash push -u 内部会用 :/ 清理刚刚保存的未跟踪文件。这里没有用户路径参数，
    // 不能沿用逐文件命令的 GIT_LITERAL_PATHSPECS，否则 Git 会成功退出却留下原文件。
    let mut command = git_command(dir);
    command.env_remove("GIT_LITERAL_PATHSPECS").args(&args);
    let operation = execute(command, None, 90, None)?.success();
    let entry = list(repo)?
        .into_iter()
        .find(|s| s.oid != working.oid && s.marker == marker);
    let Some(entry) = entry else {
        return Err(operation
            .err()
            .unwrap_or_else(|| "没有识别到本次搁置。请检查工作区和搁置列表。".into()));
    };
    core.record(
        repo,
        if auto { "自动搁置" } else { "搁置改动" },
        &format!("{} · {} · {}", site.branch, title, &entry.oid[..8]),
        true,
        "",
        "",
        "",
    );
    if let Err(e) = operation {
        return Err(format!(
            "已创建搁置 {}，清理本地改动时 Git 报错。请先检查原目录和搁置列表。\n{e}",
            &entry.oid[..8]
        ));
    }
    if head(dir) != working.oid
        || git(dir, &["symbolic-ref", "HEAD"])? != local(&site.branch)
        || changes(dir)?.iter().any(|f| include || f.work != "?")
    {
        return Err(format!(
            "已创建搁置 {}，但现场还有其他改动或分支已变化，未继续。请检查工作树。",
            &entry.oid[..8]
        ));
    }
    Ok(entry)
}

pub fn remove(core: &Core, repo: &Repo, oid: &str, slot: usize) -> Res<()> {
    parse_oid(oid)?;
    let all = list(repo)?;
    let entry = all
        .get(slot)
        .filter(|e| e.oid == oid)
        .ok_or("搁置顺序已变化。未删除任何记录，请刷新后确认。")?;
    let reference = format!("stash@{{{slot}}}");
    if git(repo.path(), &["rev-parse", "--verify", &reference])? != oid {
        return Err("搁置引用已变化，取消删除。".into());
    }
    git(repo.path(), &["stash", "drop", "--quiet", &reference])?;
    core.record(
        repo,
        "移除搁置",
        &format!("{} · {}", entry.branch, &oid[..8]),
        true,
        "",
        "",
        "",
    );
    Ok(())
}

pub fn apply(
    core: &Core,
    repo: &Repo,
    req: &Restore,
    approved: &[crate::conflict::Resolution],
    cancel: &Cancel,
    emit: &Progress,
) -> Res<Outcome> {
    emit("verify", "正在核对搁置记录和工作树状态", 5);
    let progress = |phase: &str, message: &str, percent: usize| {
        let progress = match percent {
            94 => 23,
            95 => 45,
            96 => 70,
            98 => 90,
            _ => percent,
        };
        emit(phase, message, progress)
    };
    let out = replay::run(core, repo, req, approved, cancel, &progress)?;
    if out.state != "review" {
        emit("done", &out.message, 100)
    }
    Ok(out)
}

pub struct Update<'a> {
    pub branch: &'a str,
    pub old: &'a str,
    pub new: &'a str,
    pub pull: bool,
    pub preview: Option<&'a Preview>,
}
/// 只在最终写入前短暂清空目标工作树。预检、分支冲突处理、预览与 PR 不碰用户目录。
pub fn advance(
    core: &Core,
    repo: &Repo,
    op: Update<'_>,
    cancel: &Cancel,
    emit: &Progress,
) -> Res<Option<Outcome>> {
    let update = || remote::advance(repo, op.branch, op.old, op.new, op.pull);
    let Some(preview) = op.preview else {
        update()?;
        return Ok(None);
    };
    let site = &preview.site;
    if site.branch != op.branch || get_tree(repo, &site.path)?.oid != op.old {
        return Err("目标分支或工作树发生了变化，未搁置。".into());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("已停止，未修改工作树。".into());
    }
    let action = if op.pull { "拉取" } else { "本地合并" };
    emit(
        "write",
        &format!(
            "正在自动搁置 {} 的 {} 个本地改动",
            site.branch, preview.count
        ),
        92,
    );
    let saved = save(
        core,
        repo,
        site,
        &format!("{action}前的本地改动"),
        true,
        true,
    )?;
    emit(
        "write",
        &format!("已搁置 {}，正在{action}到 {}", &saved.oid[..8], op.branch),
        93,
    );
    let result = update();
    let restore = |expected: &str| -> Res<Outcome> {
        let w = commit::working(repo, &site.path)?;
        if w.branch != site.branch || w.oid != expected || !w.files.is_empty() {
            return Err("更新后工作树有新的改动或已切换分支，未覆盖当前内容。".into());
        }
        let request = Restore {
            oid: saved.oid.clone(),
            site: Site {
                stamp: w.stamp,
                ..site.clone()
            },
            remove: true,
        };
        // 写入已开始，不能让一个迟到的“停止”中断恢复。原搁置直到验证通过才会删除。
        let keep_running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        replay::run(core, repo, &request, &[], &keep_running, emit)
    };
    if let Err(error) = result {
        if head(Path::new(&site.path)) == op.old {
            if let Ok(out) = restore(op.old) {
                return Err(format!("{action}未完成。{}\n{error}", out.message));
            }
        }
        return Err(format!(
            "{action}遇到问题。改动保存在「搁置」{}，请检查分支和工作树后再恢复。\n{error}",
            &saved.oid[..8]
        ));
    }
    let mut outcome = restore(op.new).unwrap_or_else(|e| Outcome {
        state: "partial".into(),
        message: format!("本地改动仍保存在「搁置」{}。\n{e}", &saved.oid[..8]),
        head: op.new.to_string(),
        ..Default::default()
    });
    outcome.needs_recovery = outcome.state != "complete";
    if outcome.needs_recovery {
        outcome.backup_oid = saved.oid;
    }
    outcome.message = format!("{action}已完成。{}", outcome.message);
    Ok(Some(outcome))
}
