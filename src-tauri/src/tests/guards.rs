use super::*;

#[test]
fn ai_disabled_stops_a_stale_window_before_agent_and_keeps_normal_git_working() {
    let l = setup();
    let d = &l.dir;
    let old = l.repo.clone();
    l.core
        .update(&l.repo, |r| r.prefs.ai_disabled = true)
        .unwrap();
    let current = l.core.repo(&l.repo.id).unwrap();
    assert_eq!(
        agent::ask(&l.core, &old, "synthetic", &cancel()).unwrap_err(),
        agent::AI_DISABLED
    );
    put(d, "src/price.ts", "export const price = 120\n");
    let selection = select(&l, &["src/price.ts"], false);
    assert_eq!(
        commit::draft(&l.core, &current, &selection, &cancel()).unwrap_err(),
        agent::AI_DISABLED
    );
    commit::commit(&l.core, &current, &selection, "fix: 手动提交").unwrap();
    let clean = merge::plan(&current, &req("dev", "local")).unwrap();
    assert!(clean.blocked.is_empty());
    g(d, &["switch", "test"]);
    put(d, "src/price.ts", "export const price = 140\n");
    g(d, &["commit", "-am", "fix: 另一个价格"]);
    g(d, &["switch", "feature/export"]);
    let plan = merge::plan(&current, &req("test", "local")).unwrap();
    assert!(plan.blocked.iter().any(|m| m == agent::AI_DISABLED));
    assert_ne!(
        plan.stamp,
        merge::plan(&old, &req("test", "local")).unwrap().stamp
    );
}

#[test]
fn explicit_remote_for_untracked_branch_and_no_redirect_for_tracked_branch() {
    let l = setup();
    origin(&l);
    let d = &l.dir;
    let extra = l.home.join("review.git");
    g(
        &l.home,
        &["init", "--bare", "-b", "master", path_str(&extra).unwrap()],
    );
    g(d, &["remote", "add", "review", path_str(&extra).unwrap()]);
    g(d, &["branch", "feature/new"]);
    assert!(remote::plan_sync(&l.core, &l.repo, "feature/new", "push", "").is_err());
    assert!(remote::plan_sync(&l.core, &l.repo, "feature/new", "push", "missing").is_err());
    let selected = remote::plan_sync(&l.core, &l.repo, "feature/new", "push", "review").unwrap();
    assert!(selected.blocked.is_empty());
    assert_eq!(selected.remote, "review");
    remote::sync(&l.core, &l.repo, &selected).unwrap();
    assert!(remote::remote_oid(d, "origin", "feature/new")
        .unwrap()
        .is_empty());
    assert_eq!(
        remote::remote_oid(d, "review", "feature/new").unwrap(),
        head(d)
    );
    assert_eq!(remote::upstream(d, "feature/new", "").unwrap().0, "review");
    assert!(remote::upstream(d, "feature/new", "origin").is_err());
    assert_eq!(
        remote::upstream(d, "feature/export", "").unwrap().0,
        "origin"
    );
}

#[test]
fn merge_push_requires_an_explicit_destination_when_upstream_is_unknown() {
    let l = setup();
    origin(&l);
    let d = &l.dir;
    let extra = l.home.join("testing.git");
    g(
        &l.home,
        &["init", "--bare", "-b", "master", path_str(&extra).unwrap()],
    );
    g(d, &["remote", "add", "qa", path_str(&extra).unwrap()]);
    g(d, &["branch", "--unset-upstream", "test"]);
    let old = resolve(d, &local("test")).unwrap();
    put(d, "extra.md", "new");
    g(d, &["add", "extra.md"]);
    g(d, &["commit", "-m", "feat: 新任务"]);
    let mut input = req("test", "push");
    assert!(merge::plan(&l.repo, &input).is_err());
    input.untracked_remote = "qa".into();
    let plan = merge::plan(&l.repo, &input).unwrap();
    assert_eq!(plan.remote, "qa");
    let mut drifted = plan.clone();
    drifted.request.untracked_remote = "origin".into();
    assert!(apply(&l, &drifted).is_err());
    assert_eq!(resolve(d, &local("test")).unwrap(), old);
    assert_eq!(apply(&l, &plan).unwrap().state, "complete");
    assert_eq!(remote::remote_oid(d, "origin", "test").unwrap(), old);
    assert_eq!(remote::remote_oid(d, "qa", "test").unwrap(), head(d));
    assert_eq!(remote::upstream(d, "test", "").unwrap().0, "qa");
}
use std::sync::atomic::Ordering;

