use crate::{process::*, repository::*, store::*};
use serde::{Deserialize, Serialize};
use std::{path::Path, process::Command};

pub fn check_remote(dir: &Path, name: &str) -> Res<()> {
    if name.starts_with('-')
        || name.is_empty()
        || !git(dir, &["remote"])?.lines().any(|x| x == name)
    {
        return Err("此远程仓库不存在，请检查远程设置。".into());
    }
    Ok(())
}
pub fn fetch(core: &Core, r: &Repo, name: &str) -> Res<()> {
    check_remote(r.path(), name)?;
    // 保留用户的单分支/排除规则，只允许写入这个远程自己的跟踪引用。
    let refspecs = git(
        r.path(),
        &["config", "--get-all", &format!("remote.{name}.fetch")],
    )?;
    let prefix = format!("refs/remotes/{name}/");
    if !refspecs.lines().all(|s| {
        s.starts_with('^')
            || s.split_once(':')
                .is_some_and(|(_, dest)| dest.starts_with(&prefix))
    }) {
        return Err(
            "该远程的 Fetch 规则会更新其他引用。为避免意外改动本地分支或标签，请先核对远程配置。"
                .into(),
        );
    }
    git(
        r.path(),
        &[
            "fetch",
            "--no-prune",
            "--no-prune-tags",
            "--no-tags",
            "--no-recurse-submodules",
            "--no-auto-maintenance",
            name,
        ],
    )?;
    core.update(r, |x| x.last_fetch = now())?;
    core.record(r, "Fetch", name, true, "", "", "");
    Ok(())
}
pub fn set_url(core: &Core, r: &Repo, remote: &str, value: &str, old: &str) -> Res<()> {
    let u = value.trim();
    if !(u.starts_with("https://") || u.starts_with("ssh://") || u.starts_with("git@"))
        || u.contains(['\r', '\n', ' ', '#', '?'])
        || u.starts_with("https://") && u.contains('@')
    {
        return Err("请使用不含密钥、令牌和查询参数的 HTTPS 或 SSH 地址。".into());
    }
    if u.contains("://") {
        let x = url::Url::parse(u).map_err(|_| "远程 URL 格式不正确")?;
        if x.password().is_some() || !x.has_host() || x.path().len() < 2 {
            return Err("地址中需要仓库路径，不能携带密码。".into());
        }
    } else if !u.contains(':') {
        return Err("SSH 地址缺少仓库路径。".into());
    }
    ensure_branch(r.path(), remote)?;
    let remote_map = remote_list(r.path())?;
    if remote_map.contains_key(remote) {
        if remote_map.get(remote).map(|s| s.as_str()) != Some(old) {
            return Err("远程地址有变动，请刷新确认。".into());
        }
        git(r.path(), &["remote", "set-url", remote, u])?;
    } else {
        if !old.is_empty() {
            return Err("远程不存在。".into());
        }
        git(r.path(), &["remote", "add", remote, u])?;
    }
    core.update(r, |repo| repo.last_fetch.clear())?;
    core.record(r, "更新远程地址", remote, true, "", "", "");
    Ok(())
}
// 已跟踪的分支只使用 Git 的明确配置。未跟踪且有多个远程时，禁止猜测投递位置。
pub fn upstream(dir: &Path, branch: &str, choice: &str) -> Res<(String, String)> {
    ensure_branch(dir, branch)?;
    let config = raw(
        dir,
        ["config", "--get-all", &format!("branch.{branch}.remote")],
    )?;
    if config.code == 1 {
        let list = remote_list(dir)?;
        let remote = if !choice.is_empty() {
            check_remote(dir, choice)?;
            choice.to_string()
        } else if list.len() > 1 {
            return Err("分支未设置上游，请先明确选择远程仓库。".into());
        } else {
            list.keys().next().cloned().unwrap_or_default()
        };
        return Ok((remote, branch.to_string()));
    }
    let name = config.success()?.string();
    if name.lines().count() != 1 || !choice.is_empty() && choice != name {
        return Err("分支上游配置与选择不一致，请刷新后重试。".into());
    }
    check_remote(dir, &name)?;
    let remote_branch = git(dir, &["config", "--get", &format!("branch.{branch}.merge")])?;
    let dest = remote_branch
        .strip_prefix("refs/heads/")
        .ok_or("只支持跟踪远端分支")?;
    ensure_branch(dir, dest)?;
    Ok((name, dest.into()))
}
pub fn remote_oid(dir: &Path, remote: &str, name: &str) -> Res<String> {
    check_remote(dir, remote)?;
    ensure_branch(dir, name)?;
    let s = git(
        dir,
        &["ls-remote", "--heads", "--refs", remote, &local(name)],
    )?;
    let id = s
        .lines()
        .find_map(|line| {
            line.split_once('\t')
                .filter(|(_, r)| *r == local(name))
                .map(|(v, _)| v)
        })
        .unwrap_or("");
    if !id.is_empty() {
        parse_oid(id)?;
    }
    Ok(id.into())
}
pub fn ensure_push_url(dir: &Path, remote: &str) -> Res<()> {
    if git(
        dir,
        &[
            "config",
            "--bool",
            "--get",
            &format!("remote.{remote}.mirror"),
        ],
    )
    .is_ok_and(|v| v == "true")
    {
        return Err("此远程启用了镜像推送。FlowDesk 只允许推送已确认的单个分支。".into());
    }
    let push = git(dir, &["remote", "get-url", "--push", "--all", remote])?;
    let fetch = git(dir, &["remote", "get-url", remote])?;
    if push != fetch || push.lines().count() != 1 {
        return Err("远程仓库配置了独立或多个推送地址，为避免误推请在 Git 中处理。".into());
    }
    Ok(())
}
pub fn publish(
    repo: &Repo,
    remote: &str,
    branch: &str,
    remote_name: &str,
    id: &str,
    expected: &str,
) -> Res<()> {
    let dir = repo.path();
    if protected(branch) || protected(remote_name) {
        return Err("不能向受保护的主干直接推送。".into());
    }
    crate::promotion::check_destination(branch, remote_name)?;
    check_remote(dir, remote)?;
    ensure_branch(dir, remote_name)?;
    parse_oid(id)?;
    ensure_push_url(dir, remote)?;
    if crate::promotion::prod(branch) {
        crate::promotion::check_pending(repo, remote, id, expected)?;
    }
    if remote_oid(dir, remote, remote_name)? != expected {
        return Err("远端在确认后有变化，已停止推送。请 Fetch 后再确认。".into());
    }
    if !expected.is_empty() && !contains(dir, expected, id)? {
        return Err("远端有尚未合入的提交，拒绝非快进推送。".into());
    }
    git(
        dir,
        &[
            "push",
            "--porcelain",
            "--no-follow-tags",
            "--recurse-submodules=no",
            remote,
            &format!("{id}:refs/heads/{remote_name}"),
        ],
    )?;
    Ok(())
}
pub fn advance(
    repo: &Repo,
    name: &str,
    old: &str,
    new: &str,
    allow_protected_pull: bool,
) -> Res<()> {
    ensure_branch(repo.path(), name)?;
    if protected(name) && !allow_protected_pull {
        return Err("主干只允许从原有上游快进同步。".into());
    }
    if !contains(repo.path(), old, new)? {
        return Err("目标不能安全快进，未更新。".into());
    }
    if resolve(repo.path(), &local(name))? != old {
        return Err("目标分支已移动，请先刷新。".into());
    }
    if let Some(t) = list_trees(repo)?.iter().find(|t| t.branch == name) {
        if t.locked || t.missing {
            return Err("目标工作树已锁定或不可访问。".into());
        }
        let dir = work_dir(repo, &t.path)?;
        no_operation(&dir)?;
        visible_index(&dir)?;
        if crate::worktree::is_link(&dir.join("node_modules"))
            && !git(
                &dir,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-only",
                    old,
                    new,
                    "--",
                    "node_modules",
                ],
            )?
            .is_empty()
        {
            return Err(
                "目标提交会修改共用的 node_modules 路径。请先核对并断开工作树的依赖链接。".into(),
            );
        }
        if dirty(&dir)? {
            return Err("目标工作树尚有本地改动，请先提交或另选目标。".into());
        }
        if git(&dir, &["symbolic-ref", "HEAD"])? != local(name) {
            return Err("目标已切换分支，请刷新。".into());
        }
        verify_head(&dir, old)?;
        git(
            &dir,
            &[
                "merge",
                "--ff-only",
                "--no-squash",
                "--no-autostash",
                "--no-overwrite-ignore",
                "--no-edit",
                new,
            ],
        )?;
    } else {
        let cmd = format!(
            "start\nupdate {} {} {}\nprepare\ncommit\n",
            local(name),
            new,
            old
        );
        input(
            repo.path(),
            &["update-ref", "-m", "FlowDesk: fast-forward", "--stdin"],
            cmd.as_bytes(),
        )?;
    }
    if resolve(repo.path(), &local(name))? != new {
        return Err("目标没有停在预期提交，可能有其他进程正在更新。请刷新后检查。".into());
    }
    Ok(())
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Sync {
    pub direction: String,
    pub branch: String,
    pub remote: String,
    pub dest: String,
    pub head: String,
    pub tip: String,
    pub address: String,
    pub ahead: usize,
    pub behind: usize,
    pub commits: Vec<Revision>,
    pub blocked: String,
    #[serde(default)]
    pub shelf: Option<crate::shelf::Preview>,
}
pub fn plan_sync(core: &Core, r: &Repo, name: &str, direction: &str, choice: &str) -> Res<Sync> {
    let dir = r.path();
    let reference = local(name);
    let old = resolve(dir, &reference)?;
    let (remote, dest) = upstream(dir, name, choice)?;
    crate::promotion::check_destination(name, &dest)?;
    check_remote(dir, &remote)?;
    let push = direction == "push";
    if !push && direction != "pull" {
        return Err("未识别同步方向。".into());
    }
    if push {
        ensure_push_url(dir, &remote)?;
    }
    let address = remote_list(dir)?.get(&remote).cloned().unwrap_or_default();
    let exists = remote_oid(dir, &remote, &dest)?;
    if !exists.is_empty() {
        fetch(core, r, &remote)?;
    }
    let tip = if exists.is_empty() {
        String::new()
    } else {
        resolve(dir, &format!("refs/remotes/{remote}/{dest}"))?
    };
    let ahead;
    let mut behind = 0;
    if !tip.is_empty() {
        let counts = git(
            dir,
            &[
                "rev-list",
                "--count",
                "--left-right",
                &format!("{old}...{tip}"),
            ],
        )?;
        let mut it = counts.split_whitespace();
        ahead = it.next().unwrap_or("").parse().unwrap_or(0);
        behind = it.next().unwrap_or("").parse().unwrap_or(0);
    } else {
        ahead = git(dir, &["rev-list", "--count", &old])?
            .parse()
            .unwrap_or(0);
    }
    if tip != exists {
        return Err("远端分支或跟踪规则发生了变化。请核对 Fetch 范围后重新预览。".into());
    }
    let mut blocked = if push && (protected(name) || protected(&dest)) {
        "主干受保护，请通过代码审核流程更新。"
    } else if push && behind > 0 {
        "存在未包含的远程提交。请先拉取或显式合并。"
    } else if !push && tip.is_empty() {
        "远端没有对应分支。"
    } else if !push
        && protected(name)
        && (dest != name
            || git(dir, &["config", "--get", &format!("branch.{name}.remote")]).is_err())
    {
        "主干只能从已配置的同名上游快进更新。"
    } else if !push && ahead > 0 && behind > 0 {
        "分支已分叉，无法快进。可将远程分支合入本地后再推送。"
    } else if push && ahead == 0 || !push && behind == 0 {
        "已经同步，无需重复操作。"
    } else {
        ""
    }
    .to_string();
    if push && blocked.is_empty() && crate::promotion::prod(name) {
        if let Err(e) = crate::promotion::check_pending(r, &remote, &old, &tip) {
            blocked = e;
        }
    }
    let commits = if push {
        revisions(dir, &old, 0, 40, (!tip.is_empty()).then_some(&tip))?
    } else {
        revisions(dir, &tip, 0, 40, Some(&old))?
    };
    let mut shelf = None;
    if !push && blocked.is_empty() {
        if let Some(tree) = list_trees(r)?.iter().find(|t| t.branch == name) {
            match crate::shelf::preview(r, tree) {
                Ok(preview) => shelf = preview,
                Err(e) => blocked = e,
            }
        }
    }
    Ok(Sync {
        shelf,
        direction: direction.into(),
        branch: name.into(),
        remote,
        dest,
        head: old,
        tip,
        address,
        ahead,
        behind,
        commits,
        blocked,
    })
}
#[cfg(test)]
pub fn sync(core: &Core, r: &Repo, s: &Sync) -> Res<crate::merge::Outcome> {
    sync_with_progress(
        core,
        r,
        s,
        &std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        &|_, _, _| {},
    )
}
pub fn sync_with_progress(
    core: &Core,
    r: &Repo,
    s: &Sync,
    cancel: &Cancel,
    emit: &crate::merge::Progress,
) -> Res<crate::merge::Outcome> {
    let mut restored = None;
    if !s.blocked.is_empty() {
        return Err(s.blocked.clone());
    }
    let dir = r.path();
    let (remote, dest) = upstream(dir, &s.branch, &s.remote)?;
    crate::promotion::check_destination(&s.branch, &dest)?;
    if remote != s.remote
        || dest != s.dest
        || resolve(dir, &local(&s.branch))? != s.head
        || remote_list(dir)?.get(&remote) != Some(&s.address)
    {
        return Err("本地分支或上游地址已改变，请再次确认。".into());
    }
    let push = s.direction == "push";
    if push {
        publish(r, &remote, &s.branch, &s.dest, &s.head, &s.tip)?;
        if let Err(e) = track_published(r, &s.branch, &s.remote, &s.dest) {
            core.record(
                r,
                "Push",
                &format!("{} · {remote}/{dest} · 上游未设置", s.branch),
                true,
                &s.tip,
                &s.head,
                "",
            );
            return Err(format!(
                "推送已成功，设置本地跟踪关系失败。请核对远程配置，无需重复推送。\n{e}"
            ));
        }
    } else if s.direction == "pull" {
        if protected(&s.branch)
            && (s.dest != s.branch
                || git(
                    dir,
                    &["config", "--get", &format!("branch.{}.remote", s.branch)],
                )
                .is_err())
        {
            return Err("受保护分支只能快进到已配置的上游。".into());
        }
        if s.tip.is_empty() || s.tip != remote_oid(dir, &remote, &dest)? {
            return Err("上游已变化，请重新拉取。".into());
        }
        if !contains(dir, &s.head, &s.tip)? || s.head == s.tip {
            return Err("拉取无法快进或目标已同步，请重新预览。".into());
        }
        restored = crate::shelf::advance(
            core,
            r,
            crate::shelf::Update {
                branch: &s.branch,
                old: &s.head,
                new: &s.tip,
                pull: true,
                preview: s.shelf.as_ref(),
            },
            cancel,
            emit,
        )?;
    } else {
        return Err("未识别同步方向。".into());
    }
    core.record(
        r,
        if push { "Push" } else { "Pull" },
        &format!("{} · {remote}/{dest}", s.branch),
        true,
        if push { &s.tip } else { &s.head },
        if push { &s.head } else { &s.tip },
        "",
    );
    let outcome = restored.unwrap_or_else(|| crate::merge::Outcome {
        state: "complete".into(),
        head: if push { s.head.clone() } else { s.tip.clone() },
        message: if push {
            "推送已完成。".into()
        } else {
            "快进拉取已完成。".into()
        },
        ..Default::default()
    });
    if outcome.state != "review" {
        emit("done", &outcome.message, 100)
    }
    Ok(outcome)
}
pub fn track_published(r: &Repo, branch: &str, remote: &str, dest: &str) -> Res<()> {
    let dir = r.path();
    let config = raw(dir, ["config", "--get", &format!("branch.{branch}.remote")])?;
    if config.code == 1 {
        git(
            dir,
            &[
                "branch",
                &format!("--set-upstream-to=refs/remotes/{remote}/{dest}"),
                branch,
            ],
        )?;
    } else {
        config.success()?;
    }
    Ok(())
}
pub fn track(core: &Core, r: &Repo, reference: &str, name: &str) -> Res<()> {
    if !reference.starts_with("refs/remotes/") {
        return Err("请选择远程跟踪分支。".into());
    }
    ensure_branch(r.path(), name)?;
    let id = resolve(r.path(), reference)?;
    if let Some((_, remote_name)) = reference
        .trim_start_matches("refs/remotes/")
        .split_once('/')
    {
        crate::promotion::check_destination(name, remote_name)?;
    }
    if protected(name)
        && reference
            .trim_start_matches("refs/remotes/")
            .split_once('/')
            .map(|(_, s)| s)
            != Some(name)
    {
        return Err("不能把其他远端分支设为主干。".into());
    }
    git(r.path(), &["branch", "--track", name, reference])?;
    core.record(r, "跟踪远端分支", name, true, "", &id, "");
    Ok(())
}

pub fn github_slug(dir: &Path, remote: &str) -> Res<String> {
    check_remote(dir, remote)?;
    let url = git(dir, &["remote", "get-url", remote])?;
    let slug = [
        "https://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|p| url.strip_prefix(p))
    .ok_or("自动创建请求支持 GitHub 远程。其他平台可先推送来源分支，再在平台发起审核。")?
    .trim_end_matches('/')
    .trim_end_matches(".git");
    if slug.split('/').count() != 2
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-./_".contains(c))
    {
        return Err("无法识别 GitHub 仓库。".into());
    }
    Ok(slug.into())
}
pub fn gh_cmd(dir: &Path, slug: &str, args: &[&str]) -> Res<String> {
    let bin = find_program("gh").ok_or("请先安装 GitHub CLI 并通过 gh auth login 登录。")?;
    let mut c = Command::new(bin);
    c.current_dir(dir)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .args(args)
        .args(["--repo", slug]);
    Ok(execute(c, None, 90, None)?.success()?.string())
}
