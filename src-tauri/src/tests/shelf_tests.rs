use super::*;
use crate::shelf::{self, Restore, Site};

fn site(l: &Lab, path: &str) -> Site {
    let w = commit::working(&l.repo, path).unwrap();
    Site {
        path: path.into(),
        branch: w.branch,
        stamp: w.stamp,
    }
}
fn note(l: &Lab, include: bool) -> shelf::Entry {
    shelf::save(
        &l.core,
        &l.repo,
        &site(l, &l.repo.root),
        "开会前的草稿",
        include,
        false,
    )
    .unwrap()
}
fn request(l: &Lab, entry: &shelf::Entry, remove: bool) -> Restore {
    Restore {
        oid: entry.oid.clone(),
        site: site(l, &l.repo.root),
        remove,
    }
}
fn restore(l: &Lab, req: &Restore, approved: &[conflict::Resolution]) -> Res<merge::Outcome> {
    shelf::apply(&l.core, &l.repo, req, approved, &cancel(), &|_, _, _| {})
}
fn approval(
    name: &str,
    base: &str,
    updated: &str,
    local: &str,
    code: &str,
) -> conflict::Resolution {
    let content =
        format!("<<<<<<< target\n{updated}||||||| base\n{base}=======\n{local}>>>>>>> source\n");
    let draft = conflict::split(name, &content).unwrap();
    conflict::Resolution {
        id: draft.ranges[0].2.id.clone(),
        code: code.into(),
        why: "人工确认示例".into(),
        unsure: false,
    }
}
fn disable_ai(l: &mut Lab) {
    l.core
        .update(&l.repo, |r| r.prefs.ai_disabled = true)
        .unwrap();
    l.repo = l.core.repo(&l.repo.id).unwrap()
}
fn branch_edit(d: &Path, file: &str) {
    put(d, file, "incoming\n");
    g(d, &["add", "--", file]);
    g(d, &["commit", "-m", "feat: 分支新版本"]);
}
#[test]
fn standalone_keeps_partial_index_untracked_and_ignored_and_allows_foreign_stashes() {
    let l = setup();
    let d = &l.dir;
    let old = head(d);
    put(d, ".env", "ignored\n");
    put(d, "src/order.ts", "staged\n");
    g(d, &["add", "src/order.ts"]);
    put(d, "src/order.ts", "working\n");
    put(d, "中文 草稿[3].ts", "draft\n");
    let e = note(&l, true);
    assert_eq!(e.branch, "feature/export");
    assert_eq!(e.note, "开会前的草稿");
    assert!(!dirty(d).unwrap());
    assert_eq!(head(d), old);
    assert!(!d.join("中文 草稿[3].ts").exists());
    assert_eq!(fs::read_to_string(d.join(".env")).unwrap(), "ignored\n");
    let parts = shelf::inspect(&l.repo, &e.oid).unwrap();
    assert_eq!(parts.len(), 3);
    for p in parts {
        assert_eq!(p.count, 1);
        assert!(!patch_between(d, &p.before, &p.after, &p.files[0].path)
            .unwrap()
            .content
            .is_empty());
    }
    put(d, "package.json", "{\"draft\":true}\n");
    g(d, &["stash", "push", "-m", "external"]);
    let ext = g(d, &["rev-parse", "refs/stash"]);
    assert!(shelf::remove(&l.core, &l.repo, &e.oid, 0).is_err());
    let out = restore(&l, &request(&l, &e, false), &[]).unwrap();
    assert_eq!(out.state, "complete", "{}", out.message);
    assert_eq!(shelf::list(&l.repo).unwrap().len(), 2);
    assert_eq!(g(d, &["show", ":src/order.ts"]), "staged");
    assert_eq!(
        fs::read_to_string(d.join("src/order.ts")).unwrap(),
        "working\n"
    );
    assert_eq!(
        fs::read_to_string(d.join("中文 草稿[3].ts")).unwrap(),
        "draft\n"
    );
    assert_eq!(
        g(d, &["ls-files", "-z", "--others", "--exclude-standard"]).trim_end_matches('\0'),
        "中文 草稿[3].ts"
    );
    assert_eq!(head(d), old);
    shelf::remove(&l.core, &l.repo, &e.oid, 1).unwrap();
    assert_eq!(g(d, &["rev-parse", "refs/stash"]), ext);
    let foreign = shelf::list(&l.repo).unwrap();
    assert_eq!(foreign.len(), 1);
    assert_eq!(foreign[0].note, "external");
    note(&l, true);
    let applied = restore(&l, &request(&l, &foreign[0], false), &[]).unwrap();
    assert_eq!(applied.state, "complete");
    assert_eq!(
        fs::read_to_string(d.join("package.json")).unwrap(),
        "{\"draft\":true}\n"
    );
}

