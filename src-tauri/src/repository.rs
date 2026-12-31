use crate::{process::*, store::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    thread,
};

#[derive(Default, Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub reference: String,
    pub oid: String,
    pub remote: bool,
    pub upstream: String,
    pub ahead: usize,
    pub behind: usize,
    pub gone: bool,
    pub subject: String,
    pub ts: i64,
}
#[derive(Clone, Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tree {
    pub path: String,
    pub branch: String,
    pub oid: String,
    pub main: bool,
    pub locked: bool,
    pub missing: bool,
    pub problem: String,
    pub count: usize,
    pub unmerged: bool,
    pub operation: String,
    pub info: Option<WorkInfo>,
    pub inferred_base: String,
    pub behind_master: usize,
    pub integrated: bool,
    pub tested: bool,
    pub local_test: bool,
    pub sharing_warning: String,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub repo: Repo,
    pub branches: Vec<Branch>,
    pub trees: Vec<Tree>,
    pub remotes: BTreeMap<String, String>,
    pub default_ref: String,
    pub primary_ref: String,
    pub orphan_jobs: Vec<String>,
    pub stash_count: usize,
    pub automatic_stashes: usize,
}
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    pub status: String,
    pub stage: String,
    pub work: String,
    pub plus: i64,
    pub minus: i64,
    pub binary: bool,
    pub sensitive: bool,
}
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub oid: String,
    pub parents: Vec<String>,
    pub author: String,
    pub ts: i64,
    pub subject: String,
    pub body: String,
}
pub fn branches(root: &Path) -> Res<Vec<Branch>> {
    let raw = git(
        root,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            concat!(
                "--format=%(refname)%00%(objectname)%00%(upstream)%00",
                "%(upstream:track,nobracket)%00%(committerdate:unix)%00%(symref)%00%(subject)"
            ),
            "refs/heads/",
            "refs/remotes/",
        ],
    )?;
    let mut ret = vec![];
    for line in raw.lines() {
        let f: Vec<_> = line.splitn(7, '\0').collect();
        if f.len() != 7 || !f[5].is_empty() {
            continue;
        }
        let remote = f[0].starts_with("refs/remotes/");
        let name = f[0].trim_start_matches(if remote {
            "refs/remotes/"
        } else {
            "refs/heads/"
        });
        let (mut ahead, mut behind) = (0, 0);
        for s in f[3].split(", ") {
            if let Some(n) = s.strip_prefix("ahead ") {
                ahead = n.parse().unwrap_or(0)
            }
            if let Some(n) = s.strip_prefix("behind ") {
                behind = n.parse().unwrap_or(0)
            }
        }
        ret.push(Branch {
            name: name.into(),
            reference: f[0].into(),
            oid: f[1].into(),
            remote,
            upstream: f[2].trim_start_matches("refs/remotes/").into(),
            ahead,
            behind,
            gone: f[3] == "gone",
            subject: f[6].into(),
            ts: f[4].parse().unwrap_or(0),
        });
    }
    Ok(ret)
}
pub fn changes(dir: &Path) -> Res<Vec<FileChange>> {
    let raw = raw(
        dir,
        [
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=none",
            "--no-renames",
        ],
    )?
    .success()?;
    let mut list: Vec<FileChange> = Vec::new();
    let mut deleted = BTreeMap::new();
    for entry in raw.stdout.split(|b| *b == 0).filter(|f| f.len() >= 4) {
        let path = checked_utf8(&entry[3..])?;
        let xy = text(&entry[0..2]);
        // porcelain 将已暂存删除又重建的文件分成 D 和 ?? 两条记录。
        // 保留暂存删除和工作区新增两个状态，让提交选择与行标识仍然一一对应。
        if xy == "D " {
            deleted.insert(path.clone(), list.len());
        } else if xy == "??" {
            if let Some(i) = deleted.get(&path) {
                let original = &mut list[*i];
                original.status = "M".into();
                original.work = "?".into();
                continue;
            }
        }
        let stage = xy[0..1].trim().replace('?', "");
        let work = xy[1..2].trim().to_string();
        let status = if matches!(xy.as_str(), "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU") {
            "U"
        } else if xy == "??" {
            "A"
        } else if work.is_empty() {
            stage.as_str()
        } else {
            work.as_str()
        };
        list.push(FileChange {
            sensitive: crate::agent::sensitive(&path),
            path,
            status: status.into(),
            stage,
            work,
            ..Default::default()
        });
    }
    Ok(list)
}
pub fn list_trees(repo: &Repo) -> Res<Vec<Tree>> {
    let out = raw(repo.path(), ["worktree", "list", "--porcelain", "-z"])?.success()?;
    let mut list: Vec<Tree> = vec![];
    for item in out.stdout.split(|b| *b == 0).filter(|s| !s.is_empty()) {
        let s = checked_utf8(item)?;
        if let Some(p) = s.strip_prefix("worktree ") {
            let path = path_label(Path::new(p));
            let info = repo.info(Path::new(&path)).cloned();
            list.push(Tree {
                missing: !Path::new(&path).is_dir(),
                main: list.is_empty(),
                path,
                info,
                ..Default::default()
            });
        } else if let Some(t) = list.last_mut() {
            if let Some(id) = s.strip_prefix("HEAD ") {
                if !id.bytes().all(|c| c == b'0') {
                    t.oid = id.into()
                }
            }
            if let Some(name) = s.strip_prefix("branch refs/heads/") {
                t.branch = name.into()
            }
            if s.starts_with("locked") {
                t.locked = true
            }
            if s.starts_with("prunable") {
                t.missing = true
            }
        }
    }
    for t in list.iter_mut() {
        if t.info.as_ref().is_some_and(|x| x.branch != t.branch) {
            t.info = None
        }
    }
    Ok(list)
}
pub fn get_tree(repo: &Repo, path: &str) -> Res<Tree> {
    Ok(tree_with_git_dir(repo, path)?.0)
}

