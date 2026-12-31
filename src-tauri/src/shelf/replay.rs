//! 将 Git stash 的两个内容层分别移到新 HEAD 上。候选树和冲突解决都在
//! 对象库与独立索引完成，读到的工作区再次校验后才会交给原生 stash apply。
use super::*;
use crate::{
    agent,
    conflict::{self, Resolution},
};
use std::{collections::BTreeMap, fs, path::PathBuf};

pub(super) struct Saved {
    pub head: String,
    pub index: String,
    pub extra: Option<String>,
}
impl Saved {
    pub fn read(dir: &Path, oid: &str) -> Res<Self> {
        parse_oid(oid)?;
        let value = git(dir, &["rev-list", "-1", "--parents", oid])?;
        let ids: Vec<_> = value.split_whitespace().collect();
        if !matches!(ids.len(), 3 | 4) || ids[0] != oid {
            return Err("不是可识别的 Git 搁置对象。".into());
        }
        Ok(Self {
            head: parse_oid(ids[1])?.into(),
            index: parse_oid(ids[2])?.into(),
            extra: ids.get(3).map(|s| s.to_string()),
        })
    }
}
fn tree(d: &Path, id: &str) -> Res<String> {
    let t = git(d, &["rev-parse", "--verify", &format!("{id}^{{tree}}")])?;
    Ok(parse_oid(&t)?.into())
}
fn object(d: &Path, t: &str, parents: &[&str]) -> Res<String> {
    let mut args = vec![
        "-c",
        "user.name=FlowDesk",
        "-c",
        "user.email=local@example.invalid",
        "-c",
        "commit.gpgSign=false",
        "commit-tree",
        t,
    ];
    for id in parents {
        args.extend(["-p", *id]);
    }
    let oid = input(d, &args, b"FlowDesk: local stash replay\n")?;
    Ok(parse_oid(&oid)?.into())
}