#[test]
fn fast_forward_must_keep_ignored_local_files() {
    let l = setup();
    let local = &l.dir;
    let out = create(&l, "existing", "test", false);
    let target = Path::new(&out.path);
    let old = head(target);
    put(target, ".env", "LOCAL=1\n");
    assert!(!dirty(target).unwrap());
    put(local, ".env", "EXAMPLE=1\n");
    g(local, &["add", "-f", ".env"]);
    g(local, &["commit", "-m", "chore: 增加受跟踪的示例配置"]);
    let result = remote::advance(&l.repo, "test", &old, &head(local), false);
    assert!(result.is_err(), "不应覆盖被忽略的本地配置");
    assert_eq!(head(target), old);
    assert_eq!(
        fs::read_to_string(target.join(".env")).unwrap(),
        "LOCAL=1\n"
    );
}

#[test]
fn second_source_modify_delete_conflict_keeps_original_target() {
    let l = setup();
    let d = &l.dir;
    let old = resolve(d, &local("test")).unwrap();
    put(d, "src/order.ts", "export const active = false\n");
    g(d, &["commit", "-am", "feat: 修改订单字段"]);
    g(d, &["switch", "-c", "feature/remove", "master"]);
    g(d, &["rm", "src/order.ts"]);
    g(d, &["commit", "-m", "refactor: 移除订单字段"]);
    let mut r = req("test", "local");
    r.sources.push(local("feature/remove"));
    let p = merge::plan(&l.repo, &r).unwrap();
    assert_eq!(p.sources[1].conflicts, vec!["src/order.ts"]);
    assert!(apply(&l, &p).is_err());
    assert_eq!(resolve(d, &local("test")).unwrap(), old);
    assert!(g(d, &["status", "--porcelain"]).is_empty());
    assert_eq!(list_trees(&l.repo).unwrap().len(), 1);
}

#[test]
fn changed_content_with_original_length_and_timestamp_invalidates_draft() {
    let l = setup();
    let name = "same.ts";
    let path = l.dir.join(name);
    put(&l.dir, name, "first\n");
    let old = fs::metadata(&path).unwrap().modified().unwrap();
    let s = select(&l, &[name], false);
    put(&l.dir, name, "other\n");
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert_ne!(s.stamp, select(&l, &[name], false).stamp);
}

#[test]
fn local_prod_fix_must_recheck_master_on_later_push() {
    let l = setup();
    let dir = &l.dir;
    g(dir, &["branch", "prod"]);
    origin(&l);
    let old = head(dir);
    g(dir, &["switch", "-c", "fix/earlier"]);
    g(dir, &["commit", "--allow-empty", "-m", "fix: 早间修复"]);
    let mut req = req("prod", "local");
    req.sources = vec![local("fix/earlier")];
    let plan = merge::plan(&l.repo, &req).unwrap();
    let candidate = apply(&l, &plan).unwrap().head;
    let before = remote::plan_sync(&l.core, &l.repo, "prod", "push", "").unwrap();
    assert!(before.blocked.is_empty(), "{}", before.blocked);
    let tree = g(dir, &["rev-parse", "master^{tree}"]);
    let new = input(
        dir,
        &["commit-tree", &tree, "-p", &old],
        b"chore: modified by team\n",
    )
    .unwrap();
    g(
        dir,
        &["push", "origin", &format!("{new}:refs/heads/master")],
    );
    let after = remote::plan_sync(&l.core, &l.repo, "prod", "push", "").unwrap();
    assert!(
        after.blocked.contains("master"),
        "应在确认推送之前告知主干已变动"
    );
    assert!(remote::sync(&l.core, &l.repo, &before).is_err());
    assert_eq!(remote::remote_oid(dir, "origin", "prod").unwrap(), old);
    assert_eq!(resolve(dir, &local("prod")).unwrap(), candidate);
    let remembered = l.core.repo(&l.repo.id).unwrap();
    assert_eq!(remembered.prod_fix_oid, candidate);
    g(dir, &["merge", "--no-edit", &new]);
    let moved = remote::plan_sync(&l.core, &remembered, "prod", "push", "").unwrap();
    assert!(
        moved.blocked.contains("master"),
        "修复分支自行更新不代表本地 prod 已包含此更新"
    );
    let retry = merge::plan(&remembered, &req).unwrap();
    let ready = apply(&l, &retry).unwrap();
    let final_plan = remote::plan_sync(&l.core, &remembered, "prod", "push", "").unwrap();
    assert!(final_plan.blocked.is_empty(), "{}", final_plan.blocked);
    remote::sync(&l.core, &remembered, &final_plan).unwrap();
    assert_eq!(
        remote::remote_oid(dir, "origin", "prod").unwrap(),
        ready.head
    );
}

