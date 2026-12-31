use crate::{
    conflict::{self, Conflict, Resolution},
    process::*,
    promotion::{self, prod as is_prod},
    remote,
    repository::*,
    store::*,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub sources: Vec<String>,
    pub target: String,
    pub mode: String,
    #[serde(default)]
    pub untracked_remote: String,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub reference: String,
    pub name: String,
    pub oid: String,
    pub count: usize,
    pub commits: Vec<Revision>,
    pub conflicts: Vec<String>,
    pub pending: bool,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub request: Request,
    pub sources: Vec<Source>,
    pub target_oid: String,
    pub remote: String,
    pub dest: String,
    pub remote_oid: String,
    pub url: String,
    pub warnings: Vec<String>,
    pub blocked: Vec<String>,
    pub files: Vec<FileChange>,
    pub preview_oid: String,
    pub file_count: usize,
    pub stamp: String,
    pub github: String,
    pub shelf: Option<crate::shelf::Preview>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub layer: String,
    pub conflict: Conflict,
    pub result: Resolution,
}
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub state: String,
    pub message: String,
    pub head: String,
    pub link: String,
    pub answers: Vec<Answer>,
    pub bridge: String,
    pub restore: Option<crate::shelf::Restore>,
    pub needs_recovery: bool,
    pub backup_oid: String,
}
pub type Progress<'a> = dyn Fn(&str, &str, usize) + Send + Sync + 'a;
fn stopped(c: &Cancel) -> Res<()> {
    if c.load(Ordering::SeqCst) {
        Err("已取消，未更新目标分支。".into())
    } else {
        Ok(())
    }
}
fn pretty(s: &str) -> &str {
    s.strip_prefix("refs/heads/")
        .or_else(|| s.strip_prefix("refs/remotes/"))
        .unwrap_or(s)
}
fn verify_request(dir: &Path, req: &Request) -> Res<()> {
    if !["local", "push", "pr"].contains(&req.mode.as_str())
        || req.sources.is_empty()
        || req.sources.len() > 20
    {
        return Err("请选择 1 到 20 个来源及有效完成方式。".into());
    }
    ensure_branch(dir, &req.target)?;
    if protected(&req.target) {
        return Err("主干受保护，请选择其他合并目标。".into());
    }
    let mut seen = HashSet::new();
    for reference in &req.sources {
        if reference == &local(&req.target) || !seen.insert(reference) {
            return Err("来源与目标不能相同，来源也不能重复。".into());
        }
        let name = pretty(reference);
        let short = if reference.starts_with("refs/remotes/") {
            name.split_once('/').map(|a| a.1).unwrap_or(name)
        } else {
            name
        };
        if is_prod(&req.target)
            && (protected(short)
                || matches!(short.to_ascii_lowercase().as_str(), "test" | "dev" | "prod")
                || short.to_ascii_lowercase().starts_with("wt/"))
        {
            return Err(
                "合入 prod 时请选择任务分支。测试分支和临时工作树分支不可整体发布。".into(),
            );
        }
    }
    Ok(())
}
fn probe(dir: &Path, to: &str, from: &str) -> Res<(String, Vec<String>)> {
    let out = raw(
        dir,
        [
            "merge-tree",
            "--write-tree",
            "-z",
            "--name-only",
            "--no-messages",
            to,
            from,
        ],
    )?;
    if out.code > 1 || out.code < 0 {
        return Err(format!(
            "无法预检合并，请确认两条分支有共同历史，Git 支持 merge-tree。\n{}",
            out.err()
        ));
    }
    let mut parts = out.stdout.split(|c| *c == 0);
    let tree = text(parts.next().unwrap_or_default());
    parse_oid(&tree)?;
    let names = parts
        .take_while(|p| !p.is_empty())
        .map(checked_utf8)
        .collect::<Res<Vec<String>>>()?;
    if out.code == 1 && names.is_empty() {
        return Err("检测到无法自动定位的冲突，请在 Git 中检查。".into());
    }
    Ok((tree, names))
}
fn tip(list: &[Branch], reference: &str) -> Res<String> {
    list.iter()
        .find(|b| b.reference == reference)
        .map(|b| b.oid.clone())
        .ok_or_else(|| format!("分支 {} 不再存在，请刷新后重选。", pretty(reference)))
}
// 一次读取所有版本，避免每个来源单独启动多次 Git。预检结束与正式落地前
// 各重新取一次。仅本地合并不依赖远程地址是否可达、上游配置是否完整。
struct Versions {
    list: Vec<Branch>,
    target: String,
    sources: Vec<String>,
    remote: String,
    dest: String,
    url: String,
}
impl Versions {
    fn read(repo: &Repo, req: &Request) -> Res<Self> {
        let list = branches(repo.path())?;
        let target = tip(&list, &local(&req.target))?;
        let sources = req
            .sources
            .iter()
            .map(|r| tip(&list, r))
            .collect::<Res<_>>()?;
        let (remote, dest, url) = if req.mode == "local" {
            (String::new(), String::new(), String::new())
        } else {
            let (remote, dest) = remote::upstream(repo.path(), &req.target, &req.untracked_remote)?;
            let url = remote_list(repo.path())?
                .get(&remote)
                .cloned()
                .unwrap_or_default();
            (remote, dest, url)
        };
        Ok(Self {
            list,
            target,
            sources,
            remote,
            dest,
            url,
        })
    }
    fn stamp(&self, repo: &Repo, req: &Request, remote_tip: &str) -> Res<String> {
        let base = primary_tip(&self.list);
        let main = base.map(|b| (&b.reference, &b.oid));
        Ok(digest(
            serde_json::to_vec(&(
                req,
                &self.sources,
                &self.target,
                &self.remote,
                &self.dest,
                remote_tip,
                &self.url,
                main,
                &repo.prefs.agent_mode,
                repo.prefs.ai_disabled,
            ))
            .map_err(|e| e.to_string())?,
        ))
    }
}
fn stamp(repo: &Repo, req: &Request, remote_tip: &str) -> Res<String> {
    Versions::read(repo, req)?.stamp(repo, req, remote_tip)
}
fn bind_workspace(key: &str, shelf: Option<&crate::shelf::Preview>) -> String {
    match shelf {
        Some(s) => digest(format!("{key}\0{}\0{}", s.site.path, s.site.stamp)),
        None => key.to_string(),
    }
}
pub fn plan(repo: &Repo, req: &Request) -> Res<Plan> {
    let dir = repo.path();
    verify_request(dir, req)?;
    let versions = Versions::read(repo, req)?;
    let target_oid = versions.target.clone();
    let remote = versions.remote.clone();
    let dest = versions.dest.clone();
    let mut warnings = vec![];
    let mut blocked = vec![];
    let mut github = String::new();
    let url = versions.url.clone();
    let mut remote_oid = String::new();
    if req.mode != "local" {
        if remote.is_empty() {
            blocked.push("此仓库还没有远程地址。请选择仅本地合并。".into())
        } else if protected(&dest) {
            blocked.push("上游分支受到保护。".into())
        } else if let Err(e) = promotion::check_destination(&req.target, &dest) {
            blocked.push(e)
        } else {
            remote::ensure_push_url(dir, &remote)?;
            remote_oid = remote::remote_oid(dir, &remote, &dest)?;
            if req.mode == "pr" {
                match remote::github_slug(dir, &remote) {
                    Ok(s) => github = s,
                    Err(e) => blocked.push(e),
                }
                if find_program("gh").is_none() {
                    blocked.push("需要 GitHub CLI 才能发起请求。".into())
                }
                if remote_oid != target_oid {
                    blocked.push("请先使目标本地分支与远程一致，确保审核基准准确。".into())
                }
            } else if !remote_oid.is_empty() && remote_oid != target_oid {
                if !contains(dir, &remote_oid, &target_oid).unwrap_or(false) {
                    blocked.push("目标落后远程或已分叉，请拉取更新后重试。".into())
                } else {
                    let n = git(
                        dir,
                        &[
                            "rev-list",
                            "--count",
                            &format!("{remote_oid}..{target_oid}"),
                        ],
                    )?;
                    warnings.push(format!("目标分支另有 {n} 个本地提交会一同推送。"))
                }
            } else if remote_oid.is_empty() {
                warnings.push(format!("将创建远程分支 {remote}/{dest}。"))
            }
        }
    }
    let key = versions.stamp(repo, req, &remote_oid)?;
    let trees = list_trees(repo)?;
    let mut shelf = None;
    if req.mode != "pr" {
        if let Some(t) = trees.iter().find(|t| t.branch == req.target) {
            match crate::shelf::preview(repo, t) {
                Ok(Some(preview)) => shelf = Some(preview),
                Ok(None) => {
                    warnings.push(format!("将快进已检出的目标目录，不切换分支。\n{}", t.path))
                }
                Err(e) => blocked.push(e),
            }
        }
    }
    let list = &versions.list;
    if is_prod(&req.target) {
        let primary = primary_tip(list);
        if let Some(note) =
            promotion::extra_tasks(dir, req, &versions.sources, &target_oid, primary)?
        {
            warnings.push(note)
        }
        if req.mode == "local" && !remote_list(dir)?.is_empty() {
            warnings.push("仅依据本机已有提交预检。需要核对最新主干时，请先 Fetch。".into())
        } else if blocked.is_empty() {
            if let Err(e) = promotion::check_live_fix(dir, req, &versions.sources, &remote, primary)
            {
                blocked.push(e)
            }
        }
    }
    let mut temp = target_oid.clone();
    let mut sources = vec![];
    let mut pending = false;
    for (i, reference) in req.sources.iter().enumerate() {
        let oid = versions.sources[i].clone();
        let name = pretty(reference).to_string();
        let short = if reference.starts_with("refs/remotes/") {
            name.split_once('/').map(|v| v.1).unwrap_or(&name)
        } else {
            &name
        };
        let info = repo.works.iter().find(|t| t.branch == short);
        if is_prod(&req.target) && info.is_some_and(|t| !t.back.is_empty()) {
            blocked.push(format!("请先将 {name} 合回任务分支。"))
        }
        if let Some(t) = trees
            .iter()
            .find(|t| local(&t.branch) == *reference && !t.missing)
        {
            if dirty(Path::new(&t.path))? {
                warnings.push(format!("{name} 有未提交修改，本次只包含已提交内容。"))
            }
        }
        if short.to_ascii_lowercase().starts_with("fix/")
            || short.to_ascii_lowercase().starts_with("hotfix/")
        {
            if list
                .iter()
                .any(|b| !b.remote && protected(&b.name) && b.behind > 0 && b.ahead > 0)
            {
                let issue =
                    "本地主干与上游已经分叉，请先确认修复分支应跟随的主干版本。".to_string();
                if is_prod(&req.target) {
                    blocked.push(issue)
                } else {
                    warnings.push(issue)
                }
            }
            if let Some(base) = primary_tip(list) {
                if !contains(dir, &base.oid, &oid)? {
                    let msg = format!("{name} 尚未同步 {}。", base.name);
                    if is_prod(&req.target) {
                        blocked.push(msg)
                    } else {
                        warnings.push(msg)
                    }
                }
            }
        }
        if let Some(br) = list.iter().find(|b| b.reference == *reference) {
            if br.behind > 0 {
                warnings.push(format!(
                    "{name} 落后上游 {} 个提交，当前按本地版本合并。",
                    br.behind
                ))
            }
            if !br.remote && req.mode != "local" && br.ahead > 0 {
                warnings.push(format!(
                    "{name} 有 {} 个尚未推到其上游的本地提交，将一同纳入。",
                    br.ahead
                ))
            }
        }
        let commits = revisions(dir, &oid, 0, 40, Some(&temp))?;
        let count = if commits.len() < 40 {
            commits.len()
        } else {
            git(dir, &["rev-list", "--count", &format!("{temp}..{oid}")])?
                .parse::<usize>()
                .map_err(|_| "无法统计提交范围")?
        };
        let was_pending = pending;
        let mut conflicts = vec![];
        if count > 0 && !pending {
            if contains(dir, &temp, &oid)? {
                temp = oid.clone()
            } else {
                let (tree, names) = probe(dir, &temp, &oid)?;
                conflicts = names;
                pending = !conflicts.is_empty();
                // 后续 log 和 rev-list 的排除基线始终是提交，不能将树对象当成提交。
                if i + 1 < req.sources.len() {
                    temp = input(
                        dir,
                        &["commit-tree", &tree, "-p", &temp, "-p", &oid],
                        b"FlowDesk preview\n",
                    )?;
                } else {
                    temp = tree
                }
            }
        }
        sources.push(Source {
            reference: reference.clone(),
            name,
            oid,
            count,
            commits,
            conflicts,
            pending: was_pending,
        })
    }
    if !sources.iter().any(|s| s.count > 0) {
        blocked.push("目标已包含所选提交，无需再次合并。".into())
    }
    if pending && repo.prefs.ai_disabled {
        blocked.push(crate::agent::AI_DISABLED.into());
    }
    if pending && req.sources.len() > 1 {
        warnings
            .push("有冲突的步骤完成后，将按顺序重新检查后续来源。所有步骤成功后才更新目标。".into())
    }
    let mut files = files_between(dir, &target_oid, &temp)?;
    let file_count = files.len();
    files.truncate(crate::comparison::MAX_FILES);
    if key != stamp(repo, req, &remote_oid)? {
        return Err("预检期间分支已更新，请重新预检。".into());
    }
    Ok(Plan {
        request: req.clone(),
        sources,
        target_oid,
        remote,
        dest,
        remote_oid,
        url,
        warnings,
        blocked,
        files,
        preview_oid: temp,
        file_count,
        stamp: bind_workspace(&key, shelf.as_ref()),
        shelf,
        github,
    })
}
struct Scratch {
    path: PathBuf,
    root: PathBuf,
}
impl Scratch {
    fn create(repo: &Repo, id: &str) -> Res<Self> {
        let parent = repo.workspace()?;
        fs::create_dir_all(&parent).map_err(ioerr)?;
        if canonical(&parent)? != parent || crate::worktree::is_link(&parent) {
            return Err("隔离区的父目录是链接，请检查。".into());
        }
        let path = parent.join(format!(".flowdesk-merge-{}", token()));
        if path.exists() {
            return Err("隔离区重名，请重试。".into());
        }
        git(
            repo.path(),
            &["worktree", "add", "--detach", "--", path_str(&path)?, id],
        )?;
        Ok(Self {
            path,
            root: repo.path().to_path_buf(),
        })
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if !self.path.is_dir()
            || canonical(&self.path).ok().as_ref() != Some(&self.path)
            || !self
                .path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(".flowdesk-merge-"))
        {
            return;
        }
        if common_dir(&self.path).ok() != common_dir(&self.root).ok() {
            return;
        }
        if !raw(&self.path, ["symbolic-ref", "-q", "HEAD"]).is_ok_and(|p| p.code == 1) {
            return;
        }
        if !git(&self.path, &["ls-files", "--others", "--directory", "-z"])
            .is_ok_and(|a| a.is_empty())
        {
            return;
        }
        let _ = git(
            &self.root,
            &[
                "worktree",
                "remove",
                "--force",
                "--",
                &path_label(&self.path),
            ],
        );
    }
}
fn context_for(dir: &Path, from: &Source, to: &str) -> String {
    let target = git(dir, &["log", "-4", "--format=%s", "HEAD"]).unwrap_or_default();
    format!(
        "来源 {}：{}\n目标 {}：{}",
        from.name,
        from.commits
            .iter()
            .take(5)
            .map(|x| x.subject.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        to,
        target
    )
}
pub struct Batch {
    pub answers: Vec<Answer>,
    pub resolutions: Vec<Resolution>,
    pub review: bool,
}
pub fn propose(
    core: &Core,
    repo: &Repo,
    files: &[conflict::FileDraft],
    approved: &[Resolution],
    context: &str,
    cancel: &Cancel,
) -> Res<Batch> {
    let blocks = conflict::blocks(files);
    let unknown: Vec<_> = blocks
        .iter()
        .filter(|b| !approved.iter().any(|a| a.id == b.id))
        .cloned()
        .collect();
    let mut resolutions = approved.to_vec();
    if !unknown.is_empty() {
        resolutions.extend(conflict::solve(core, repo, context, &unknown, cancel)?);
    }
    let mut answers = Vec::new();
    let mut review = false;
    for c in blocks {
        let a = resolutions
            .iter()
            .find(|a| a.id == c.id)
            .ok_or("缺少冲突结果")?;
        if !approved.iter().any(|x| x.id == c.id) {
            review |= a.unsure
                || a.code.trim().is_empty()
                || repo.prefs.agent_mode == "review"
                || (repo.prefs.agent_mode == "low" && !c.low)
                || conflict::validate_code(&a.code).is_err();
        }
        answers.push(Answer {
            layer: String::new(),
            conflict: c,
            result: a.clone(),
        });
    }
    Ok(Batch {
        answers,
        resolutions,
        review,
    })
}
#[allow(clippy::too_many_arguments)]
pub fn apply(
    core: &Core,
    repo: &Repo,
    req: &Request,
    expected: &str,
    approved: &[Resolution],
    cancel: &Cancel,
    emit: &Progress,
) -> Res<Outcome> {
    emit("verify", "正在核对来源、目标和上游状态", 4);
    stopped(cancel)?;
    let p = plan(repo, req)?;
    if p.stamp != expected {
        return Err(
            "预检后分支、工作树内容或远程地址发生了变化。尚未更新目标，请重新预检。".into(),
        );
    }
    if !p.blocked.is_empty() {
        return Err(p.blocked.join("\n"));
    }
    let root = repo.path();
    if req.mode == "pr" {
        remote::gh_cmd(
            root,
            &p.github,
            &["pr", "list", "--limit", "1", "--json", "number"],
        )
        .map_err(|e| format!("无法使用 GitHub 审核服务，请先检查 gh 登录。\n{e}"))?;
    }
    stopped(cancel)?;
    let dir = Scratch::create(repo, &p.target_oid)?;
    let wd = &dir.path;
    let desc = format!(
        "{} → {}",
        p.sources
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(" + "),
        req.target
    );
    emit("isolate", "已准备隔离工作树，不切换当前目录", 12);
    let mut answers = Vec::new();
    for (i, s) in p.sources.iter().enumerate() {
        stopped(cancel)?;
        let base = 12 + i * 65 / p.sources.len();
        let to = head(wd);
        if contains(wd, &s.oid, &to)? {
            continue;
        }
        emit(
            "merge",
            &format!("合入 {} · 第 {} / {} 步", s.name, i + 1, p.sources.len()),
            base + 2,
        );
        if contains(wd, &to, &s.oid)? {
            git(wd, &["merge", "--ff-only", "--no-edit", &s.oid])?;
            continue;
        }
        let out = raw(
            wd,
            [
                "-c",
                "merge.conflictStyle=diff3",
                "-c",
                "rerere.enabled=false",
                "merge",
                "--no-commit",
                "--no-ff",
                "--no-edit",
                "--no-overwrite-ignore",
                &s.oid,
            ],
        )?;
        if out.code != 0 {
            if out.code != 1 || git(wd, &["ls-files", "-u"])?.is_empty() {
                return Err(out.err());
            }
            let files = conflict::collect(wd)?;
            let blocks = conflict::blocks(&files);
            let unknown: Vec<_> = blocks
                .iter()
                .filter(|b| !approved.iter().any(|a| a.id == b.id))
                .cloned()
                .collect();
            if !unknown.is_empty() {
                emit(
                    "ai",
                    &format!(
                        "AI 正在处理 {} 个文件的 {} 处冲突",
                        files.len(),
                        unknown.len()
                    ),
                    base + 8,
                );
            }
            let batch = propose(
                core,
                repo,
                &files,
                approved,
                &context_for(wd, s, &req.target),
                cancel,
            )?;
            answers.extend(batch.answers);
            if batch.review {
                return Ok(Outcome {
                    state: "review".into(),
                    message: "结果已生成，按当前策略需集中确认。目标分支未改变。".into(),
                    answers,
                    ..Default::default()
                });
            }
            conflict::apply(wd, &files, &batch.resolutions)?;
            for f in files {
                emit("resolved", &format!("已处理 {}", f.path), base + 10)
            }
        }
        stopped(cancel)?;
        let expected_tree = git(wd, &["write-tree"])?;
        git(
            wd,
            &[
                "commit",
                "--quiet",
                "-m",
                &format!("merge: 合入 {} 到 {}", s.name, req.target),
            ],
        )?;
        if git(wd, &["rev-parse", "HEAD^{tree}"])? != expected_tree {
            return Err(
                "提交钩子改变了候选代码，已停止更新目标。请核对仓库钩子和格式化配置。".into(),
            );
        }
    }
    let new = head(wd);
    parse_oid(&new)?;
    if dirty(wd)? || !git(wd, &["ls-files", "-u"])?.is_empty() {
        return Err("隔离工作树仍有未处理修改，目标未更新。".into());
    }
    if !contains(wd, &p.target_oid, &new)? {
        return Err("候选结果未包含原目标，已停止。".into());
    }
    emit("validate", "正在检查合并范围、冲突残留和分支版本", 82);
    for s in &p.sources {
        if !contains(wd, &s.oid, &new)? {
            return Err("候选结果未包含全部来源，未更新目标。".into());
        }
    }
    if bind_workspace(&stamp(repo, req, &p.remote_oid)?, p.shelf.as_ref()) != expected {
        return Err("合并期间分支发生变化。已停止写入，请重新预检。".into());
    }
    if req.mode != "local" && remote::remote_oid(root, &p.remote, &p.dest)? != p.remote_oid {
        return Err("远端目标刚被更新，请重新获取和预检。".into());
    }
    if is_prod(&req.target) && req.mode != "local" {
        let versions = Versions::read(repo, req)?;
        if req.mode == "push" {
            promotion::check_pending(repo, &p.remote, &new, &p.remote_oid)?;
        }
        promotion::check_live_fix(
            root,
            req,
            &versions.sources,
            &p.remote,
            primary_tip(&versions.list),
        )?;
        if bind_workspace(&versions.stamp(repo, req, &p.remote_oid)?, p.shelf.as_ref()) != expected
        {
            return Err("发布来源有变化，请重新预检。".into());
        }
    }
    stopped(cancel)?;
    emit("write", "检查通过，正在写入选定目标", 92);
    let mut outcome = Outcome {
        state: "complete".into(),
        message: "本地合并完成，远端未改变。".into(),
        answers,
        head: new.clone(),
        ..Default::default()
    };
    let action = if req.mode == "pr" {
        let bridge = format!("flowdesk/merge-{}", &token()[..12]);
        remote::publish(repo, &p.remote, &bridge, &bridge, &new, "")?;
        outcome.bridge = bridge.clone();
        let title = format!("merge: {desc}");
        let body = format!(
            "合并范围\n\n{}\n\n目标版本 {}",
            p.sources
                .iter()
                .map(|s| format!("- {} · {}", s.name, &s.oid[..10]))
                .collect::<Vec<_>>()
                .join("\n"),
            &p.target_oid[..10]
        );
        match remote::gh_cmd(
            root,
            &p.github,
            &[
                "pr", "create", "--head", &bridge, "--base", &p.dest, "--title", &title, "--body",
                &body,
            ],
        ) {
            Ok(link) => {
                outcome.link = link.lines().last().unwrap_or_default().into();
                outcome.message = "已创建合并请求，等待审核。目标分支未更新。".into();
            }
            Err(e) => {
                outcome.state = "partial".into();
                outcome.message=format!("集成分支 {bridge} 已推送，创建请求失败。请先检查已有审核请求，避免重复提交。\n{e}");
            }
        }
        "发起合并请求"
    } else {
        if promotion::adds_fix(req) {
            // 先记住候选版本。只有 prod 实际包含它且上游尚未包含时才会触发校验。
            core.update(repo, |r| r.prod_fix_oid = new.clone())?;
        }
        let mut restored_note = String::new();
        if let Some(mut restored) = crate::shelf::advance(
            core,
            repo,
            crate::shelf::Update {
                branch: &req.target,
                old: &p.target_oid,
                new: &new,
                pull: false,
                preview: p.shelf.as_ref(),
            },
            cancel,
            emit,
        )? {
            if restored.state != "complete" {
                if req.mode == "push" {
                    restored.message.push_str(" 未推送，请在恢复后单独 Push。")
                }
                if restored.state != "review" {
                    emit("done", &restored.message, 100)
                }
                core.record(
                    repo,
                    "本地合并",
                    &format!("{desc}\n{}", restored.message),
                    true,
                    &p.target_oid,
                    &new,
                    "",
                );
                return Ok(restored);
            }
            restored_note = restored
                .message
                .trim_start_matches("本地合并已完成。")
                .to_string();
            outcome.answers.append(&mut restored.answers);
        }
        if req.mode == "push" {
            match remote::publish(repo, &p.remote, &req.target, &p.dest, &new, &p.remote_oid) {
                Ok(()) => {
                    outcome.message =
                        match remote::track_published(repo, &req.target, &p.remote, &p.dest) {
                            Ok(()) => "本地合并及推送已完成。".into(),
                            Err(e) => format!(
                                "合并和推送已完成，但设置本地跟踪关系失败。无需重复推送。\n{e}"
                            ),
                        }
                }
                Err(e) => {
                    outcome.state = "partial".into();
                    outcome.message =
                        format!("本地合并已完成，推送未成功。请刷新后只重试 Push。\n{e}");
                }
            }
            outcome.message.push_str(&restored_note);
            "合并并推送"
        } else {
            outcome.message.push_str(&restored_note);
            "本地合并"
        }
    };
    emit("done", &outcome.message, 100);
    core.record(
        repo,
        action,
        &format!("{desc}\n{}", outcome.message),
        outcome.state == "complete",
        &p.target_oid,
        &new,
        &outcome.link,
    );
    Ok(outcome)
}