struct Index(PathBuf);
impl Drop for Index {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn update(d: &Path, tree: &str, changes: Vec<u8>) -> Res<String> {
    if changes.is_empty() {
        return Ok(tree.into());
    }
    let git_dir = git(d, &["rev-parse", "--absolute-git-dir"])?;
    let path = Path::new(&git_dir).join(format!("flowdesk-{}.index", token()));
    if path.try_exists().map_err(ioerr)? {
        return Err("隔离索引重名，请重试。".into());
    }
    let temp = Index(path);
    let run = |args: &[&str], data: Option<&[u8]>| -> Res<String> {
        let mut command = git_command(d);
        command.env("GIT_INDEX_FILE", &temp.0).args(args);
        Ok(execute(command, data, 90, None)?.success()?.string())
    };
    run(&["read-tree", tree], None)?;
    run(&["update-index", "-z", "--index-info"], Some(&changes))?;
    let id = run(&["write-tree"], None)?;
    Ok(parse_oid(&id)?.into())
}

#[derive(Clone)]
struct Blob {
    path: String,
    mode: String,
    oid: String,
}
fn blobs(d: &Path, t: &str) -> Res<Vec<Blob>> {
    let out = raw(d, ["ls-tree", "-rz", "--full-tree", t])?.success()?;
    let mut entries = Vec::new();
    for row in out.stdout.split(|b| *b == 0).filter(|row| !row.is_empty()) {
        let text = checked_utf8(row)?;
        let (meta, name) = text.split_once('\t').ok_or("无法解析未跟踪文件。")?;
        check_file(name)?;
        let fields = meta.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 3 || fields[1] != "blob" || !matches!(fields[0], "100644" | "100755") {
            return Err("未跟踪文件中含有符号链接、子模块或特殊文件。原搁置已保留。".into());
        }
        entries.push(Blob {
            path: name.into(),
            mode: fields[0].into(),
            oid: parse_oid(fields[2])?.into(),
        });
    }
    Ok(entries)
}
fn add_edit(edits: &mut Vec<u8>, mode: &str, oid: &str, path: &str) {
    edits.extend(format!("{mode} {oid}\t{path}\0").as_bytes())
}
fn safe_name(d: &Path, path: &str) -> Res<()> {
    check_file(path)?;
    if path
        .split('/')
        .next()
        .is_some_and(|n| n.eq_ignore_ascii_case("node_modules"))
        && crate::worktree::is_link(&d.join("node_modules"))
    {
        return Err("搁置包含共享依赖路径，请断开共享后再试。".into());
    }
    let mut parent = d.to_path_buf();
    let mut parts = path.split('/').peekable();
    while let Some(name) = parts.next() {
        parent.push(name);
        if crate::worktree::is_link(&parent) || parts.peek().is_some() && parent.is_file() {
            return Err(format!("{path} 与已有文件或链接相交。未覆盖原内容。"));
        }
    }
    Ok(())
}

struct Extra {
    untracked: Vec<Blob>,
    tracked: String,
    extra: Option<String>,
}
// 对同名新增按 add/add 冲突处理，其他新文件仍交给 stash 第三个父提交，以保留未跟踪状态。
fn separate(d: &Path, saved: &Saved, work: &str) -> Res<Extra> {
    let mut extra = Extra {
        untracked: vec![],
        tracked: work.into(),
        extra: saved.extra.clone(),
    };
    if let Some(u) = &saved.extra {
        let mut edits = vec![];
        let mut removals = vec![];
        for file in blobs(d, u)? {
            let name = &file.path;
            safe_name(d, name)?;
            if fs::symlink_metadata(d.join(name)).is_err() {
                extra.untracked.push(file);
                continue;
            }
            if !d.join(name).is_file()
                || raw(d, ["ls-files", "--error-unmatch", "--", name])?.code != 0
            {
                return Err(format!(
                    "{name} 已在目录中存在，未覆盖它。请移走同名文件后再恢复。"
                ));
            }
            if !git(d, &["ls-tree", "-z", work, "--", name])?.is_empty() {
                return Err(format!(
                    "{name} 同时存在于搁置的两个版本中，请使用 Git 检查。"
                ));
            }
            add_edit(&mut edits, &file.mode, &file.oid, name);
            add_edit(&mut removals, "0", &"0".repeat(file.oid.len()), name);
        }
        if !edits.is_empty() {
            extra.tracked = update(d, work, edits)?;
            extra.extra = if extra.untracked.is_empty() {
                None
            } else {
                Some(object(d, &update(d, u, removals)?, &[])?)
            };
        }
    }
    Ok(extra)
}

struct Layer {
    tree: String,
    files: Vec<conflict::FileDraft>,
    modes: Vec<String>,
}
fn merge_layer(d: &Path, base: &str, updated: &str, saved: &str) -> Res<Layer> {
    let direct = if updated == base || updated == saved {
        Some(saved)
    } else if saved == base {
        Some(updated)
    } else {
        None
    };
    if let Some(t) = direct {
        return Ok(Layer {
            tree: t.into(),
            files: vec![],
            modes: vec![],
        });
    }
    let result = raw(
        d,
        [
            "-c",
            "merge.conflictStyle=diff3",
            "-c",
            "rerere.enabled=false",
            "merge-tree",
            "--write-tree",
            "--no-messages",
            "-z",
            &format!("--merge-base={base}"),
            updated,
            saved,
        ],
    )?;
    if !matches!(result.code, 0 | 1) {
        return Err(format!(
            "无法预演搁置恢复。请确认 Git 支持 merge-tree --merge-base。\n{}",
            result.err()
        ));
    }
    let mut parts = result.stdout.split(|b| *b == 0);
    let tree = parse_oid(&checked_utf8(parts.next().unwrap_or_default())?)?.to_string();
    let mut stages = BTreeMap::<String, (String, Vec<String>)>::new();
    for bytes in parts.take_while(|x| !x.is_empty()) {
        let line = checked_utf8(bytes)?;
        let (meta, name) = line.split_once('\t').ok_or("无法读取搁置冲突。")?;
        check_file(name)?;
        if agent::sensitive(name) {
            return Err(format!("{name} 可能包含凭据，未交给 AI。"));
        }
        let fields = meta.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 3 || !matches!(fields[0], "100644" | "100755") {
            return Err(format!("不自动解决 {name} 的特殊文件冲突。"));
        }
        let record = stages
            .entry(name.into())
            .or_insert_with(|| (fields[0].into(), vec![]));
        if record.0 != fields[0] {
            return Err(format!("{name} 的文件模式也发生变化，无法安全自动合并。"));
        }
        record.1.push(fields[2].into());
    }
    if result.code == 1 && stages.is_empty() {
        return Err("搁置存在无法安全定位的冲突。".into());
    }
    let mut layer = Layer {
        tree,
        files: vec![],
        modes: vec![],
    };
    for (name, (mode, stages)) in stages {
        if stages != ["1", "2", "3"] && stages != ["2", "3"] {
            return Err(format!("{name} 涉及删除或重命名冲突，已暂停自动恢复。"));
        }
        let content = raw(d, ["cat-file", "blob", &format!("{}:{name}", layer.tree)])?
            .success()?
            .stdout;
        if content.len() > 2_000_000 || content.contains(&0) {
            return Err(format!("{name} 是二进制或过大的冲突文件。"));
        }
        layer
            .files
            .push(conflict::split(&name, &checked_utf8(&content)?)?);
        layer.modes.push(mode)
    }
    Ok(layer)
}
struct Replay<'a> {
    core: &'a Core,
    repo: &'a Repo,
    dir: &'a Path,
    approved: &'a [Resolution],
    cancel: &'a Cancel,
    emit: &'a Progress<'a>,
}
impl Replay<'_> {
    fn layer(&self, label: &str, layer: Layer, out: &mut Outcome) -> Res<Option<String>> {
        if layer.files.is_empty() {
            return Ok(Some(layer.tree));
        }
        let count = conflict::blocks(&layer.files).len();
        (self.emit)(
            "ai",
            &format!(
                "恢复{label}，正在处理 {} 个文件的 {count} 处冲突",
                layer.files.len()
            ),
            95,
        );
        let context=format!("恢复 Git 搁置的{label}。目标是刚刚更新的代码，来源是用户尚未提交的本地修改。请同时保留用户意图和更新后的修复。");
        let mut result = merge::propose(
            self.core,
            self.repo,
            &layer.files,
            self.approved,
            &context,
            self.cancel,
        )?;
        for answer in &mut result.answers {
            answer.layer = label.into();
        }
        out.answers.extend(result.answers);
        if result.review {
            out.state = "review".into();
            out.message = "请集中确认 AI 的冲突处理结果。改动尚未写回，原搁置仍保留。".into();
            // 先在独立索引中推演两层，确保不同文件的冲突只需一次确认。
            // 若建议中有冲突标记，不能使用它构建下一层。
            if result
                .resolutions
                .iter()
                .any(|r| conflict::validate_code(&r.code).is_err())
            {
                out.message =
                    format!("恢复{label}的建议包含无效代码，请修正后继续。原搁置仍保留。");
                return Ok(None);
            }
        }
        let mut changes = vec![];
        for (file, mode) in layer.files.iter().zip(layer.modes) {
            let content = conflict::render(file, &result.resolutions)?;
            let oid = input(
                self.dir,
                &["hash-object", "-w", "--stdin"],
                content.as_bytes(),
            )?;
            add_edit(&mut changes, &mode, parse_oid(&oid)?, &file.path);
            let verb = if out.state == "review" {
                "已生成建议"
            } else {
                "已解决"
            };
            (self.emit)("resolved", &format!("{verb} · {label} · {}", file.path), 96)
        }
        Ok(Some(update(self.dir, &layer.tree, changes)?))
    }
}