// 获取归属信息时 Git 已返回该工作树的独立目录，后续可直接在该目录核对操作状态。
pub(crate) fn tree_with_git_dir(repo: &Repo, path: &str) -> Res<(Tree, PathBuf)> {
    let tree = list_trees(repo)?
        .into_iter()
        .find(|t| t.path == path)
        .ok_or("工作树未注册或已被移除。")?;
    let p = Path::new(&tree.path);
    if tree.missing || path_label(&canonical(p)?) != tree.path {
        return Err("工作树路径或仓库归属已改变。".into());
    }
    let (common, git_dir) = git_dirs(p)?;
    if common != repo.common {
        return Err("工作树路径或仓库归属已改变。".into());
    }
    Ok((tree, git_dir))
}
pub fn base_name(list: &[Branch]) -> String {
    for n in ["master", "main"] {
        if list.iter().any(|x| !x.remote && x.name == n) {
            return n.to_string();
        }
    }
    list.iter()
        .find(|b| !b.remote)
        .map(|b| b.name.clone())
        .unwrap_or_else(|| "master".into())
}
/// 如果本地主干仅落后已跟踪的同名远程，修复分支可以直接合入该远程跟踪版本。
/// 不用借机修改主干。分叉或跟踪异名时仍以本地为准并在合并前明确提示。
pub fn primary_tip(list: &[Branch]) -> Option<&Branch> {
    let primary = list
        .iter()
        .find(|b| b.reference == "refs/heads/master")
        .or_else(|| list.iter().find(|b| b.reference == "refs/heads/main"));
    if let Some(b) = primary {
        if b.behind > 0
            && b.ahead == 0
            && b.upstream.split_once('/').is_some_and(|(_, n)| n == b.name)
        {
            if let Some(t) = list.iter().find(|r| r.remote && r.name == b.upstream) {
                return Some(t);
            }
        }
        return Some(b);
    }
    list.iter()
        .find(|b| b.remote && matches!(b.name.as_str(), "origin/master" | "origin/main"))
}
fn infer_base(dir: &Path, t: &Tree, list: &[Branch]) -> String {
    if t.main || t.info.is_some() || t.branch.is_empty() || protected(&t.branch) {
        return String::new();
    }
    let hist = git(
        dir,
        &[
            "reflog",
            "show",
            "--format=%gs",
            "-n",
            "128",
            &local(&t.branch),
            "--",
        ],
    )
    .unwrap_or_default();
    let Some(source) = hist
        .lines()
        .last()
        .and_then(|s| s.strip_prefix("branch: Created from "))
    else {
        return String::new();
    };
    let mut matching = list
        .iter()
        .filter(|b| (b.name == source || b.reference == source) && b.reference != local(&t.branch));
    let Some(b) = matching.next() else {
        return String::new();
    };
    if matching.next().is_some() {
        return String::new();
    }
    b.reference.clone()
}
pub fn remote_list(dir: &Path) -> Res<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for remote in git(dir, &["remote"])?.lines().take(30) {
        if remote.starts_with('-') {
            continue;
        }
        let url = git(dir, &["remote", "get-url", remote])?;
        map.insert(remote.to_string(), redact_url(&url));
    }
    Ok(map)
}
pub fn redact_url(url: &str) -> String {
    let mut value = clean_error(url);
    if let Ok(mut u) = url::Url::parse(url) {
        if u.has_host() {
            let _ = u.set_password(None);
            if u.scheme() != "ssh" {
                let _ = u.set_username("");
            }
            u.set_query(None);
            u.set_fragment(None);
            value = u.to_string();
        }
    }
    value
}
pub fn snapshot(repo: Repo) -> Res<Snapshot> {
    let (branches, mut trees, remotes, stashes) = thread::scope(|s| -> Res<_> {
        let br = s.spawn(|| branches(repo.path()));
        let t = s.spawn(|| list_trees(&repo));
        let stashes = s.spawn(|| crate::shelf::list(&repo).unwrap_or_default());
        let rem = remote_list(repo.path())?;
        Ok((
            br.join().map_err(|_| "读取分支失败")??,
            t.join().map_err(|_| "读取工作树失败")??,
            rem,
            stashes.join().map_err(|_| "读取搁置记录失败")?,
        ))
    })?;
    let default_ref = base_name(&branches);
    let primary = primary_tip(&branches);
    let primary_ref = primary.map(|b| b.reference.clone()).unwrap_or_default();
    // 本地名和远程短名可能相同。各工作树复用本次快照的索引，跨刷新不缓存。
    let by_name: HashMap<_, _> = branches
        .iter()
        .map(|branch| ((branch.remote, branch.name.as_str()), branch))
        .collect();
    let lookup = |name: &str| by_name.get(&(false, name)).copied();
    let fallback = if lookup("test").is_some() {
        "test"
    } else {
        "dev"
    };
    let mut orphan_jobs = Vec::new();
    trees.retain(|t| {
        if t.branch.is_empty()
            && Path::new(&t.path)
                .file_name()
                .is_some_and(|f| f.to_string_lossy().starts_with(".flowdesk-merge-"))
        {
            orphan_jobs.push(t.path.clone());
            false
        } else {
            true
        }
    });
    for chunk in trees.chunks_mut(5) {
        thread::scope(|s| {
            for t in chunk.iter_mut() {
                let lookup = &lookup;
                let by_name = &by_name;
                let repo = &repo;
                let branches = &branches;
                s.spawn(move || {
                    if t.missing {
                        return;
                    }
                    let dir = Path::new(&t.path);
                    match git_dirs(dir) {
                        Ok((common, git_dir)) if common == repo.common => {
                            t.operation = operation_at(&git_dir, false).unwrap_or_default().into();
                        }
                        _ => {
                            t.problem = "关联工作树无法访问".into();
                            return;
                        }
                    }
                    match changes(dir) {
                        Ok(fs) => {
                            t.count = fs.len();
                            t.unmerged = fs.iter().any(|x| x.status == "U");
                        }
                        Err(e) => t.problem = e,
                    }
                    if t.oid.is_empty() {
                        return;
                    }
                    t.inferred_base = infer_base(dir, t, branches);
                    if let Some(info) = t.info.as_ref().filter(|w| !w.shared.is_empty()) {
                        t.sharing_warning = crate::worktree::check_sharing(repo, dir, &info.shared)
                            .err()
                            .unwrap_or_default();
                    }
                    let target = t
                        .info
                        .as_ref()
                        .map(|a| a.target.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&repo.prefs.target);
                    let dest = if target.is_empty() { fallback } else { target };
                    let target_branch = lookup(dest);
                    let task = !t.branch.is_empty()
                        && !protected(&t.branch)
                        && !matches!(t.branch.as_str(), "dev" | "test" | "prod")
                        && t.branch != dest;
                    // 临时工作树先合回任务分支。后续提测要核对完整的任务分支，
                    // 避免同事后来增加的提交被旧工作树的“已提测”状态掩盖。
                    let back = t
                        .info
                        .as_ref()
                        .map(|a| a.back.as_str())
                        .filter(|s| !s.is_empty());
                    let delivery = if let Some(branch) = back {
                        lookup(branch)
                            .map(|b| b.oid.as_str())
                            .filter(|id| contains(dir, &t.oid, id).unwrap_or(false))
                    } else {
                        Some(t.oid.as_str())
                    };
                    t.integrated = back.is_some() && delivery.is_some();
                    if let (Some(b), Some(id)) = (target_branch.filter(|_| task), delivery) {
                        if !primary.is_some_and(|v| v.oid == id) {
                            t.local_test = contains(dir, id, &b.oid).unwrap_or(false);
                            if let Some(known) = by_name.get(&(true, b.upstream.as_str())) {
                                t.tested = if known.oid == b.oid {
                                    t.local_test
                                } else {
                                    contains(dir, id, &known.oid).unwrap_or(false)
                                };
                            }
                        }
                    }
                    if t.branch.starts_with("fix/") || t.branch.starts_with("hotfix/") {
                        if let Some(id) = primary.map(|v| v.oid.as_str()) {
                            t.behind_master =
                                git(dir, &["rev-list", "--count", &format!("{}..{}", t.oid, id)])
                                    .unwrap_or_default()
                                    .parse()
                                    .unwrap_or(0)
                        }
                    }
                });
            }
        });
    }
    Ok(Snapshot {
        stash_count: stashes.len(),
        automatic_stashes: stashes.iter().filter(|s| s.automatic).count(),
        repo,
        branches,
        trees,
        remotes,
        default_ref,
        primary_ref,
        orphan_jobs,
    })
}
pub fn revisions(
    dir: &Path,
    oid: &str,
    skip: usize,
    limit: usize,
    exclude: Option<&str>,
) -> Res<Vec<Revision>> {
    if oid.is_empty() {
        return Ok(vec![]);
    }
    parse_oid(oid)?;
    let mut args = vec![
        "log".to_string(),
        "--no-color".into(),
        "-z".into(),
        "--format=%H%x00%P%x00%an%x00%at%x00%s%x00%b".into(),
        format!("--max-count={}", limit.clamp(1, 120)),
        format!("--skip={skip}"),
        oid.into(),
    ];
    if let Some(exclude) = exclude {
        args.push(format!("^{}", parse_oid(exclude)?))
    }
    args.push("--".into());
    let log = raw(dir, args)?.success()?;
    let fields: Vec<_> = log.stdout.split(|b| *b == 0).collect();
    Ok(fields
        .as_chunks::<6>()
        .0
        .iter()
        .map(|f| Revision {
            oid: text(f[0]),
            parents: text(f[1]).split_whitespace().map(String::from).collect(),
            author: text(f[2]),
            ts: text(f[3]).parse().unwrap_or(0),
            subject: text(f[4]),
            body: text(f[5]),
        })
        .collect())
}

