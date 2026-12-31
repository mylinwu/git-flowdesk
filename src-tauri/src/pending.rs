//! 仅接续 Git 已开始的双亲合并。以 AUTO_MERGE 为基准，拒绝覆盖手工编辑。
//! 先在内存完成整批推理和检查，落地只触及 ls-files -u 列出的普通文件。
use crate::{
    agent, commit,
    conflict::{self, FileDraft, Resolution},
    merge::{self, Outcome, Progress},
    process::*,
    repository::*,
    store::*,
    worktree,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::Path, sync::atomic::Ordering};

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub path: String,
    pub branch: String,
    pub stamp: String,
}
struct Image {
    draft: FileDraft,
    original: String,
    replacement: String,
}
fn verify(repo: &Repo, p: &Pending) -> Res<commit::Working> {
    if p.branch.is_empty() || protected(&p.branch) {
        return Err("当前分支不支持自动解决。".into());
    }
    let tree = get_tree(repo, &p.path)?;
    if tree.locked {
        return Err("工作树已锁定。".into());
    }
    let work = commit::working(repo, &p.path)?;
    if work.merge_head.is_empty()
        || work.branch != p.branch
        || work.stamp != p.stamp
        || !work.files.iter().any(|s| s.status == "U")
    {
        return Err("合并状态或文件已变化，未写入。请刷新后重新检查。".into());
    }
    Ok(work)
}
fn canonical_markers(text: &str) -> String {
    text.lines()
        .map(|l| {
            for prefix in ["<<<<<<< ", "||||||| ", ">>>>>>> "] {
                if l.starts_with(prefix) {
                    return prefix;
                }
            }
            l
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn regenerate(dir: &Path, ours: &str, base: &str, theirs: &str, style: &str) -> Res<String> {
    let mut args = vec!["merge-file", "--object-id", "--stdout"];
    if !style.is_empty() {
        args.push(style)
    }
    args.extend([ours, base, theirs]);
    let out = raw(dir, args)?;
    if !(1..=127).contains(&out.code) || out.stdout.contains(&0) || out.stdout.len() > 2_000_000 {
        return Err("无法从 Git 的三个版本安全重建冲突。请使用支持 merge-file --object-id 的 Git 处理普通文本。".into());
    }
    checked_utf8(&out.stdout)
}
fn exact_file(dir: &Path, path: &str) -> Res<String> {
    let file = dir.join(path);
    if !file.is_file()
        || worktree::is_link(&file)
        || canonical(&file)? != file
        || fs::metadata(&file).map_err(ioerr)?.len() > 2_000_000
    {
        return Err(format!(
            "{path} 非普通文件、路径发生重定向或文件过大，已停止。"
        ));
    }
    let bytes = fs::read(&file).map_err(ioerr)?;
    if bytes.contains(&0) {
        return Err(format!("{path} 是二进制文件，已停止。"));
    }
    checked_utf8(&bytes)
}
fn load(dir: &Path) -> Res<Vec<Image>> {
    let index = raw(dir, ["ls-files", "-u", "-z"])?.success()?;
    let mut versions: BTreeMap<String, [String; 3]> = BTreeMap::new();
    for bytes in index.stdout.split(|c| *c == 0).filter(|s| !s.is_empty()) {
        let entry = checked_utf8(bytes)?;
        let (fields, path) = entry.split_once('\t').ok_or("冲突索引格式不可识别。")?;
        check_file(path)?;
        if agent::sensitive(path) {
            return Err(format!("{path} 可能包含敏感信息，未发送给模型。"));
        }
        let meta: Vec<_> = fields.split_whitespace().collect();
        if meta.len() != 3
            || !matches!(meta[0], "100644" | "100755")
            || !matches!(meta[2], "1" | "2" | "3")
        {
            return Err("存在链接、子模块或非常规冲突，已停止。".into());
        }
        let stage = usize::from(meta[2].as_bytes()[0] - b'1');
        versions.entry(path.into()).or_default()[stage] = parse_oid(meta[1])?.into();
    }
    if versions.is_empty() {
        return Err("当前工作树没有冲突。".into());
    }
    let mut out = Vec::new();
    for (path, [mut base, ours, theirs]) in versions {
        if ours.is_empty() || theirs.is_empty() {
            return Err(format!("{path} 存在删除或重命名冲突，请手动确认去向。"));
        }
        let original = exact_file(dir, &path)?;
        let check = raw(
            dir,
            [
                "diff",
                "--quiet",
                "--no-textconv",
                "--no-ext-diff",
                "AUTO_MERGE",
                "--",
                &path,
            ],
        )?;
        if check.code != 0 {
            return Err(format!(
                "{path} 已被编辑，或 Git 缺少 AUTO_MERGE 快照。为保留手动修改，未写入。"
            ));
        }
        if base.is_empty() {
            base = input(dir, &["hash-object", "-w", "--stdin"], b"")?
        }
        let mut regenerated = regenerate(dir, &ours, &base, &theirs, "--diff3")?;
        if canonical_markers(&original) != canonical_markers(&regenerated)
            && canonical_markers(&original)
                != canonical_markers(&regenerate(dir, &ours, &base, &theirs, "")?)
        {
            return Err(format!("无法逐行还原 {path} 的冲突边界，未改动现有文件。"));
        }
        if original.contains("\r\n") {
            regenerated = regenerated.replace("\r\n", "\n").replace('\n', "\r\n")
        }
        let draft = conflict::split(&path, &regenerated)?;
        out.push(Image {
            draft,
            original,
            replacement: String::new(),
        });
    }
    Ok(out)
}
fn replace(dir: &Path, relative: &str, expected: &str, content: &str) -> Res<()> {
    let dest = dir.join(relative);
    if exact_file(dir, relative)? != expected {
        return Err(format!("{relative} 已变化，停止写入。"));
    }
    let tmp = dest.with_file_name(format!(".flowdesk-{}.tmp", token()));
    let mut handle = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(ioerr)?;
    let result = (|| {
        handle.write_all(content.as_bytes()).map_err(ioerr)?;
        handle.sync_all().map_err(ioerr)?;
        drop(handle);
        fs::set_permissions(&tmp, fs::metadata(&dest).map_err(ioerr)?.permissions())
            .map_err(ioerr)?;
        if exact_file(dir, relative)? != expected {
            return Err("写入时文件已被改动。".into());
        }
        fs::rename(&tmp, &dest).map_err(ioerr)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn stage(dir: &Path, images: &[Image]) -> Res<()> {
    let mut written = 0;
    let operation = (|| -> Res<()> {
        for image in images {
            replace(dir, &image.draft.path, &image.original, &image.replacement)?;
            written += 1;
        }
        let mut args = vec!["add", "--"];
        for image in images {
            if exact_file(dir, &image.draft.path)? != image.replacement {
                return Err("文件在暂存前已被改动。".into());
            }
            args.push(image.draft.path.as_str());
        }
        git(dir, &args)?;
        Ok(())
    })();
    if let Err(e) = operation {
        let mut failures = Vec::new();
        for image in images[..written].iter().rev() {
            if replace(dir, &image.draft.path, &image.replacement, &image.original).is_err() {
                failures.push(image.draft.path.as_str())
            }
        }
        return Err(if failures.is_empty() {
            format!("未成功暂存，已恢复本次写入的文件。\n{e}")
        } else {
            format!(
                "未能恢复已被外部改动的文件，请检查 {}。\n{e}",
                failures.join("、")
            )
        });
    }
    Ok(())
}
pub fn resolve_all(
    core: &Core,
    repo: &Repo,
    p: &Pending,
    approved: &[Resolution],
    cancel: &Cancel,
    emit: &Progress,
) -> Res<Outcome> {
    emit("verify", "正在核对原合并记录与未处理文件", 4);
    let w = verify(repo, p)?;
    let dir = Path::new(&p.path);
    let mut images = load(dir)?;
    let files: Vec<_> = images.iter().map(|i| i.draft.clone()).collect();
    let context = git(dir, &["log", "-5", "--format=%s", "HEAD", &w.merge_head])?;
    if cancel.load(Ordering::Relaxed) {
        return Err("已停止，现有冲突未改变。".into());
    }
    emit(
        "ai",
        &format!(
            "正在批量处理 {} 个文件的 {} 处冲突",
            files.len(),
            conflict::blocks(&files).len()
        ),
        25,
    );
    let batch = merge::propose(core, repo, &files, approved, &context, cancel)?;
    if batch.review {
        return Ok(Outcome {
            state: "review".into(),
            message: "请集中确认这批建议。原文件和暂存区尚未改变。".into(),
            answers: batch.answers,
            ..Default::default()
        });
    }
    emit("validate", "正在检查所有结果和原文件版本", 80);
    for item in &mut images {
        item.replacement = conflict::render(&item.draft, &batch.resolutions)?;
    }
    verify(repo, p)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("已停止，原合并未改变。".into());
    }
    emit("write", "仅写入冲突文件并暂存", 92);
    stage(dir, &images)?;
    let issue = git(dir, &["diff", "--cached", "--check"]).err();
    let ok = issue.is_none() && git(dir, &["ls-files", "-u"])?.is_empty();
    let message = if ok {
        "所有冲突已处理并暂存。请在更改区提交，完成原合并。".to_string()
    } else {
        format!(
            "文件已暂存，合并尚未提交。请先检查剩余问题。\n{}",
            issue.unwrap_or_default()
        )
    };
    emit("done", &message, 100);
    core.record(
        repo,
        "接续合并",
        &format!("{} · {message}", p.branch),
        ok,
        &w.oid,
        "",
        "",
    );
    Ok(Outcome {
        state: if ok { "complete" } else { "partial" }.into(),
        message,
        answers: batch.answers,
        ..Default::default()
    })
}
