use super::*;

#[test]
fn staged_deletion_and_recreated_file_stay_distinct_without_duplicate_keys() {
    let l = setup();
    let d = &l.dir;
    let name = "src/order.ts";
    g(d, &["rm", "--cached", "--", name]);
    put(d, name, "local replacement\n");
    let work = commit::working(&l.repo, &l.repo.root).unwrap();
    assert_eq!(work.files.len(), 1);
    let row = &work.files[0];
    assert_eq!((&*row.stage, &*row.work), ("D", "?"));
    let before = head(d);
    let mixed = select(&l, &[name], false);
    assert!(commit::commit(&l.core, &l.repo, &mixed, "fix: 不应写入")
        .unwrap_err()
        .contains("暂存"));
    assert_eq!(before, head(d));
    let staged = select(&l, &[name], true);
    commit::commit(&l.core, &l.repo, &staged, "fix: 仅提交删除").unwrap();
    assert_eq!(
        g(d, &["diff", "--name-status", "HEAD^", "HEAD"]),
        "D\tsrc/order.ts"
    );
    assert_eq!(
        fs::read_to_string(d.join(name)).unwrap(),
        "local replacement\n"
    );
    assert!(g(d, &["status", "--porcelain"]).contains("?? src/order.ts"));
}
#[test]
fn changing_file_to_directory_never_silently_adds_descendant_paths() {
    let l = setup();
    let d = &l.dir;
    fs::rename(d.join("src/order.ts"), d.join("src/saved.ts")).unwrap();
    put(d, "src/order.ts/child.ts", "private work\n");
    put(d, "src/order.ts/other.ts", "previously staged\n");
    g(d, &["add", "--", "src/order.ts/other.ts"]);
    let before = head(d);
    let index = g(d, &["write-tree"]);
    for path in ["src/order.ts", "src/order.ts/child.ts"] {
        let sel = select(&l, &[path], false);
        assert!(commit::commit(&l.core, &l.repo, &sel, "feat: 路径冲突")
            .unwrap_err()
            .contains("目录"));
        assert_eq!(g(d, &["write-tree"]), index);
        assert_eq!(head(d), before);
    }
    let other = select(&l, &["src/saved.ts"], false);
    commit::commit(&l.core, &l.repo, &other, "feat: 独立文件").unwrap();
    assert_eq!(
        g(d, &["diff", "--name-only", "HEAD^", "HEAD"]),
        "src/saved.ts"
    );
}

#[test]
fn long_directory_selection_is_one_commit_and_preserves_other_staged_files() {
    let l = setup();
    let d = &l.dir;
    let before = head(d);
    put(d, "src/price.ts", "staged value\n");
    g(d, &["add", "src/price.ts"]);
    let names: Vec<_> = (0..450)
        .map(|i| {
            format!(
                "src/order/reporting/export/columns/long-field-name-for-grid-width-[{i}] 中文.ts"
            )
        })
        .collect();
    for path in &names {
        put(d, path, "export const count = 1\n");
    }
    assert!(names.join(" ").encode_utf16().count() > 32768);
    put(d, "src/order/reporting/export/unselected.ts", "stay\n");
    let selection = select(
        &l,
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
        false,
    );
    commit::commit(&l.core, &l.repo, &selection, "feat: 整组提交较长路径").unwrap();
    assert_eq!(g(d, &["rev-parse", "HEAD^"]), before);
    let result = g(d, &["diff", "--name-only", "HEAD^", "HEAD"]);
    let mut expected = names;
    expected.sort();
    assert_eq!(result, expected.join("\n"));
    assert_eq!(g(d, &["diff", "--cached", "--name-only"]), "src/price.ts");
    assert!(
        g(d, &["status", "--porcelain"]).contains("?? src/order/reporting/export/unselected.ts")
    );
    assert!(!fs::read_dir(d.join(".git"))
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with(".paths")));
}