#[test]
fn hiding_from_recents_preserves_shared_link_ownership_on_reopen() {
    let l = setup();
    put(&l.dir, "node_modules/.example", "kept");
    let tree = create(&l, "temp", "wt/restore", true);
    l.core.forget(&l.repo.id).unwrap();
    assert!(l.core.recent().unwrap().repos.is_empty());
    assert!(l.core.recent().unwrap().archived.is_empty());
    let restarted = Core::new(l.core.home.clone()).unwrap();
    let restored = restarted.add(Path::new(&tree.path)).unwrap();
    let info = restored.info(Path::new(&tree.path)).unwrap();
    assert_eq!(info.back, "feature/export");
    assert!(!info.shared.is_empty());
    assert!(worktree::inspect(&restored, &tree.path)
        .unwrap()
        .blocks
        .is_empty());
}

#[test]
fn dependency_links_can_be_detached_reconnected_and_are_never_recursively_removed() {
    let l = setup();
    put(&l.dir, "node_modules/shared-demo/important", "safe");
    let new = create(&l, "new", "feature/linked", true);
    let repo = l.core.repo(&l.repo.id).unwrap();
    let dir = Path::new(&new.path);
    let mut info = repo.info(dir).unwrap().clone();
    let expected = info.shared.clone();
    assert!(!expected.is_empty());
    assert!(worktree::check_sharing(&repo, dir, &expected).is_ok());
    put(dir, "pnpm-lock.yaml", "lockfileVersion: 9\n");
    assert!(worktree::check_sharing(&repo, dir, &expected)
        .unwrap_err()
        .contains("pnpm-lock"));
    worktree::save_info(&l.core, &repo, info.clone(), &expected, false).unwrap();
    assert!(!dir.join("node_modules").exists());
    assert!(l.dir.join("node_modules/shared-demo/important").exists());
    info.shared.clear();
    assert!(worktree::save_info(&l.core, &repo, info.clone(), "", true).is_err());
    fs::remove_file(dir.join("pnpm-lock.yaml")).unwrap();
    worktree::save_info(&l.core, &repo, info.clone(), "", true).unwrap();
    assert!(worktree::is_link(&dir.join("node_modules")));
    let repo = l.core.repo(&l.repo.id).unwrap();
    info = repo.info(dir).unwrap().clone();
    #[cfg(windows)]
    junction::delete(dir.join("node_modules")).unwrap();
    #[cfg(not(windows))]
    fs::remove_file(dir.join("node_modules")).unwrap();
    put(dir, "node_modules/local", "another directory");
    assert!(worktree::save_info(&l.core, &repo, info, &expected, false).is_err());
    assert!(worktree::remove(&l.core, &repo, &new.path, &head(dir)).is_err());
    assert!(dir.join("node_modules/local").exists());
    assert!(l.dir.join("node_modules/shared-demo/important").exists());
}

#[test]
fn carry_from_main_retains_three_distinct_local_states() {
    let l = setup();
    let dir = &l.dir;
    g(dir, &["switch", "master"]);
    let initial = head(dir);
    put(dir, "src/order.ts", "staged\n");
    g(dir, &["add", "src/order.ts"]);
    put(dir, "src/order.ts", "working copy\n");
    put(dir, "new file.txt", "untracked\n");
    let before = commit::working(&l.repo, &l.repo.root).unwrap();
    assert!(worktree::carry(
        &l.core,
        &l.repo,
        &l.repo.root,
        "master",
        "bad-stamp",
        "feature/carry"
    )
    .is_err());
    assert!(worktree::carry(
        &l.core,
        &l.repo,
        &l.repo.root,
        "master",
        &before.stamp,
        "prod"
    )
    .is_err());
    assert_eq!(g(dir, &["branch", "--show-current"]), "master");
    worktree::carry(
        &l.core,
        &l.repo,
        &l.repo.root,
        "master",
        &before.stamp,
        "feature/carry",
    )
    .unwrap();
    assert_eq!(g(dir, &["branch", "--show-current"]), "feature/carry");
    assert_eq!(resolve(dir, &local("master")).unwrap(), initial);
    assert_eq!(head(dir), initial);
    assert_eq!(g(dir, &["show", ":src/order.ts"]), "staged");
    assert_eq!(
        fs::read_to_string(dir.join("src/order.ts")).unwrap(),
        "working copy\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("new file.txt")).unwrap(),
        "untracked\n"
    );
    assert_eq!(
        commit::working(&l.repo, &l.repo.root).unwrap().files.len(),
        2
    );
}

