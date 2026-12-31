use crate::{
    agent, commit, conflict, merge, process::*, remote, repository::*, shelf, store::*, worktree,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, process::Command, sync::Arc};
use tauri::{Emitter, Manager};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    #[serde(default)]
    repo: String,
    #[serde(default)]
    job: String,
    #[serde(flatten)]
    action: Action,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Action {
    Boot,
    Sample,
    Open {
        path: String,
    },
    Forget,
    Switch,
    Snapshot,
    History {
        oid: String,
        skip: usize,
    },
    Files {
        oid: String,
    },
    Compare {
        base: String,
        subject: String,
        fork: bool,
    },
    RangePatch {
        before: String,
        after: String,
        file: String,
    },
    Working {
        path: String,
    },
    Patch {
        path: String,
        oid: String,
        file: String,
        stage: String,
    },
    Agents {
        check: bool,
    },
    SaveAgent {
        config: AgentConfig,
    },
    Login {
        provider: String,
    },
    SavePrefs {
        prefs: Prefs,
    },
    SetStage {
        site: shelf::Site,
        path: String,
        staged: bool,
    },
    Stashes,
    InspectStash {
        oid: String,
    },
    SaveStash {
        site: shelf::Site,
        note: String,
        include: bool,
    },
    ApplyStash {
        restore: shelf::Restore,
        approved: Vec<conflict::Resolution>,
    },
    DropStash {
        oid: String,
        slot: usize,
    },
    Draft {
        selection: commit::Selection,
    },
    Commit {
        selection: commit::Selection,
        message: String,
    },
    NewTree {
        create: worktree::Create,
    },
    Carry {
        path: String,
        original: String,
        stamp: String,
        branch: String,
    },
    Inspect {
        path: String,
    },
    Clean {
        path: String,
        expected: String,
    },
    Fetch {
        remote: String,
    },
    SetRemote {
        remote: String,
        url: String,
        old: String,
    },
    Track {
        reference: String,
        name: String,
    },
    SyncPlan {
        name: String,
        direction: String,
        #[serde(default)]
        untracked_remote: String,
    },
    Sync {
        plan: remote::Sync,
    },
    Plan {
        request: merge::Request,
    },
    Merge {
        request: merge::Request,
        stamp: String,
        approved: Vec<conflict::Resolution>,
    },
    Cancel,
    ResolvePending {
        pending: crate::pending::Pending,
        approved: Vec<conflict::Resolution>,
    },
    Reveal {
        path: String,
    },
    OpenEditor {
        path: String,
        editor: String,
    },
    OpenLink {
        link: String,
    },
    Bind {
        path: String,
        branch: String,
        base: String,
        back: String,
        title: String,
        target: String,
        expected_shared: String,
        share: bool,
    },
    InitTask {
        branch: String,
    },
    Recover {
        from: String,
        to: String,
        name: String,
    },
}
fn val(s: impl Serialize) -> Res<Value> {
    serde_json::to_value(s).map_err(|e| e.to_string())
}
fn open_external(s: &str) -> Res<()> {
    let mut c = Command::new(if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    });
    hide(&mut c);
    let mut child = c.arg(s).spawn().map_err(ioerr)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn dispatch(core: &Core, input: Input, progress: &merge::Progress) -> Res<Value> {
    use Action::*;
    let action = input.action;
    match action {
        Boot => {
            return Ok(json!({
                    "store":core.recent()?,
                "notice":core.notice,
                    "startupPath":core.startup_path,
                    "startupError":core.startup_error,
                    "editors":crate::editor::names(),
                "git":git(&core.home,&["--version"]).unwrap_or_default(),
                "version":env!("CARGO_PKG_VERSION"),
                "platform":std::env::consts::OS,
                "arch":std::env::consts::ARCH,
                "agents":agent::providers(core,false)?,
                "gh":find_program("gh").is_some()
            }))
        }
        Sample => return val(crate::sample::create(core)?),
        Open { path } => return val(core.add(Path::new(&path))?),
        Forget => {
            core.forget(&input.repo)?;
            return val(core.recent()?);
        }
        Agents { check } => return val(agent::providers(core, check)?),
        SaveAgent { config } => {
            agent::validate(&config)?;
            core.edit(|s| s.agent = config)?;
            return val(agent::providers(core, false)?);
        }
        Login { provider } => {
            agent::login(core, &provider)?;
            return Ok(Value::Null);
        }
        Cancel => {
            core.stop(&input.job)?;
            return Ok(Value::Null);
        }
        _ => {}
    }
    let r = core.repo(&input.repo)?;
    let dir = r.path();
    match action {
        Switch => {
            core.edit(|s| s.current = r.id.clone())?;
            return val(snapshot(r)?);
        }
        Snapshot => return val(snapshot(r)?),
        Stashes => return val(shelf::list(&r)?),
        InspectStash { oid } => return val(shelf::inspect(&r, &oid)?),
        History { oid, skip } => return val(revisions(dir, &oid, skip, 40, None)?),
        Files { oid } => return val(files_for_commit(dir, &oid)?),
        Compare {
            base,
            subject,
            fork,
        } => {
            return val(crate::comparison::compare(dir, &base, &subject, fork)?);
        }
        RangePatch {
            before,
            after,
            file,
        } => {
            return val(patch_between(dir, &before, &after, &file)?);
        }
        Working { path } => return val(commit::working(&r, &path)?),
        Patch {
            path,
            oid,
            file,
            stage,
        } => {
            if stage == "history" {
                return val(diff_file(dir, &oid, &file, "history")?);
            }
            if !["all", "staged", "unstaged"].contains(&stage.as_str()) {
                return Err("差异范围无效。".into());
            }
            let tree = work_dir(&r, &path)?;
            if !changes(&tree)?.iter().any(|f| f.path == file) {
                return Err("文件状态已变化，请刷新后重试。".into());
            }
            return val(diff_file(&tree, &oid, &file, &stage)?);
        }
        Inspect { path } => return val(worktree::inspect(&r, &path)?),
        Reveal { path } => {
            let wd = work_dir(&r, &path)?;
            open_external(&path_label(&wd).replace('/', std::path::MAIN_SEPARATOR_STR))?;
            return val(());
        }
        OpenEditor { path, editor } => return val(crate::editor::open(&r, &path, &editor)?),
        OpenLink { link } => {
            if !link.starts_with("https://github.com/")
                || !link.contains("/pull/")
                || !r.records.iter().any(|x| x.link == link)
            {
                return Err("未登记的 GitHub 请求。".into());
            }
            open_external(&link)?;
            return val(());
        }
        _ => {}
    }
    let lock = core.lock(&r, &input.job)?;
    match action {
        SavePrefs { prefs } => {
            if !["local", "push", "pr"].contains(&prefs.mode.as_str())
                || !["local", "push", "pr"].contains(&prefs.prod_mode.as_str())
                || !["auto", "low", "review"].contains(&prefs.agent_mode.as_str())
                || prefs.prompt.len() > 8000
            {
                return Err("检查合并偏好与提示词长度。".into());
            }
            core.update(&r, |v| v.prefs = prefs)?;
            val(())
        }
        SetStage { site, path, staged } => val(commit::set_stage(&r, &site, &path, staged)?),
        Draft { selection } => val(commit::draft(core, &r, &selection, &lock.cancel)?),
        Commit { selection, message } => val(commit::commit(core, &r, &selection, &message)?),
        NewTree { create } => val(worktree::create(core, &r, &create)?),
        Carry {
            path,
            original,
            stamp,
            branch,
        } => val(worktree::carry(
            core, &r, &path, &original, &stamp, &branch,
        )?),
        Clean { path, expected } => val(worktree::remove(core, &r, &path, &expected)?),
        Fetch { remote } => val(remote::fetch(core, &r, &remote)?),
        SetRemote { remote, url, old } => val(remote::set_url(core, &r, &remote, &url, &old)?),
        Track { reference, name } => val(remote::track(core, &r, &reference, &name)?),
        SyncPlan {
            name,
            direction,
            untracked_remote,
        } => val(remote::plan_sync(
            core,
            &r,
            &name,
            &direction,
            &untracked_remote,
        )?),
        Sync { plan } => val(remote::sync_with_progress(
            core,
            &r,
            &plan,
            &lock.cancel,
            progress,
        )?),
        SaveStash {
            site,
            note,
            include,
        } => val(shelf::save(core, &r, &site, &note, include, false)?),
        ApplyStash { restore, approved } => val(shelf::apply(
            core,
            &r,
            &restore,
            &approved,
            &lock.cancel,
            progress,
        )?),
        DropStash { oid, slot } => val(shelf::remove(core, &r, &oid, slot)?),
        Plan { request } => val(merge::plan(&r, &request)?),
        ResolvePending { pending, approved } => val(crate::pending::resolve_all(
            core,
            &r,
            &pending,
            &approved,
            &lock.cancel,
            progress,
        )?),
        Merge {
            request,
            stamp,
            approved,
        } => {
            match merge::apply(
                core,
                &r,
                &request,
                &stamp,
                &approved,
                &lock.cancel,
                progress,
            ) {
                Ok(o) => val(o),
                Err(e) => {
                    core.record(
                        &r,
                        "合并停止",
                        &format!("{} · {e}", request.target),
                        false,
                        "",
                        "",
                        "",
                    );
                    Err(e)
                }
            }
        }
        Bind {
            path,
            branch,
            base,
            back,
            title,
            target,
            expected_shared,
            share,
        } => {
            let t = get_tree(&r, &path)?;
            if t.branch != branch || branch.is_empty() {
                return Err("当前工作树分支有变。".into());
            }
            if !back.is_empty()
                && (protected(&back) || branch == back || resolve(dir, &local(&back)).is_err())
            {
                return Err("请指定有效的来源分支。".into());
            }
            if !base.is_empty() {
                resolve(dir, &base)?;
            }
            let mut info = t.info.unwrap_or_default();
            if info.base != base {
                info.base_oid.clear()
            }
            info.base = base;
            info.title = title;
            info.target = target;
            info.back = back;
            info.branch = branch;
            info.path = path.clone();
            worktree::save_info(core, &r, info, &expected_shared, share)?;
            val(())
        }
        InitTask { branch } => {
            ensure_branch(dir, &branch)?;
            if protected(&branch) || !branches(dir)?.is_empty() || !head(dir).is_empty() {
                return Err("仅能在空仓库中建立普通任务分支。".into());
            }
            let empty = input_tree(dir)?;
            git(dir, &["update-ref", &local(&branch), &empty, ""])?;
            core.record(&r, "初始化任务分支", &branch, true, "", &empty, "");
            val(empty)
        }
        Recover { from, to, name } => {
            let record = r.records.iter().any(|log| {
                log.from == from
                    && log.to == to
                    && from != to
                    && matches!(
                        log.action.as_str(),
                        "本地合并" | "合并并推送" | "本地提交" | "Pull"
                    )
            });
            if !record || !name.starts_with("rescue/") {
                return Err("请选择仓库记录中的合并、提交或拉取版本。".into());
            }
            parse_oid(&from)?;
            ensure_branch(dir, &name)?;
            git(dir, &["branch", "--no-track", &name, &from])?;
            core.record(
                &r,
                "创建恢复分支",
                &format!("已保留操作前版本 · {name}"),
                true,
                "",
                &from,
                "",
            );
            val(())
        }
        _ => Err("未知操作。".into()),
    }
}
fn input_tree(dir: &Path) -> Res<String> {
    let tree = input(dir, &["hash-object", "-w", "-t", "tree", "--stdin"], b"")?;
    input(
        dir,
        &["commit-tree", &tree],
        b"chore: initialize empty task branch\n",
    )
}
#[tauri::command]
pub async fn request(app: tauri::AppHandle, input: Input) -> Res<Value> {
    let core = app.state::<Arc<Core>>().inner().clone();
    if matches!(input.action, Action::Cancel) {
        core.stop(&input.job)?;
        return Ok(Value::Null);
    }
    let id = input.job.clone();
    tauri::async_runtime::spawn_blocking(move || {
        dispatch(&core, input, &move |phase, msg, percent| {
            let _ = app.emit(
                "operation-progress",
                json!({"job":id,"phase":phase,"message":msg,"percent":percent}),
            );
        })
    })
    .await
    .map_err(|e| format!("后台任务中断 · {e}"))?
}
