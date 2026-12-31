use crate::{process::*, repository::work_dir, store::Repo};
use std::{path::PathBuf, process::Command};

// 只从已知的安装路径启动桌面程序，避免同名 code.cmd 抢占或控制台闪烁。
fn installed() -> Vec<(&'static str, PathBuf)> {
    let roots = [
        std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Programs")),
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("ProgramFiles(x86)").map(PathBuf::from),
    ];
    [
        ("VS Code", "Microsoft VS Code/Code.exe"),
        ("Cursor", "cursor/Cursor.exe"),
        ("Qoder IDE", "Qoder IDE/Qoder IDE.exe"),
        ("Windsurf", "Windsurf/Windsurf.exe"),
        (
            "VS Code Insiders",
            "Microsoft VS Code Insiders/Code - Insiders.exe",
        ),
    ]
    .into_iter()
    .filter_map(|(label, rel)| {
        roots
            .iter()
            .flatten()
            .filter(|r| r.is_absolute())
            .map(|r| r.join(rel))
            .find(|p| p.is_file())
            .map(|exe| (label, exe))
    })
    .collect()
}

pub fn names() -> Vec<String> {
    installed()
        .into_iter()
        .map(|(name, _)| name.to_owned())
        .collect()
}

pub fn open(repo: &Repo, path: &str, editor: &str) -> Res<()> {
    let (_, exe) = installed()
        .into_iter()
        .find(|(label, _)| *label == editor)
        .ok_or("没有找到指定的编辑器。请在仓库设置中重新选择。")?;
    let dir = work_dir(repo, path)?;
    let mut command = Command::new(exe);
    command.arg("--new-window").arg(&dir);
    let mut child = command.spawn().map_err(ioerr)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