#[test]
fn production_sees_indirect_tasks_and_live_primary_without_a_local_fetch() {
    let l = setup();
    let dir = &l.dir;
    g(dir, &["branch", "prod"]);
    g(
        dir,
        &["commit", "--allow-empty", "-m", "feat: 未选择的任务"],
    );
    g(dir, &["switch", "-c", "fix/timeout"]);
    g(dir, &["commit", "--allow-empty", "-m", "fix: 修复超时"]);
    origin(&l);
    let mut request = req("prod", "push");
    request.sources = vec![local("fix/timeout")];
    let clean = merge::plan(&l.repo, &request).unwrap();
    assert!(clean.blocked.is_empty(), "{:?}", clean.blocked);
    assert!(clean.warnings.iter().any(|s| s.contains("feature/export")));
    let master = resolve(dir, &local("master")).unwrap();
    // 从独立克隆推送，让本地的跟踪引用和对象库都保持在同事推送之前。
    g(
        &l.home,
        &[
            "clone",
            "--no-local",
            "-b",
            "master",
            "server.git",
            "teammate",
        ],
    );
    let other = l.home.join("teammate");
    configure_test_repo(&other);
    g(
        &other,
        &["commit", "--allow-empty", "-m", "chore: 同事更新主干"],
    );
    g(&other, &["push", "origin", "master"]);
    let new = head(&other);
    assert_ne!(new, master);
    assert_eq!(remote::remote_oid(dir, "origin", "master").unwrap(), new);
    assert_eq!(resolve(dir, "refs/remotes/origin/master").unwrap(), master);
    assert_ne!(raw(dir, ["cat-file", "-e", &new]).unwrap().code, 0);
    let stale = merge::plan(&l.repo, &request).unwrap();
    assert!(
        stale.blocked.iter().any(|s| s.contains("origin/master")),
        "{:?}",
        stale.blocked
    );
    assert!(apply(&l, &clean).is_err());
    assert_eq!(resolve(dir, &local("prod")).unwrap(), master);
    assert_eq!(remote::remote_oid(dir, "origin", "prod").unwrap(), master);
    assert!(promotion::check_destination("test", "prod").is_err());
    assert!(promotion::check_destination("prod", "some-other-branch").is_err());
}

#[test]
fn cancellation_is_bound_to_the_job_even_before_registration() {
    let l = setup();
    l.core.stop("early").unwrap();
    assert!(l
        .core
        .lock(&l.repo, "early")
        .err()
        .unwrap()
        .contains("取消"));
    let other = Core::new(l.core.home.clone()).unwrap();
    let active = l.core.lock(&l.repo, "active").unwrap();
    assert!(other.lock(&l.repo, "simultaneous").is_err());
    l.core.stop("old").unwrap();
    assert!(!active.cancel.load(Ordering::SeqCst));
    l.core.stop("active").unwrap();
    assert!(active.cancel.load(Ordering::SeqCst));
    drop(active);
    assert!(other.lock(&l.repo, "next").is_ok());
}

#[test]
fn concurrent_windows_and_unreadable_config_preserve_local_data() {
    let l = setup();
    let home = l.core.home.clone();
    let other = Core::new(home.clone()).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            l.core
                .update(&l.repo, |r| r.prefs.target = "dev".into())
                .unwrap()
        });
        scope.spawn(|| other.edit(|s| s.agent.provider = "claude".into()).unwrap());
    });
    assert_eq!(other.repo(&l.repo.id).unwrap().prefs.target, "dev");
    assert_eq!(l.core.store().unwrap().agent.provider, "claude");
    put(&home, "workspace.json", "{broken");
    assert!(other.edit(|s| s.repos.clear()).is_err());
    let fresh = Core::new(home.clone()).unwrap();
    assert!(fresh.notice.contains(".invalid.json"));
    let backup = fs::read_dir(&home)
        .unwrap()
        .flatten()
        .find(|x| x.file_name().to_string_lossy().ends_with(".invalid.json"))
        .unwrap();
    assert_eq!(fs::read_to_string(backup.path()).unwrap(), "{broken");
    assert!(fresh.store().unwrap().repos.is_empty());
    assert_eq!(fresh.add(&l.dir).unwrap().id, l.repo.id);
}

