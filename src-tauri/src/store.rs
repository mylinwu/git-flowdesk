use crate::process::*;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentConfig {
    pub provider: String,
    pub models: BTreeMap<String, String>,
    pub binaries: BTreeMap<String, String>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub editor: String,
    pub target: String,
    pub mode: String,
    pub prod_mode: String,
    pub agent_mode: String,
    pub ai_disabled: bool,
    pub share: bool,
    pub prompt: String,
    pub refresh: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self{
            editor:String::new(),
            target:String::new(),
            mode:"local".into(),
            prod_mode:"pr".into(),
            agent_mode:"auto".into(),
            ai_disabled:false,
            share:true,
            prompt:"按 Conventional Commits 输出中文 Git 提交说明。第一行写类型、可选范围与简洁摘要。必要时空行后简述动机与改动。不猜测背景、任务号或测试结果。只返回提交说明，不使用 Markdown 围栏。".into(),
            refresh:true
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkInfo {
    pub path: String,
    pub title: String,
    pub branch: String,
    pub base: String,
    pub base_oid: String,
    pub back: String,
    pub target: String,
    pub shared: String,
    pub created: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub time: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
    pub from: String,
    pub to: String,
    pub link: String,
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Repo {
    pub id: String,
    pub name: String,
    pub root: String,
    pub common: String,
    pub prefs: Prefs,
    pub works: Vec<WorkInfo>,
    pub records: Vec<Record>,
    pub last_fetch: String,
    // 最近一次 prod 接收修复后的提交。来源分支后续移动或删除时，仍能在 Push 前校验。
    pub prod_fix_oid: String,
}
impl Repo {
    pub fn path(&self) -> &Path {
        Path::new(&self.root)
    }
    pub fn workspace(&self) -> Res<PathBuf> {
        let p = self.path().parent().ok_or("不支持在盘符根目录创建工作树")?;
        Ok(p.join(format!("{}.worktrees", self.name)))
    }
    pub fn ensure(&self) -> Res<()> {
        if common_dir(self.path())? != self.common {
            return Err("仓库位置已变化，请重新选择正确的仓库。".into());
        }
        Ok(())
    }
    pub fn info(&self, p: &Path) -> Option<&WorkInfo> {
        self.works.iter().find(|w| Path::new(&w.path) == p)
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Store {
    pub repos: Vec<Repo>,
    pub archived: BTreeMap<String, Repo>,
    pub current: String,
    pub agent: AgentConfig,
}
pub struct Core {
    pub home: PathBuf,
    pub notice: String,
    pub startup_path: String,
    pub startup_error: String,
    jobs: Mutex<Jobs>,
}
#[derive(Default)]
struct Jobs {
    active: Option<(String, Cancel)>,
    // 预检与注册写锁之间也允许取消。只认原任务的随机 ID，避免误停下一次合并。
    early: Vec<String>,
}
pub fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}
pub fn common_dir(path: &Path) -> Res<String> {
    Ok(git_dirs(path)?.0)
}
pub fn git_dirs(path: &Path) -> Res<(String, std::path::PathBuf)> {
    let output = git(
        path,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
            "--absolute-git-dir",
        ],
    )
    .map_err(|e| format!("请选择可访问的 Git 仓库或工作树。\n{e}"))?;
    let mut paths = output.lines();
    let common = paths.next().ok_or("无法定位 Git 共享目录")?;
    let git_dir = paths.next().ok_or("无法定位 Git 工作树目录")?;
    if paths.next().is_some() || !Path::new(git_dir).is_absolute() {
        return Err("Git 工作树路径无效".into());
    }
    Ok((path_label(&canonical(Path::new(common))?), git_dir.into()))
}
pub fn identify(folder: &Path) -> Res<Repo> {
    let folder = canonical(folder)?;
    let common = common_dir(&folder)?;
    let listing = raw(&folder, ["worktree", "list", "--porcelain", "-z"])?.success()?;
    let first = listing
        .stdout
        .split(|b| *b == 0)
        .next()
        .ok_or("没有可用的工作树")?;
    let p = checked_utf8(first)?;
    let root = canonical(Path::new(
        p.strip_prefix("worktree ").ok_or("主工作树无效")?,
    ))?;
    if git(&root, &["rev-parse", "--is-inside-work-tree"])? != "true"
        || common_dir(&root)? != common
    {
        return Err("请选择普通 Git 仓库，暂不支持裸仓库。".into());
    }
    let name = root
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Repository".into());
    let id = digest(&common);
    Ok(Repo {
        id,
        name,
        root: path_label(&root),
        common,
        ..Default::default()
    })
}
pub struct Busy<'a> {
    core: &'a Core,
    pub cancel: Cancel,
    _file: fs::File,
}
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.core.jobs.lock().unwrap().active = None
    }
}
fn config_lock(home: &Path) -> Res<fs::File> {
    let f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(home.join("workspace.lock"))
        .map_err(ioerr)?;
    f.lock().map_err(ioerr)?;
    Ok(f)
}
impl Core {
    pub fn new(home: PathBuf) -> Res<Self> {
        fs::create_dir_all(&home).map_err(ioerr)?;
        let _lock = config_lock(&home)?;
        let file = home.join("workspace.json");
        let mut notice = String::new();
        if file.try_exists().map_err(ioerr)?
            && serde_json::from_slice::<Store>(&fs::read(&file).map_err(ioerr)?).is_err()
        {
            let backup = home.join(format!("workspace-{}.invalid.json", token()));
            fs::rename(&file, &backup).map_err(ioerr)?;
            notice = format!(
                "配置文件无法读取，原件已保留在 {}。请重新选择仓库，核对工作树关联和 AI 设置。",
                path_label(&backup)
            );
        }
        Ok(Self {
            home,
            notice,
            startup_path: String::new(),
            startup_error: String::new(),
            jobs: Mutex::default(),
        })
    }
    pub fn store(&self) -> Res<Store> {
        let file = self.home.join("workspace.json");
        let mut data: Store = if file.try_exists().map_err(ioerr)? {
            serde_json::from_slice(&fs::read(&file).map_err(ioerr)?)
                .map_err(|_| "本地配置格式有误。已保留原文件，请重新启动。")?
        } else {
            Store::default()
        };
        if data.agent.provider.is_empty() {
            data.agent.provider = "codex".into()
        }
        Ok(data)
    }
    pub fn edit<F, T>(&self, f: F) -> Res<T>
    where
        F: FnOnce(&mut Store) -> T,
    {
        // 不同窗口可能同时管理不同仓库，先取文件锁再重读，防止较旧记录覆盖新配置。
        let _lock = config_lock(&self.home)?;
        let mut next = self.store()?;
        let r = f(&mut next);
        let tmp = self.home.join(format!("config-{}.tmp", token()));
        let encoded = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        let mut file = fs::File::create_new(&tmp).map_err(ioerr)?;
        file.write_all(&encoded).map_err(ioerr)?;
        file.sync_all().map_err(ioerr)?;
        drop(file);
        fs::rename(&tmp, self.home.join("workspace.json")).map_err(ioerr)?;
        Ok(r)
    }
    pub fn add(&self, path: &Path) -> Res<Repo> {
        let repo = identify(path)?;
        self.edit(|s| {
            s.current = repo.id.clone();
            let existing = s
                .repos
                .iter()
                .position(|x| x.id == repo.id)
                .map(|idx| s.repos.remove(idx))
                .or_else(|| s.archived.remove(&repo.id));
            if let Some(old) = existing {
                s.repos.insert(
                    0,
                    Repo {
                        root: repo.root,
                        name: repo.name,
                        ..old
                    },
                );
            } else {
                s.repos.insert(0, repo)
            }
            s.repos[0].clone()
        })
    }
    pub fn recent(&self) -> Res<Store> {
        let mut view = self.store()?;
        view.archived.clear();
        Ok(view)
    }
    pub fn forget(&self, id: &str) -> Res<()> {
        self.edit(|s| {
            if let Some(pos) = s.repos.iter().position(|r| r.id == id) {
                let repo = s.repos.remove(pos);
                s.archived.insert(repo.id.clone(), repo);
            }
            if s.current == id {
                s.current = s.repos.first().map(|r| r.id.clone()).unwrap_or_default();
            }
        })
    }
    pub fn repo(&self, id: &str) -> Res<Repo> {
        let r = self
            .store()?
            .repos
            .into_iter()
            .find(|r| r.id == id)
            .ok_or("需要先打开仓库")?;
        r.ensure()?;
        Ok(r)
    }
    pub fn update(&self, repo: &Repo, act: impl FnOnce(&mut Repo)) -> Res<()> {
        self.edit(|s| {
            if let Some(r) = s
                .repos
                .iter_mut()
                .chain(s.archived.values_mut())
                .find(|r| r.id == repo.id)
            {
                act(r)
            }
        })
    }
    pub fn lock(&self, r: &Repo, job: &str) -> Res<Busy<'_>> {
        let mut jobs = self.jobs.lock().unwrap();
        if let Some(i) = jobs.early.iter().position(|id| id == job) {
            jobs.early.swap_remove(i);
            return Err("已取消，未执行写入。".into());
        }
        if jobs.active.is_some() {
            return Err("当前有其他写操作正在执行，等待完成后再操作。".into());
        }
        let f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(Path::new(&r.common).join("flowdesk.lock"))
            .map_err(ioerr)?;
        f.try_lock().map_err(|_| "另一窗口正在更新此仓库。")?;
        let cancel = Arc::new(AtomicBool::new(false));
        jobs.active = Some((job.to_string(), cancel.clone()));
        Ok(Busy {
            core: self,
            cancel,
            _file: f,
        })
    }
    pub fn stop(&self, job: &str) -> Res<()> {
        if job.is_empty() || job.len() > 100 {
            return Err("任务标识无效。".into());
        }
        let mut jobs = self.jobs.lock().unwrap();
        if let Some((id, c)) = jobs.active.as_ref() {
            if id == job {
                c.store(true, Ordering::SeqCst);
                return Ok(());
            }
        }
        jobs.early.truncate(15);
        jobs.early.insert(0, job.to_string());
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        r: &Repo,
        action: &str,
        detail: &str,
        ok: bool,
        from: &str,
        to: &str,
        link: &str,
    ) {
        let _ = self.update(r, |repo| {
            repo.records.insert(
                0,
                Record {
                    time: now(),
                    action: action.to_string(),
                    detail: clean_error(detail),
                    ok,
                    from: from.into(),
                    to: to.into(),
                    link: link.into(),
                },
            );
            repo.records.truncate(160);
        });
    }
}