#[test]
fn stage_one_literal_path_and_unstage_without_changing_work() {
    let l = setup();
    let d = &l.dir;
    let path = "中文稿[2].ts";
    put(d, path, "index\n");
    put(d, "中文稿2.ts", "other\n");
    let initial = site(&l, &l.repo.root);
    assert!(commit::set_stage(&l.repo, &initial, ".", true).is_err());
    commit::set_stage(&l.repo, &initial, path, true).unwrap();
    assert_eq!(
        g(d, &["diff", "--cached", "--name-only", "-z"]).trim_end_matches('\0'),
        path
    );
    assert!(commit::set_stage(&l.repo, &initial, "中文稿2.ts", true).is_err());
    put(d, path, "working\n");
    let changed = site(&l, &l.repo.root);
    assert!(commit::set_stage(&l.repo, &changed, path, true).is_err());
    assert_eq!(g(d, &["show", &format!(":{path}")]), "index");
    commit::set_stage(&l.repo, &changed, path, false).unwrap();
    assert_eq!(fs::read_to_string(d.join(path)).unwrap(), "working\n");
    assert_eq!(g(d, &["diff", "--cached", "--name-only"]), "");
    fs::remove_file(d.join("src/order.ts")).unwrap();
    commit::set_stage(&l.repo, &site(&l, &l.repo.root), "src/order.ts", true).unwrap();
    commit::set_stage(&l.repo, &site(&l, &l.repo.root), "src/order.ts", false).unwrap();
    assert!(!d.join("src/order.ts").exists());
}

#[test]
fn recreated_after_index_deletion_never_disappears_in_a_stash() {
    for ignored in [false, true] {
        let l = setup();
        let d = &l.dir;
        let name = "src/order.ts";
        g(d, &["rm", "--cached", "--", name]);
        if ignored {
            put(d, ".git/info/exclude", "src/order.ts\n");
        }
        put(d, name, "replacement\n");
        put(d, "src/price.ts", "other edit\n");
        let index = g(d, &["write-tree"]);
        let original = site(&l, &l.repo.root);
        for include in [false, true] {
            let result = shelf::save(
                &l.core,
                &l.repo,
                &original,
                "只保存安全的现场",
                include,
                false,
            );
            assert!(
                result.is_err(),
                "忽略状态 {ignored}，包含未跟踪文件 {include}"
            );
            assert_eq!(fs::read_to_string(d.join(name)).unwrap(), "replacement\n");
            assert_eq!(
                fs::read_to_string(d.join("src/price.ts")).unwrap(),
                "other edit\n"
            );
            assert_eq!(g(d, &["write-tree"]), index);
            assert!(shelf::list(&l.repo).unwrap().is_empty());
        }
        let tree = repository::get_tree(&l.repo, &l.repo.root).unwrap();
        assert!(shelf::preview(&l.repo, &tree).is_err());
    }
}

#[test]
fn tracked_only_stash_respects_late_edits_and_other_untracked_files() {
    let l = setup();
    let d = &l.dir;
    put(d, "src/order.ts", "tracked\n");
    put(d, "new.ts", "local\n");
    let stale = site(&l, &l.repo.root);
    put(d, "src/order.ts", "edited\n");
    assert!(shelf::save(&l.core, &l.repo, &stale, "不写入", true, false).is_err());
    let e = note(&l, false);
    assert_eq!(fs::read_to_string(d.join("new.ts")).unwrap(), "local\n");
    let req = request(&l, &e, true);
    put(d, "new.ts", "changed outside\n");
    assert!(restore(&l, &req, &[]).is_err());
    assert_eq!(shelf::list(&l.repo).unwrap().len(), 1);
    let out = restore(&l, &request(&l, &e, true), &[]).unwrap();
    assert_eq!(out.state, "complete", "{}", out.message);
    assert!(shelf::list(&l.repo).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(d.join("src/order.ts")).unwrap(),
        "edited\n"
    );
    assert_eq!(
        fs::read_to_string(d.join("new.ts")).unwrap(),
        "changed outside\n"
    );
}