#[test]
fn hidden_local_edits_block_both_fast_forward_and_removal() {
    let l = setup();
    let out = create(&l, "temp", "wt/index", false);
    let repo = l.core.repo(&l.repo.id).unwrap();
    let wd = Path::new(&out.path);
    let original = head(wd);
    put(&l.dir, "another", "change\n");
    g(&l.dir, &["add", "another"]);
    g(&l.dir, &["commit", "-m", "feat: 增加新文件"]);
    for (mask, reset) in [
        ("--assume-unchanged", "--no-assume-unchanged"),
        ("--skip-worktree", "--no-skip-worktree"),
    ] {
        g(wd, &["update-index", mask, "src/order.ts"]);
        put(wd, "src/order.ts", "not visible to status\n");
        assert!(!dirty(wd).unwrap());
        let check = worktree::inspect(&repo, &out.path).unwrap();
        assert!(check.blocks.iter().any(|b| b.contains("src/order.ts")));
        assert!(worktree::remove(&l.core, &repo, &out.path, &original).is_err());
        assert!(remote::advance(&repo, "wt/index", &original, &head(&l.dir), false).is_err());
        assert_eq!(head(wd), original);
        assert_eq!(
            fs::read_to_string(wd.join("src/order.ts")).unwrap(),
            "not visible to status\n"
        );
        g(wd, &["update-index", reset, "src/order.ts"]);
        put(wd, "src/order.ts", "export const active = true\n");
    }
}