fn check_updates(d: &Path, head: &str, tree: &str) -> Res<()> {
    if head == tree {
        return Ok(());
    }
    let diff = raw(
        d,
        [
            "diff",
            "--raw",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            head,
            tree,
            "--",
        ],
    )?
    .success()?;
    let mut parts = diff.stdout.split(|b| *b == 0).filter(|v| !v.is_empty());
    while let Some(meta) = parts.next() {
        let name = checked_utf8(parts.next().ok_or("无法核对恢复路径。")?)?;
        let meta = checked_utf8(meta)?;
        let mut fields = meta.split_whitespace();
        let old = fields.next().unwrap_or_default();
        let new = fields.next().unwrap_or_default();
        if !matches!(new, "000000" | "100644" | "100755") {
            return Err(format!("{name} 包含特殊文件或链接，已暂停恢复。"));
        }
        safe_name(d, &name)?;
        if old == ":000000" && fs::symlink_metadata(d.join(&name)).is_ok() {
            return Err(format!("{name} 已存在，未覆盖本地或忽略文件。"));
        }
    }
    Ok(())
}

fn check_extra(d: &Path, files: &[Blob]) -> Res<()> {
    for chunk in files.chunks(64) {
        let mut args = vec!["hash-object", "--"];
        for f in chunk {
            safe_name(d, &f.path)?;
            args.push(&f.path);
        }
        let hashes = git(d, &args)?;
        if !hashes.lines().eq(chunk.iter().map(|f| f.oid.as_str())) {
            return Err("未跟踪文件与搁置版本不一致。".into());
        }
    }
    Ok(())
}

