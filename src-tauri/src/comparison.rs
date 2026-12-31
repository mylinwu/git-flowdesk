use crate::{process::*, repository::*};
use serde::Serialize;
use std::path::Path;

// 限制 IPC 传输量，仍返回确切文件总数。补丁仅在打开单个文件时读取。
pub const MAX_FILES: usize = 1_000;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub before: String,
    pub after: String,
    pub ahead: usize,
    pub behind: usize,
    pub file_count: usize,
    pub files: Vec<FileChange>,
}

pub fn compare(dir: &Path, base: &str, subject: &str, fork: bool) -> Res<Comparison> {
    // 只接受不可变的完整对象 ID，保证文件列表和逐文件补丁使用同一对版本。
    parse_oid(base)?;
    parse_oid(subject)?;
    let before = if fork {
        let parents = git(dir, &["merge-base", "--all", base, subject])
            .map_err(|_| "找不到共同祖先，请改用「两端快照」或检查浅克隆的历史。")?;
        if parents.lines().count() != 1 {
            return Err(
                "有多个共同祖先，请比较两端快照，或使用合并预检查看 Git 的处理结果。".into(),
            );
        }
        parse_oid(&parents)?.to_string()
    } else {
        base.to_string()
    };
    let counts = git(
        dir,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("{base}...{subject}"),
            "--",
        ],
    )?;
    let mut fields = counts.split_whitespace();
    let mut count = || {
        fields
            .next()
            .and_then(|v| v.parse::<usize>().ok())
            .ok_or("无法统计独有提交数")
    };
    let behind = count()?;
    let ahead = count()?;
    let mut files = files_between(dir, &before, subject)?;
    let file_count = files.len();
    files.truncate(MAX_FILES);
    Ok(Comparison {
        before,
        after: subject.into(),
        behind,
        ahead,
        file_count,
        files,
    })
}