#[test]
fn selected_files_refresh_and_failed_commit_hooks_preserve_index() {
    let l = setup();
    let dir = &l.dir;
    let before = head(dir);
    put(dir, "src/order.ts", "previously staged\n");
    g(dir, &["add", "src/order.ts"]);
    put(dir, "new.ts", "first\n");
    let sel = select(&l, &["new.ts"], false);
    put(dir, "new.ts", "external edit\n");
    assert!(commit::commit(&l.core, &l.repo, &sel, "feat: 文件变更")
        .unwrap_err()
        .contains("刷新"));
    put(
        dir,
        ".git/hooks/pre-commit",
        "#!/bin/sh\necho rejected >&2\nexit 1\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            dir.join(".git/hooks/pre-commit"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    g(dir, &["config", "core.hooksPath", ".git/hooks"]);
    let sel = select(&l, &["new.ts"], false);
    assert!(commit::commit(&l.core, &l.repo, &sel, "feat: 新增文件")
        .unwrap_err()
        .contains("rejected"));
    assert_eq!(before, head(dir));
    assert_eq!(g(dir, &["diff", "--cached", "--name-only"]), "src/order.ts");
    assert!(g(dir, &["status", "--porcelain"]).contains("?? new.ts"));
    assert_eq!(
        fs::read_to_string(dir.join("new.ts")).unwrap(),
        "external edit\n"
    );
}

#[test]
fn pushing_only_one_ref_ignores_custom_tag_and_prune_defaults() {
    let l = setup();
    origin(&l);
    let dir = &l.dir;
    g(dir, &["config", "push.followTags", "true"]);
    g(dir, &["config", "fetch.prune", "true"]);
    g(dir, &["update-ref", "refs/remotes/origin/keep", &head(dir)]);
    g(
        dir,
        &["commit", "--allow-empty", "-m", "feat: 测试推送范围"],
    );
    g(dir, &["tag", "-a", "unpublished", "-m", "本地标签"]);
    let s = remote::plan_sync(&l.core, &l.repo, "feature/export", "push", "").unwrap();
    remote::sync(&l.core, &l.repo, &s).unwrap();
    assert!(resolve(dir, "refs/remotes/origin/keep").is_ok());
    assert_eq!(g(dir, &["ls-remote", "--tags", "origin"]), "");
    g(dir, &["config", "remote.origin.mirror", "true"]);
    assert!(remote::ensure_push_url(dir, "origin").is_err());
    g(
        dir,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/heads/*",
        ],
    );
    assert!(remote::fetch(&l.core, &l.repo, "origin").is_err());
}

#[test]
fn production_rejects_integration_and_outdated_fix_branches() {
    let l = setup();
    let dir = &l.dir;
    g(dir, &["branch", "prod"]);
    g(dir, &["switch", "-c", "fix/issue"]);
    g(dir, &["commit", "--allow-empty", "-m", "fix: 修复已知问题"]);
    g(dir, &["switch", "master"]);
    g(dir, &["commit", "--allow-empty", "-m", "chore: 更新主干"]);
    let original = resolve(dir, &local("prod")).unwrap();
    for name in ["test", "dev", "master", "wt/temp", "prod"] {
        let mut request = req("prod", "local");
        request.sources = vec![local(name)];
        assert!(merge::plan(&l.repo, &request).is_err());
    }
    let mut request = req("prod", "local");
    request.sources = vec![local("fix/issue")];
    let plan = merge::plan(&l.repo, &request).unwrap();
    assert!(plan.blocked.iter().any(|v| v.contains("尚未同步")));
    assert!(apply(&l, &plan).is_err());
    assert_eq!(resolve(dir, &local("prod")).unwrap(), original);
    assert!(
        commit::commit(&l.core, &l.repo, &select(&l, &[], false), "fix: 禁止直提")
            .unwrap_err()
            .contains("保护")
    );
}

#[test]
fn push_rejected_after_local_merge_is_a_partial_success() {
    let l = setup();
    origin(&l);
    let server = l.home.join("server.git");
    put(
        &server,
        "hooks/pre-receive",
        "#!/bin/sh\necho protected-receiver >&2\nexit 1\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            server.join("hooks/pre-receive"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    g(
        &server,
        &[
            "config",
            "core.hooksPath",
            path_str(&server.join("hooks")).unwrap(),
        ],
    );
    g(&l.dir, &["commit", "--allow-empty", "-m", "feat: 本地测试"]);
    let plan = merge::plan(&l.repo, &req("test", "push")).unwrap();
    let result = apply(&l, &plan).unwrap();
    assert_eq!(result.state, "partial");
    assert_eq!(resolve(&l.dir, &local("test")).unwrap(), head(&l.dir));
    assert_eq!(
        remote::remote_oid(&l.dir, "origin", "test").unwrap(),
        plan.target_oid
    );
    assert!(result.message.contains("只重试 Push"));
}

#[test]
fn credentials_and_invalid_messages_are_rejected_locally() {
    for file in [
        "config/.env.local",
        "a/AuTH.json",
        "certificate.PEM",
        "secrets.yaml",
        "id_ed25519",
    ] {
        assert!(agent::sensitive(file));
    }
    let synthetic = format!("token=ghp_{}", "x".repeat(28));
    assert!(agent::check_prompt(&synthetic).is_err());
    assert!(!clean_error(&synthetic).contains("ghp_"));
    // 仅在测试进程内拼接虚构凭据，源码中不保存带认证信息的地址。
    let example_auth = "user:hidden";
    let ssh_auth = "git:hidden";
    assert_eq!(
        clean_error(&format!("https://{example_auth}@a.invalid/path?token=hidden and HTTPS://hidden@b.invalid/a and ssh://{ssh_auth}@c.invalid/repo")),
        "https://a.invalid/path and HTTPS://b.invalid/a and ssh://c.invalid/repo"
    );
    assert!(agent::check_prompt("feat: 文本改动").is_ok());
    assert_eq!(
        redact_url(&format!(
            "https://{example_auth}@git.example.invalid/team/repo?auth=example"
        )),
        "https://git.example.invalid/team/repo"
    );
    for m in [
        "feat: 增加导出",
        "refactor(登录)!: 更改接口\n\nBREAKING CHANGE: 修改入参",
        "build(deps): update",
    ] {
        assert!(commit::check_message(m).is_ok(), "{m}");
    }
    for m in [
        "更新",
        "fix(): 修复",
        "fix(a)(b): 修复",
        "fix: ",
        "fix: x\0y",
        "feat(scope):bad",
    ] {
        assert!(commit::check_message(m).is_err(), "{m}");
    }
    for f in [
        "/tmp/out",
        "../out",
        "a/.git/config",
        "a/.Git./index",
        "E:/important",
        "a\\b",
    ] {
        assert!(check_file(f).is_err());
    }
}