pub(super) fn run(
    core: &Core,
    repo: &Repo,
    req: &Restore,
    approved: &[Resolution],
    cancel: &Cancel,
    emit: &Progress,
) -> Res<Outcome> {
    let d = Path::new(&req.site.path);
    let w = verify(repo, &req.site)?;
    if w.files.iter().any(|f| f.work != "?" || !f.stage.is_empty()) {
        return Err("工作树还有本地修改，请先搁置当前改动再恢复。".into());
    }
    let entry = find(repo, &req.oid)?;
    let saved = Saved::read(d, &entry.oid)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("已停止恢复。".into());
    }
    emit(
        "restore",
        "正在预演恢复，分别核对暂存区、工作区和未跟踪文件",
        94,
    );
    let replay = Replay {
        core,
        repo,
        dir: d,
        approved,
        cancel,
        emit,
    };
    let mut out = Outcome {
        state: "complete".into(),
        head: w.oid.clone(),
        restore: Some(req.clone()),
        ..Default::default()
    };
    let base = tree(d, &saved.head)?;
    let current = tree(d, &w.oid)?;
    let old_index = tree(d, &saved.index)?;
    let old_work = tree(d, &req.oid)?;
    let extra = separate(d, &saved, &old_work)?;
    let Some(index) = replay.layer(
        "暂存区",
        merge_layer(d, &base, &current, &old_index)?,
        &mut out,
    )?
    else {
        return Ok(out);
    };
    let Some(work) = replay.layer(
        "工作区",
        merge_layer(d, &old_index, &index, &extra.tracked)?,
        &mut out,
    )?
    else {
        return Ok(out);
    };
    if out.state == "review" {
        return Ok(out);
    }
    check_updates(d, &current, &index)?;
    if work != index {
        check_updates(d, &current, &work)?
    }
    let adjusted = if saved.head == w.oid
        && index == old_index
        && work == old_work
        && extra.extra == saved.extra
    {
        req.oid.clone()
    } else {
        let i = object(d, &index, &[&w.oid])?;
        let mut parents = vec![w.oid.as_str(), &i];
        if let Some(extra) = extra.extra.as_deref() {
            parents.push(extra)
        }
        object(d, &work, &parents)?
    };
    // 模型调用期间可能切换分支、修改文件或从另一个窗口删除记录。
    verify(repo, &req.site)?;
    find(repo, &req.oid)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("已中止。搁置内容仍然保留。".into());
    }
    emit("write", "预演通过，正在恢复原来的暂存范围与本地文件", 98);
    git(
        d,
        &[
            "-c",
            "rerere.enabled=false",
            "stash",
            "apply",
            "--quiet",
            "--index",
            &adjusted,
        ],
    )
    .map_err(|e| format!("Git 未能完整写回。请检查工作树后再继续，原搁置仍保留。\n{e}"))?;
    let complete = (|| -> Res<()> {
        verify_head(d, &w.oid)?;
        if git(d, &["symbolic-ref", "HEAD"])? != local(&req.site.branch)
            || git(d, &["write-tree"])? != index
            || raw(
                d,
                [
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--quiet",
                    &work,
                    "--",
                ],
            )?
            .code
                != 0
        {
            return Err("恢复后的分支、暂存区或工作内容与预演不一致。".into());
        }
        check_extra(d, &extra.untracked)
    })();
    let message = if let Err(e) = complete {
        out.state = "partial".into();
        format!("改动已写回，但核对未通过。已保留原搁置，请先检查工作树，勿重复恢复。\n{e}")
    } else if req.remove {
        match remove(core, repo, &entry.oid, entry.slot) {
            Ok(()) => "已恢复本地改动和暂存范围，并移除本次搁置。".into(),
            Err(e) => format!("本地改动已恢复。原搁置未自动移除，无需重复恢复。\n{e}"),
        }
    } else {
        "已恢复本地改动和暂存范围。原搁置仍保留。".into()
    };
    out.message = message;
    core.record(
        repo,
        "恢复搁置",
        &format!("{} · {} · {}", req.site.branch, &req.oid[..8], out.message),
        out.state == "complete",
        "",
        "",
        "",
    );
    Ok(out)
}