#[test]
fn pull_restores_mixed_state_only_after_a_fresh_fast_forward() {
    let l = setup();
    origin(&l);
    let d = &l.dir;
    g(d, &["switch", "-c", "other"]);
    branch_edit(d, "remote.ts");
    g(d, &["push", "origin", "HEAD:refs/heads/feature/export"]);
    let updated = head(d);
    g(d, &["switch", "feature/export"]);
    let old = head(d);
    put(d, "src/price.ts", "staged price\n");
    g(d, &["add", "src/price.ts"]);
    put(d, "src/price.ts", "working price\n");
    put(d, "mine.ts", "new file\n");
    let plan = || remote::plan_sync(&l.core, &l.repo, "feature/export", "pull", "").unwrap();
    let p = plan();
    assert_eq!(p.shelf.as_ref().unwrap().staged, 1);
    assert_eq!(p.shelf.as_ref().unwrap().untracked, 1);
    put(d, "mine.ts", "fresh\n");
    assert!(remote::sync(&l.core, &l.repo, &p).is_err());
    assert_eq!(head(d), old);
    assert!(shelf::list(&l.repo).unwrap().is_empty());
    let result = remote::sync(&l.core, &l.repo, &plan()).unwrap();
    assert_eq!(result.state, "complete", "{}", result.message);
    assert_eq!(head(d), updated);
    assert_eq!(g(d, &["show", ":src/price.ts"]), "staged price");
    assert_eq!(
        fs::read_to_string(d.join("src/price.ts")).unwrap(),
        "working price\n"
    );
    assert_eq!(fs::read_to_string(d.join("mine.ts")).unwrap(), "fresh\n");
    assert_eq!(
        g(d, &["status", "--porcelain"]),
        "MM src/price.ts\n?? mine.ts"
    );
    assert!(shelf::list(&l.repo).unwrap().is_empty());
}

