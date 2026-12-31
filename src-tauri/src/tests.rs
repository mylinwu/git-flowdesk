use super::*;
mod comparison_tests;
mod file_selection;
mod guards;
mod shelf_tests;
use crate::{commit::Selection, merge::Request, process::*, repository::*, store::*};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

struct Lab {
    home: PathBuf,
    dir: PathBuf,
    core: Core,
    repo: Repo,
}
fn put(dir: &Path, name: &str, s: &str) {
    let f = dir.join(name);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    fs::write(f, s.as_bytes()).unwrap()
}
fn g(dir: &Path, a: &[&str]) -> String {
    git(dir, a).unwrap_or_else(|e| panic!("Git {:?}: {e}", a))
}
fn configure_test_repo(dir: &Path) {
    for (key, val) in [
        ("core.autocrlf", "false"),
        ("user.name", "FlowDesk Tests"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        g(dir, &["config", key, val]);
    }
}

fn setup() -> Lab {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".lab")
        .join(format!("test-{}", token()));
    let dir = home.join("练习 仓库");
    fs::create_dir_all(&dir).unwrap();
    g(&dir, &["init", "-b", "master"]);
    configure_test_repo(&dir);
    put(&dir, ".gitignore", "node_modules/\n.env\n");
    put(&dir, "src/price.ts", "export const price = 100\n");
    put(&dir, "src/order.ts", "export const active = true\n");
    put(&dir, "package.json", "{}\n");
    g(&dir, &["add", "."]);
    g(&dir, &["commit", "-m", "chore: 初始化"]);
    g(&dir, &["branch", "test"]);
    g(&dir, &["branch", "dev"]);
    g(&dir, &["switch", "-c", "feature/export"]);
    let core = Core::new(home.join("state")).unwrap();
    let repo = core.add(&dir).unwrap();
    Lab {
        home,
        dir,
        core,
        repo,
    }
}
fn origin(l: &Lab) {
    let remote = l.home.join("server.git");
    g(
        &l.home,
        &["init", "--bare", "-b", "master", path_str(&remote).unwrap()],
    );
    g(
        &l.dir,
        &["remote", "add", "origin", path_str(&remote).unwrap()],
    );
    g(&l.dir, &["push", "--all", "-u", "origin"]);
}
fn cancel() -> Cancel {
    std::sync::Arc::new(AtomicBool::new(false))
}
fn apply(l: &Lab, p: &merge::Plan) -> Res<merge::Outcome> {
    merge::apply(
        &l.core,
        &l.repo,
        &p.request,
        &p.stamp,
        &[],
        &cancel(),
        &|_, m, _| println!("{m}"),
    )
}
fn req(target: &str, mode: &str) -> Request {
    Request {
        sources: vec![local("feature/export")],
        target: target.into(),
        mode: mode.into(),
        untracked_remote: String::new(),
    }
}
fn select(l: &Lab, files: &[&str], staged: bool) -> Selection {
    let w = commit::working(&l.repo, &l.repo.root).unwrap();
    Selection {
        path: l.repo.root.clone(),
        branch: w.branch,
        stamp: w.stamp,
        files: files.iter().map(|s| s.to_string()).collect(),
        staged,
    }
}
fn create(l: &Lab, kind: &str, branch: &str, share: bool) -> worktree::Created {
    worktree::create(
        &l.core,
        &l.repo,
        &worktree::Create {
            kind: kind.into(),
            base: local("feature/export"),
            branch: branch.into(),
            title: "任务一".into(),
            target: "test".into(),
            share,
        },
    )
    .unwrap()
}
#[test]
fn select_preserves_other_index_entries() {
    let l = setup();
    let dir = &l.dir;
    put(dir, "src/price.ts", "staged\n");
    g(dir, &["add", "src/price.ts"]);
    put(dir, "src/price.ts", "different\n");
    let file = "src/中文 [2026].ts";
    put(dir, file, "export const demo=2\n");
    let s = select(&l, &[file], false);
    assert!(diff_file(dir, &head(dir), file, "all")
        .unwrap()
        .content
        .contains("demo=2"));
    let id = commit::commit(
        &l.core,
        &l.repo,
        &s,
        "feat(export): 增加中文文件\n\n仅提交选中内容",
    )
    .unwrap();
    let files = files_for_commit(dir, &id).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, file);
    assert_eq!(files[0].plus, 1);
    assert_eq!(g(dir, &["show", ":src/price.ts"]), "staged");
    assert!(commit::commit(
        &l.core,
        &l.repo,
        &select(&l, &["src/price.ts"], false),
        "feat: 改动"
    )
    .is_err());
    commit::commit(
        &l.core,
        &l.repo,
        &select(&l, &["src/price.ts"], true),
        "fix: 仅提交暂存区",
    )
    .unwrap();
    assert_eq!(g(dir, &["show", "HEAD:src/price.ts"]), "staged");
    assert_eq!(
        fs::read_to_string(dir.join("src/price.ts")).unwrap(),
        "different\n"
    );
    let history = revisions(dir, &head(dir), 0, 10, None).unwrap();
    assert_eq!(history.len(), 3);
    assert_eq!(history[1].body, "仅提交选中内容");
    assert!(check_file("../.git/config").is_err());
}
#[test]
fn merge_preserves_dirty_source_and_protects_master() {
    let l = setup();
    let dir = &l.dir;
    put(dir, "change.txt", "ready");
    g(dir, &["add", "change.txt"]);
    g(dir, &["commit", "-m", "feat: 提交部分内容"]);
    let h = head(dir);
    put(dir, "change.txt", "uncommitted");
    let blocked = merge::plan(&l.repo, &req("master", "local"));
    assert!(blocked.is_err());
    let p = merge::plan(&l.repo, &req("test", "local")).unwrap();
    assert!(!p.warnings.is_empty());
    let o = apply(&l, &p).unwrap();
    assert_eq!(o.head, h);
    assert_eq!(resolve(dir, &local("test")).unwrap(), h);
    assert_eq!(
        fs::read_to_string(dir.join("change.txt")).unwrap(),
        "uncommitted"
    );
    assert_eq!(g(dir, &["branch", "--show-current"]), "feature/export");
    assert_eq!(list_trees(&l.repo).unwrap().len(), 1);
    assert!(apply(&l, &p).is_err());
}
#[test]
fn managed_junction_and_ignored_files_are_safe() {
    let l = setup();
    put(&l.dir, "node_modules/cache/keep.txt", "important");
    let out = create(&l, "temp", "wt/修复", true);
    assert!(out.notice.is_empty(), "{}", out.notice);
    let repo = l.core.repo(&l.repo.id).unwrap();
    let wd = Path::new(&out.path);
    assert_eq!(
        fs::read_to_string(wd.join("node_modules/cache/keep.txt")).unwrap(),
        "important"
    );
    let verify = || worktree::inspect(&repo, &out.path).unwrap();
    let check = verify();
    assert!(check.blocks.is_empty(), "{:?}", check.blocks);
    put(wd, ".env", "cannot delete");
    assert!(!verify().blocks.is_empty());
    assert!(worktree::remove(&l.core, &repo, &out.path, &check.head).is_err());
    assert!(wd.join(".env").exists());
    fs::remove_file(wd.join(".env")).unwrap();
    worktree::remove(&l.core, &repo, &out.path, &check.head).unwrap();
    assert!(!wd.exists());
    assert!(l.dir.join("node_modules/cache/keep.txt").exists());
    assert!(resolve(&l.dir, &local("wt/修复")).is_ok())
}
#[test]
fn rejects_dirty_destination_and_stale_plan() {
    let l = setup();
    let dest = create(&l, "existing", "test", false);
    let target = Path::new(&dest.path);
    put(&l.dir, "change", "text");
    g(&l.dir, &["add", "change"]);
    g(&l.dir, &["commit", "-m", "feat: 测试"]);
    let p = merge::plan(&l.repo, &req("test", "local")).unwrap();
    put(target, "local.txt", "user data");
    assert!(apply(&l, &p).is_err());
    assert_eq!(head(target), p.target_oid);
    g(target, &["add", "local.txt"]);
    g(target, &["commit", "-m", "feat: 同事提交"]);
    assert!(apply(&l, &p).is_err());
    assert_eq!(
        fs::read_to_string(target.join("local.txt")).unwrap(),
        "user data"
    );
    let fresh = merge::plan(&l.repo, &req("test", "local")).unwrap();
    apply(&l, &fresh).unwrap();
    assert!(target.join("change").exists());
    assert!(target.join("local.txt").exists());
}
#[test]
fn remote_advance_and_sync() {
    let l = setup();
    origin(&l);
    put(&l.dir, "one", "1");
    g(&l.dir, &["add", "one"]);
    g(&l.dir, &["commit", "-m", "feat: 新内容"]);
    let s = remote::plan_sync(&l.core, &l.repo, "feature/export", "push", "").unwrap();
    assert_eq!(s.ahead, 1);
    remote::sync(&l.core, &l.repo, &s).unwrap();
    assert_eq!(
        remote::remote_oid(&l.dir, "origin", "feature/export").unwrap(),
        head(&l.dir)
    );
    let p = merge::plan(&l.repo, &req("test", "push")).unwrap();
    g(&l.dir, &["push", "origin", "HEAD:refs/heads/test"]);
    assert!(apply(&l, &p).is_err());
    let pull = remote::plan_sync(&l.core, &l.repo, "test", "pull", "").unwrap();
    assert_eq!(pull.behind, 1);
    remote::sync(&l.core, &l.repo, &pull).unwrap();
    assert_eq!(head(&l.dir), resolve(&l.dir, &local("test")).unwrap());
    let plan = merge::plan(&l.repo, &req("dev", "push")).unwrap();
    let o = apply(&l, &plan).unwrap();
    assert_eq!(o.state, "complete");
    assert_eq!(remote::remote_oid(&l.dir, "origin", "dev").unwrap(), o.head);
}
#[test]
fn all_sources_or_none() {
    let l = setup();
    let dir = &l.dir;
    let old = resolve(dir, &local("test")).unwrap();
    put(dir, "src/a", "export");
    g(dir, &["add", "."]);
    g(dir, &["commit", "-m", "feat: 导出"]);
    g(dir, &["switch", "-c", "feature/second", "master"]);
    put(dir, "src/b", "second");
    g(dir, &["add", "."]);
    g(dir, &["commit", "-m", "feat: 筛选"]);
    let mut r = req("test", "local");
    r.sources.push(local("feature/second"));
    let p = merge::plan(&l.repo, &r).unwrap();
    assert_eq!(resolve(dir, &local("test")).unwrap(), old);
    assert_eq!(p.sources.len(), 2);
    let c = cancel();
    c.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(merge::apply(&l.core, &l.repo, &r, &p.stamp, &[], &c, &|_, _, _| {}).is_err());
    assert_eq!(resolve(dir, &local("test")).unwrap(), old);
    let o = apply(&l, &p).unwrap();
    assert_eq!(g(dir, &["show", &format!("{}:src/a", o.head)]), "export");
    assert_eq!(g(dir, &["show", &format!("{}:src/b", o.head)]), "second");
}
#[test]
#[ignore = "requires a logged-in CLI; synthetic snippets only"]
fn live_cli_two_conflicts() {
    let l = setup();
    let d = &l.dir;
    for (i, txt) in [
        (
            "task-a",
            "export function logout() {\n  resetToken()\n  clearCache()\n}\n",
        ),
        (
            "task-b",
            "export function logout() {\n  resetToken()\n  redirectToLogin()\n}\n",
        ),
    ] {
        g(d, &["switch", "-c", i, "master"]);
        put(d, "src/price.ts", txt);
        put(
            d,
            "src/order.ts",
            if i == "task-a" {
                "const options = {timeout: 30, audit: true}\n"
            } else {
                "const options = {timeout: 30, redirectOnce: true}\n"
            },
        );
        g(d, &["add", "."]);
        g(
            d,
            &[
                "commit",
                "-m",
                if i == "task-a" {
                    "fix: 清理缓存并审计"
                } else {
                    "fix: 登录过期后跳转一次"
                },
            ],
        );
    }
    let r = Request {
        sources: vec![local("task-a")],
        target: "task-b".into(),
        mode: "local".into(),
        untracked_remote: String::new(),
    };
    let p = merge::plan(&l.repo, &r).unwrap();
    assert_eq!(p.sources[0].conflicts.len(), 2);
    let o = apply(&l, &p).unwrap();
    assert_eq!(o.state, "complete", "{}", o.message);
    let a = g(d, &["show", "HEAD:src/price.ts"]);
    let b = g(d, &["show", "HEAD:src/order.ts"]);
    println!("actual: {a} / {b}");
    assert!(
        a.contains("clearCache")
            && a.contains("redirectToLogin")
            && b.contains("audit")
            && b.contains("redirectOnce")
    );
    put(d, "foo.ts", "const sum = price - coupon\n");
    let draft =
        commit::draft(&l.core, &l.repo, &select(&l, &["foo.ts"], false), &cancel()).unwrap();
    println!("draft: {draft}");
}