fn base_of(dir: &Path, id: &str) -> Res<String> {
    let ids = git(dir, &["rev-list", "--parents", "-n", "1", parse_oid(id)?])?;
    if let Some(p) = ids.split_whitespace().nth(1) {
        return Ok(p.into());
    }
    input(dir, &["hash-object", "-w", "-t", "tree", "--stdin"], &[])
}
pub fn files_for_commit(dir: &Path, id: &str) -> Res<Vec<FileChange>> {
    files_between(dir, &base_of(dir, id)?, id)
}

// 统一使用 NUL 分隔的原始路径，保留中文、空格和制表符，避免 Git 引号转义污染文件选择。
pub fn files_between(dir: &Path, parent: &str, id: &str) -> Res<Vec<FileChange>> {
    let out = raw(
        dir,
        [
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--raw",
            "--numstat",
            "-z",
            parse_oid(parent)?,
            parse_oid(id)?,
            "--",
        ],
    )?
    .success()?;
    let mut list = Vec::<FileChange>::new();
    let mut iter = out.stdout.split(|b| *b == 0);
    let mut i = 0;
    while let Some(item) = iter.next() {
        if item.is_empty() {
            continue;
        }
        if item.starts_with(b":") {
            let status = text(item)
                .split_whitespace()
                .last()
                .unwrap_or("M")
                .to_string();
            let path = checked_utf8(iter.next().ok_or("无法解析修改记录")?)?;
            list.push(FileChange {
                sensitive: crate::agent::sensitive(&path),
                path,
                status,
                ..Default::default()
            })
        } else if let Some(f) = list.get_mut(i) {
            let mut parts = item.splitn(3, |b| *b == 9);
            let a = text(parts.next().unwrap_or_default());
            let d = text(parts.next().unwrap_or_default());
            f.binary = a == "-";
            f.plus = a.parse().unwrap_or(0);
            f.minus = d.parse().unwrap_or(0);
            i += 1;
        }
    }
    Ok(list)
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    pub content: String,
    pub binary: bool,
    pub truncated: bool,
}
pub fn diff_file(dir: &Path, oid: &str, file: &str, stage: &str) -> Res<Patch> {
    if stage == "history" {
        return patch_between(dir, &base_of(dir, oid)?, oid, file);
    }
    patch(dir, oid, file, stage, None)
}