#[test]
fn merge_uses_only_target_worktree_preserving_existing_stash_and_shared_link() {
    let l = setup();
    let d = &l.dir;
    put(d, "before", "other stash\n");
    let earlier = note(&l, true);
    put(d, "node_modules/shared/ok", "shared\n");
    let dest = create(&l, "existing", "test", true);
    let t = Path::new(&dest.path);
    branch_edit(d, "incoming.ts");
    put(d, "source-only.ts", "uncommitted\n");
    put(t, "mine.ts", "local work\n");
    let p = merge::plan(&l.repo, &req("test", "local")).unwrap();
    assert_eq!(p.shelf.as_ref().unwrap().site.path, dest.path);
    assert_eq!(p.shelf.as_ref().unwrap().count, 1);
    assert!(p.blocked.is_empty(), "{:?}", p.blocked);
    let out = apply(&l, &p).unwrap();
    assert_eq!(out.state, "complete", "{}", out.message);
    assert_eq!(head(t), head(d));
    assert_eq!(
        fs::read_to_string(t.join("mine.ts")).unwrap(),
        "local work\n"
    );
    assert!(t.join("incoming.ts").exists());
    assert!(t.join("node_modules/shared/ok").exists());
    assert!(!t.join("source-only.ts").exists());
    assert!(d.join("source-only.ts").exists());
    assert_eq!(g(t, &["rev-parse", "refs/stash"]), earlier.oid);
}
#[test]
fn failed_update_immediately_restores_original_without_overwriting_ignored_files() {
    let l = setup();
    let dest = create(&l, "existing", "test", false);
    let t = Path::new(&dest.path);
    let before = head(t);
    put(t, ".env", "local only\n");
    put(t, "notes.ts", "draft\n");
    put(&l.dir, ".env", "remote\n");
    g(&l.dir, &["add", "-f", ".env"]);
    g(&l.dir, &["commit", "-m", "feat: 更新配置"]);
    let plan = merge::plan(&l.repo, &req("test", "local")).unwrap();
    let e = apply(&l, &plan).unwrap_err();
    assert!(e.contains("已恢复"), "{e}");
    assert_eq!(head(t), before);
    assert_eq!(fs::read_to_string(t.join(".env")).unwrap(), "local only\n");
    assert_eq!(fs::read_to_string(t.join("notes.ts")).unwrap(), "draft\n");
    assert!(shelf::list(&l.repo).unwrap().is_empty());
}
#[test]
fn restoration_conflicts_keep_snapshot_until_all_changes_have_a_solution() {
    let mut l = setup();
    disable_ai(&mut l);
    let d = &l.dir;
    put(d, "src/order.ts", "my edit\n");
    put(d, "new.ts", "my addition\n");
    let saved = note(&l, true);
    put(d, "src/order.ts", "their edit\n");
    put(d, "new.ts", "their addition\n");
    g(d, &["add", "."]);
    g(d, &["commit", "-m", "fix: 目标已有同名文件"]);
    let h = head(d);
    let req = request(&l, &saved, true);
    assert!(restore(&l, &req, &[]).unwrap_err().contains("AI"));
    assert!(!dirty(d).unwrap());
    assert_eq!(shelf::list(&l.repo).unwrap().len(), 1);
    let approvals = [
        approval(
            "src/order.ts",
            "export const active = true\n",
            "their edit\n",
            "my edit\n",
            "combined",
        ),
        approval("new.ts", "", "their addition\n", "my addition\n", "both"),
    ];
    let out = restore(&l, &req, &approvals).unwrap();
    assert_eq!(out.state, "complete", "{}", out.message);
    assert_eq!(out.answers.len(), 2);
    assert_eq!(fs::read_to_string(d.join("new.ts")).unwrap(), "both\n");
    assert_eq!(
        fs::read_to_string(d.join("src/order.ts")).unwrap(),
        "combined\n"
    );
    assert_eq!(h, head(d));
    assert!(shelf::list(&l.repo).unwrap().is_empty());
    assert!(g(d, &["diff", "--cached", "--name-only"]).is_empty());
}
#[test]
fn recovery_handles_conflicts_in_both_layers_and_keeps_unstaged_edits_unstaged() {
    let mut l = setup();
    disable_ai(&mut l);
    let d = &l.dir;
    put(d, "src/order.ts", "staged order\n");
    g(d, &["add", "src/order.ts"]);
    put(d, "src/price.ts", "my price\n");
    let saved = note(&l, true);
    put(d, "src/order.ts", "remote order\n");
    put(d, "src/price.ts", "remote price\n");
    g(d, &["add", "."]);
    g(d, &["commit", "-m", "fix: 更新订单与价格"]);
    let request = request(&l, &saved, true);
    let answers = [
        approval(
            "src/order.ts",
            "export const active = true\n",
            "remote order\n",
            "staged order\n",
            "combined order",
        ),
        approval(
            "src/price.ts",
            "export const price = 100\n",
            "remote price\n",
            "my price\n",
            "combined price",
        ),
    ];
    assert!(restore(&l, &request, &answers[..1]).is_err());
    assert!(!dirty(d).unwrap());
    let out = restore(&l, &request, &answers).unwrap();
    assert_eq!(out.state, "complete", "{}", out.message);
    assert_eq!(out.answers.len(), 2);
    assert_eq!(out.answers[0].layer, "暂存区");
    assert_eq!(out.answers[1].layer, "工作区");
    assert_eq!(g(d, &["show", ":src/order.ts"]), "combined order");
    assert_eq!(g(d, &["show", ":src/price.ts"]), "remote price");
    assert_eq!(
        fs::read_to_string(d.join("src/price.ts")).unwrap(),
        "combined price\n"
    );
    assert_eq!(g(d, &["diff", "--name-only"]), "src/price.ts");
    assert_eq!(g(d, &["diff", "--cached", "--name-only"]), "src/order.ts");
}

