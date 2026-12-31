use super::*;
use crate::comparison::compare;

#[test]
fn pending_merge_with_no_file_changes_is_not_a_finished_task() {
    let l = setup();
    let d = &l.dir;
    g(d, &["switch", "test"]);
    g(d, &["commit", "--allow-empty", "-m", "test: 空提交"]);
    g(d, &["switch", "feature/export"]);
    g(d, &["merge", "--no-ff", "--no-commit", "test"]);
    let s = snapshot(l.repo.clone()).unwrap();
    let t = s.trees.iter().find(|t| t.main).unwrap();
    assert_eq!(t.count, 0);
    assert_eq!(t.operation, "MERGE_HEAD");
    assert!(!commit::working(&l.repo, &l.repo.root)
        .unwrap()
        .merge_head
        .is_empty());
}

fn add(dir: &Path, filename: &str, body: &str) -> String {
    put(dir, filename, body);
    g(dir, &["add", "--", filename]);
    g(dir, &["commit", "-m", "feat: 更新任务"]);
    head(dir)
}

#[test]
fn compare_fork_and_snapshots_separates_each_side_and_preserves_index() {
    let l = setup();
    let d = &l.dir;
    let common = head(d);
    let file = "src/中文 [1].ts";
    let feature = add(d, file, "export const count = 4\n");
    g(d, &["switch", "test"]);
    let test = add(d, "test only.md", "belongs to test\n");
    put(d, "index.txt", "only staged");
    g(d, &["add", "index.txt"]);
    put(d, "src/price.ts", "unstaged");
    let status = g(d, &["status", "--porcelain"]);
    let fork = compare(d, &test, &feature, true).unwrap();
    assert_eq!((fork.ahead, fork.behind, fork.file_count), (1, 1, 1));
    assert_eq!(fork.before, common);
    assert_eq!(fork.files[0].path, file);
    assert_eq!(fork.files[0].status, "A");
    let tips = compare(d, &test, &feature, false).unwrap();
    assert_eq!(tips.before, test);
    assert_eq!(tips.file_count, 2);
    assert!(tips
        .files
        .iter()
        .any(|f| f.path == "test only.md" && f.status == "D"));
    let patch = patch_between(d, &fork.before, &fork.after, file).unwrap();
    assert!(patch.content.contains("+export const count"));
    assert!(compare(d, "--help", &feature, true).is_err());
    assert!(patch_between(d, &test, &feature, "../.git/config").is_err());
    assert!(patch_between(d, &test, "HEAD", file).is_err());
    assert_eq!(g(d, &["status", "--porcelain"]), status);
    assert_eq!(head(d), test);
}

#[test]
fn preview_matches_applied_merge_even_when_target_has_its_own_changes() {
    let l = setup();
    let d = &l.dir;
    let file = "src/列 选择 [A].ts";
    add(d, file, "export const cols = ['id']\n");
    g(d, &["switch", "test"]);
    let target = add(d, "src/target.ts", "test branch\n");
    g(d, &["switch", "feature/export"]);
    let current = head(d);
    let plan = merge::plan(&l.repo, &req("test", "local")).unwrap();
    assert_eq!(plan.target_oid, target);
    assert_eq!(plan.file_count, 1);
    assert_eq!(plan.files[0].path, file);
    let preview = patch_between(d, &target, &plan.preview_oid, file).unwrap();
    assert!(preview.content.contains("export const cols"));
    assert_eq!(resolve(d, &local("test")).unwrap(), target);
    let result = apply(&l, &plan).unwrap();
    let actual = patch_between(d, &target, &result.head, file).unwrap();
    assert_eq!(preview.content, actual.content);
    assert_eq!(head(d), current);
    assert_eq!(g(d, &["symbolic-ref", "--short", "HEAD"]), "feature/export");
}

#[test]
fn temporary_tree_tracks_task_head_until_full_task_is_in_test() {
    let l = setup();
    origin(&l);
    let dir = &l.dir;
    let tree = create(&l, "temp", "wt/delivery", false);
    let step = add(Path::new(&tree.path), "added.ts", "temporary task\n");
    let status = || {
        snapshot(l.core.repo(&l.repo.id).unwrap())
            .unwrap()
            .trees
            .into_iter()
            .find(|t| t.branch == "wt/delivery")
            .unwrap()
    };
    assert!(!status().integrated);
    g(dir, &["merge", "--ff-only", &step]);
    g(dir, &["update-ref", "refs/heads/test", &step]);
    g(dir, &["push", "origin", "test"]);
    let s = status();
    assert!(s.integrated && s.local_test && s.tested);
    let latest = add(dir, "review.ts", "a colleague added this later\n");
    let later = status();
    assert!(later.integrated && !later.local_test && !later.tested);
    g(dir, &["update-ref", "refs/heads/test", &latest]);
    let local = status();
    assert!(local.local_test && !local.tested);
    g(dir, &["push", "origin", "test"]);
    assert!(status().tested);
}

#[test]
fn non_utf8_binary_is_marked_and_no_text_is_rendered() {
    let l = setup();
    let dir = &l.dir;
    let before = head(dir);
    fs::write(dir.join("image.bin"), [0, 0xff, 0x80]).unwrap();
    g(dir, &["add", "image.bin"]);
    g(dir, &["commit", "-m", "feat: 二进制文件"]);
    let after = head(dir);
    let c = compare(dir, &before, &after, true).unwrap();
    assert!(c.files[0].binary);
    let patch = patch_between(dir, &c.before, &c.after, "image.bin").unwrap();
    assert!(patch.binary && patch.content.is_empty());
}