pub fn patch_between(dir: &Path, before: &str, after: &str, file: &str) -> Res<Patch> {
    patch(
        dir,
        parse_oid(after)?,
        file,
        "range",
        Some(parse_oid(before)?),
    )
}

fn patch(dir: &Path, oid: &str, file: &str, stage: &str, before: Option<&str>) -> Res<Patch> {
    check_file(file)?;
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--color=never",
        "--unified=5",
    ];
    let mut untracked = false;
    if let Some(parent) = before {
        args.extend([parent, oid, "--", file]);
    } else {
        if stage == "staged" {
            args.push("--cached");
        }
        let actual = dir.join(file);
        if !actual.starts_with(dir) {
            return Err("路径不在工作树内".into());
        }
        if stage != "staged"
            && actual.exists()
            && raw(dir, ["ls-files", "--error-unmatch", "--", file])?.code != 0
        {
            if actual
                .symlink_metadata()
                .map_err(ioerr)?
                .file_type()
                .is_symlink()
                || !actual.is_file()
            {
                return Err("不读取未跟踪链接或文件夹。".into());
            }
            if actual.metadata().map_err(ioerr)?.len() > 2_000_000 {
                return Ok(Patch {
                    content: String::new(),
                    binary: false,
                    truncated: true,
                });
            }
            if !canonical(&actual)?.starts_with(canonical(dir)?) {
                return Err("文件指向工作树之外。".into());
            }
            untracked = true;
            args.extend(["--no-index", "--", "/dev/null", file])
        } else {
            if stage == "all" && !oid.is_empty() {
                args.push(parse_oid(oid)?);
            }
            args.extend(["--", file])
        }
    }
    let out = raw(dir, args)?;
    if out.code != 0 && !(untracked && out.code == 1) {
        return Err(out.err());
    }
    let binary = out
        .stdout
        .split(|b| *b == b'\n')
        .any(|line| line.starts_with(b"Binary files "));
    let truncated = out.stdout.len() > 850_000
        || out.stdout.split(|b| *b == 10).count() > 7000
        || out.stdout.split(|b| *b == 10).any(|ln| ln.len() > 24000);
    Ok(Patch {
        content: if binary || truncated {
            String::new()
        } else {
            out.string()
        },
        binary,
        truncated,
    })
}
pub fn work_dir(repo: &Repo, path: &str) -> Res<PathBuf> {
    Ok(PathBuf::from(get_tree(repo, path)?.path))
}
