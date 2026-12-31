use crate::{merge::Request, process::*, remote, repository::*, store::Repo};
use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

fn task_name(reference: &str) -> &str {
    if let Some(name) = reference.strip_prefix("refs/remotes/") {
        return name.split_once('/').map_or(name, |(_, n)| n);
    }
    reference.strip_prefix("refs/heads/").unwrap_or(reference)
}
fn fix(name: &str) -> bool {
    let value = name.to_ascii_lowercase();
    value.starts_with("fix/") || value.starts_with("hotfix/")
}

pub fn prod(name: &str) -> bool {
    name.eq_ignore_ascii_case("prod")
}

pub fn adds_fix(req: &Request) -> bool {
    prod(&req.target) && req.sources.iter().any(|r| fix(task_name(r)))
}

// 将本地合并、合并后网络失败、直接 Push 三条路径对齐。
// 只检查远程 prod 尚未包含的修复，避免旧发布永久挡住普通 feature。
pub fn check_pending(r: &Repo, remote: &str, candidate: &str, deployed: &str) -> Res<()> {
    if candidate == deployed {
        return Ok(());
    }
    let dir = r.path();
    let marker = &r.prod_fix_oid;
    let known = !marker.is_empty()
        && contains(dir, marker, candidate).unwrap_or(false)
        && (deployed.is_empty() || !contains(dir, marker, deployed)?);
    if !known {
        let mut args = vec![
            "for-each-ref".to_string(),
            "--format=%(refname)".into(),
            format!("--merged={}", parse_oid(candidate)?),
        ];
        if !deployed.is_empty() {
            args.push(format!("--no-merged={}", parse_oid(deployed)?));
        }
        args.extend(["refs/heads/".into(), "refs/remotes/".into()]);
        if !raw(dir, args)?
            .success()?
            .string()
            .lines()
            .any(|r| fix(task_name(r)))
        {
            return Ok(());
        }
    }
    let list = branches(dir)?;
    let base = primary_tip(&list)
        .ok_or("本次 prod 推送包含修复，未识别到 master 或 main。请先 Fetch。")?;
    let name = task_name(&base.reference);
    let oid = remote::remote_oid(dir, remote, name)?;
    if oid.is_empty() || !contains(dir, &oid, candidate).unwrap_or(false) {
        return Err(format!("待推送的 prod 包含修复，但未能确认已同步最新的 {remote}/{name}。请先 Fetch，把主干同步到修复分支，再重新合入 prod。"));
    }
    Ok(())
}

pub fn check_destination(local_name: &str, remote_name: &str) -> Res<()> {
    if (prod(local_name) || prod(remote_name)) && local_name != remote_name {
        return Err("prod 只能与同名远程分支同步。请先核对该分支的上游。".into());
    }
    Ok(())
}

// Git 没有“任务归属”字段。仅提示有明确祖先关系的其他分支，不因重名或猜测阻止发布。
pub fn extra_tasks(
    dir: &Path,
    req: &Request,
    sources: &[String],
    target: &str,
    primary: Option<&Branch>,
) -> Res<Option<String>> {
    let mut args = vec![
        "for-each-ref".to_owned(),
        "--format=%(refname)".into(),
        format!("--no-merged={target}"),
    ];
    if let Some(base) = primary {
        args.push(format!("--no-merged={}", base.oid));
    }
    args.extend(sources.iter().map(|id| format!("--merged={id}")));
    args.extend(["refs/heads/".into(), "refs/remotes/".into()]);
    let data = raw(dir, args)?.success()?.string();
    let explicit: HashSet<_> = req.sources.iter().map(|r| task_name(r)).collect();
    let extra: BTreeSet<_> = data
        .lines()
        .map(task_name)
        .filter(|n| {
            !explicit.contains(n) && (n.to_ascii_lowercase().starts_with("feature/") || fix(n))
        })
        .collect();
    if extra.is_empty() {
        return Ok(None);
    }
    let count = extra.len();
    let names = extra.into_iter().take(6).collect::<Vec<_>>().join("、");
    Ok(Some(format!("本次范围还包含 {count} 条未选择的任务分支的最新提交（{names}{}）。请核对这些任务是否同批上线。",if count>6 {" 等"}else{""})))
}

// 发布前直接核对目标远程的主干。即便开发机没做 Fetch，也不能把旧的跟踪引用当成线上最新版本。
pub fn check_live_fix(
    dir: &Path,
    req: &Request,
    sources: &[String],
    remote: &str,
    primary: Option<&Branch>,
) -> Res<()> {
    if req.mode == "local" || !adds_fix(req) {
        return Ok(());
    }
    let base = primary.ok_or("没有识别到 master 或 main，请先 Fetch 并设置主干。")?;
    let name = task_name(&base.reference);
    let oid = remote::remote_oid(dir, remote, name)?;
    if oid.is_empty() {
        return Err(format!("远程 {remote} 缺少 {name}，无法核对修复分支版本。"));
    }
    for (src, tip) in req.sources.iter().zip(sources) {
        if fix(task_name(src)) && !contains(dir, &oid, tip).unwrap_or(false) {
            return Err(format!(
                "{} 尚未包含远程 {remote}/{name} 的最新提交 {}。请先 Fetch 并同步主干。",
                task_name(src),
                &oid[..8]
            ));
        }
    }
    Ok(())
}