#[test]
fn blocked_or_cancelled_replay_leaves_every_backup_and_user_file_untouched() {
    let l = setup();
    let d = &l.dir;
    put(d, "draft.ts", "saved\n");
    let e = note(&l, true);
    let r = request(&l, &e, true);
    let c = cancel();
    c.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(shelf::apply(&l.core, &l.repo, &r, &[], &c, &|_, _, _| {}).is_err());
    assert!(!d.join("draft.ts").exists());
    put(d, "draft.ts", "created later\n");
    assert!(restore(&l, &request(&l, &e, true), &[])
        .unwrap_err()
        .contains("未覆盖"));
    assert_eq!(
        fs::read_to_string(d.join("draft.ts")).unwrap(),
        "created later\n"
    );
    assert_eq!(shelf::list(&l.repo).unwrap()[0].oid, e.oid);
}

#[test]
fn windows_line_endings_and_binary_additions_round_trip_on_a_new_base() {
    let l = setup();
    let d = &l.dir;
    g(d, &["config", "core.autocrlf", "true"]);
    put(d, "src/order.ts", "const order = 1\r\n");
    g(d, &["add", "src/order.ts"]);
    put(d, "src/order.ts", "const order = 2\r\n");
    put(d, "notes.txt", "draft\r\n");
    fs::write(d.join("asset.bin"), [255, 7, 0, 1, 2]).unwrap();
    let e = note(&l, true);
    branch_edit(d, "upstream.ts");
    let out = restore(&l, &request(&l, &e, true), &[]).unwrap();
    assert_eq!(out.state, "complete", "{}", out.message);
    assert_eq!(g(d, &["show", ":src/order.ts"]), "const order = 1");
    assert_eq!(
        fs::read_to_string(d.join("src/order.ts")).unwrap(),
        "const order = 2\r\n"
    );
    assert_eq!(
        fs::read_to_string(d.join("notes.txt")).unwrap(),
        "draft\r\n"
    );
    assert_eq!(fs::read(d.join("asset.bin")).unwrap(), [255, 7, 0, 1, 2]);
    assert!(shelf::list(&l.repo).unwrap().is_empty())
}

#[test]
fn binary_restore_conflict_never_interprets_bytes_as_ai_text() {
    let l = setup();
    let d = &l.dir;
    fs::write(d.join("src/order.ts"), [0, 8, 7]).unwrap();
    let e = note(&l, true);
    fs::write(d.join("src/order.ts"), [0, 4, 2]).unwrap();
    g(d, &["commit", "-am", "fix: 不同版本"]);
    let error = restore(&l, &request(&l, &e, true), &[]).unwrap_err();
    assert!(error.contains("二进制"), "{error}");
    assert!(!dirty(d).unwrap());
    assert_eq!(fs::read(d.join("src/order.ts")).unwrap(), [0, 4, 2]);
    assert_eq!(shelf::list(&l.repo).unwrap()[0].oid, e.oid);
}

#[test]
fn automatic_restore_problem_stops_push_and_keeps_backup_on_the_right_branch() {
    let mut l = setup();
    disable_ai(&mut l);
    origin(&l);
    let dest = create(&l, "existing", "test", false);
    let t = Path::new(&dest.path);
    let old = head(t);
    branch_edit(&l.dir, "src/price.ts");
    put(t, "src/price.ts", "my price\n");
    let p = merge::plan(&l.repo, &req("test", "push")).unwrap();
    let result = apply(&l, &p).unwrap();
    assert_eq!(result.state, "partial");
    assert!(result.message.contains("未推送"), "{}", result.message);
    assert!(result.needs_recovery);
    assert_eq!(result.backup_oid, g(t, &["rev-parse", "refs/stash"]));
    assert_eq!(head(t), head(&l.dir));
    assert_eq!(remote::remote_oid(t, "origin", "test").unwrap(), old);
    let entry = &shelf::list(&l.repo).unwrap()[0];
    assert!(entry.automatic);
    assert_eq!(entry.branch, "test");
    assert_eq!(
        g(t, &["show", &format!("{}:src/price.ts", entry.oid)]),
        "my price"
    );
    assert!(!dirty(t).unwrap());
}
