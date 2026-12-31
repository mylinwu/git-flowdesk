use crate::{process::*, store::*, worktree};
use std::fmt::Write as _;
use std::{fs, path::Path};

struct Example {
    stream: String,
    now: i64,
}
impl Example {
    fn revision(
        &mut self,
        id: u32,
        from: u32,
        branch: &str,
        author: &str,
        msg: &str,
        files: &[(&str, &str)],
    ) {
        let timestamp = self.now - (10 - id as i64) * 3100;
        let s = &mut self.stream;
        writeln!(s,"commit refs/heads/{branch}\nmark :{id}\ncommitter {author} <demo@example.invalid> {timestamp} +0800\ndata {}\n{msg}",msg.len()).unwrap();
        if from > 0 {
            writeln!(s, "from :{from}").unwrap();
        }
        for (path, content) in files {
            writeln!(
                s,
                "M 100644 inline {path}\ndata {}\n{content}",
                content.len()
            )
            .unwrap();
        }
        s.push('\n');
    }
}
fn write(dir: &Path, path: &str, content: &str) -> Res<()> {
    let to = dir.join(path);
    fs::create_dir_all(to.parent().unwrap()).map_err(ioerr)?;
    fs::write(to, content).map_err(ioerr)
}
fn sample_history() -> String {
    let mut h = Example {
        stream: String::new(),
        now: chrono::Local::now().timestamp(),
    };
    h.revision(1,0,"master","林雨","chore: 初始化订单管理项目",&[
       ("README.md","# Atlas Web\n\n这是本地 Git 练习仓库。示例代码仅用于演示差异和合并。\n"),
       (".gitignore","node_modules/\n.cache/\n.env.local\n"),
       ("package.json","{\"name\":\"atlas-web\",\"private\":true,\"version\":\"1.0.0\"}\n"),
       ("src/session.ts","export function onExpired() {\n  clearToken()\n}\n"),
       ("src/guard.ts","export const guard = {\n  duration: 60,\n}\n"),
       ("src/order/columns.ts","import { schema } from './schema'\nimport type { Column } from './types'\n\nexport function getColumns(\n  fields: string[]\n): Column[] {\n  const columns = schema.columns\n  return columns.filter(column => {\n    return fields.includes(column.id)\n  })\n}\n"),
       ("src/order/export.ts","import { getColumns } from './columns'\n\nexport function exportOrders(rows, fields) {\n  const columns = getColumns(fields)\n  return toExcel(rows, columns)\n}\n"),
    ]);
    h.revision(
        2,
        1,
        "master",
        "周宁",
        "fix(session): 过期后清除缓存并保留审计记录",
        &[
            (
                "src/session.ts",
                "export function onExpired() {\n  clearToken()\n  clearUserCache()\n}\n",
            ),
            (
                "src/guard.ts",
                "export const guard = {\n  duration: 30,\n  audit: true,\n}\n",
            ),
        ],
    );
    h.revision(
        3,
        2,
        "feature/order-export",
        "陈一",
        "feat(order): 定义订单字段和列类型",
        &[
            (
                "src/order/schema.ts",
                "export const schema = {\n  columns: [{ id: 'id' }, { id: 'amount' }]\n}\n",
            ),
            (
                "src/order/types.ts",
                "export type Column = { id: string; label?: string }\n",
            ),
        ],
    );
    h.revision(
        4,
        3,
        "feature/order-export",
        "周宁",
        "feat(order): 增加订单导出入口",
        &[(
            "src/order/OrderList.vue",
            "<template>\n  <ExportButton :filters=\"filters\" />\n</template>\n",
        )],
    );
    h.revision(
        5,
        2,
        "feature/team-filter",
        "许航",
        "feat(team): 按团队筛选活跃成员",
        &[(
            "src/team.ts",
            "export const activeMembers = team => team.filter(person => person.active)\n",
        )],
    );
    h.revision(6,2,"test","林雨","fix(export): 导出前隐藏客户联系方式",&[
        ("src/order/export.ts","import { getColumns } from './columns'\n\nexport function exportOrders(rows, fields) {\n  const columns = getColumns(fields)\n  return toExcel(mask(rows), columns)\n}\n")]);
    h.revision(
        7,
        1,
        "fix/login-timeout",
        "苏琳",
        "fix(login): 会话过期时避免重复跳转",
        &[
            (
                "src/session.ts",
                "export function onExpired() {\n  clearToken()\n  redirectToLoginOnce()\n}\n",
            ),
            (
                "src/guard.ts",
                "export const guard = {\n  duration: 60,\n  redirectOnce: true,\n}\n",
            ),
        ],
    );
    h.revision(
        8,
        2,
        "fix/price-rounding",
        "周宁",
        "fix(price): 统一订单金额的精度",
        &[(
            "src/order/price.ts",
            "export const round = (price: number) => Math.round(price * 100) / 100\n",
        )],
    );
    h.revision(9,4,"wt/export-columns","陈一","feat(order): 按当前视图导出订单列\n\n导出时沿用当前视图的列顺序，未指定视图时保留默认配置。",&[
        ("src/order/columns.ts","import { schema } from './schema'\nimport type { Column } from './types'\n\nexport function getColumns(\n  fields: string[],\n  view?: Column[]\n): Column[] {\n  const columns = view ?? schema.columns\n  if (!fields.length) return columns\n\n  return columns.filter(column => {\n    return fields.includes(column.id)\n  })\n}\n"),
        ("src/order/export.ts","import { getColumns } from './columns'\n\nexport function exportOrders(rows, fields, view) {\n  const columns = getColumns(fields, view)\n  return toExcel(rows, columns)\n}\n"),
        ("tests/columns.spec.ts","it('优先使用当前视图的列', () => {\n  expect(getColumns([], view)).toEqual(view)\n})\n")]);
    h.stream
        .push_str("reset refs/heads/dev\nfrom :2\n\nreset refs/heads/prod\nfrom :2\n\ndone\n");
    h.stream
}
pub fn create(core: &Core) -> Res<Repo> {
    let parent = core.home.join("examples");
    fs::create_dir_all(&parent).map_err(ioerr)?;
    let lab = parent.join(&token()[..10]);
    fs::create_dir(&lab).map_err(ioerr)?;
    let root = lab.join("atlas-web");
    fs::create_dir(&root).map_err(ioerr)?;
    git(&root, &["init", "-b", "master"])?;
    for (key, val) in [
        ("user.name", "FlowDesk Lab"),
        ("user.email", "demo@example.invalid"),
        ("commit.gpgSign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(&root, &["config", "--local", key, val])?;
    }
    input(
        &root,
        &["fast-import", "--quiet", "--done"],
        sample_history().as_bytes(),
    )?;
    git(&root, &["checkout", "master"])?;
    let origin = lab.join("origin.git");
    git(
        &lab,
        &["init", "--bare", "-b", "master", path_str(&origin)?],
    )?;
    git(&root, &["remote", "add", "origin", path_str(&origin)?])?;
    git(&root, &["push", "-u", "origin", "--all"])?;
    write(
        &root,
        "node_modules/.example",
        "练习用的空依赖目录。不会下载依赖。\n",
    )?;
    let r = core.add(&root)?;
    let _guard = core.lock(&r, "example")?;
    let mut info = Vec::new();
    for (branch, base, title, back) in [
        (
            "wt/export-columns",
            "feature/order-export",
            "自定义订单导出列",
            true,
        ),
        ("fix/login-timeout", "master", "登录超时后重复跳转", false),
    ] {
        let tree = worktree::create(
            core,
            &r,
            &worktree::Create {
                kind: "existing".into(),
                base: String::new(),
                branch: branch.into(),
                title: title.into(),
                target: "test".into(),
                share: true,
            },
        )?;
        let base_oid = git(&root, &["merge-base", base, branch])?;
        info.push((
            tree.path.clone(),
            local(base),
            base_oid,
            if back {
                base.to_string()
            } else {
                String::new()
            },
        ));
        if back {
            let path = Path::new(&tree.path);
            write(path,"src/order/OrderList.vue","<template>\n  <ExportButton :filters=\"filters\" :view=\"activeView\" />\n</template>\n")?;
            write(
                path,
                "src/order/format.ts",
                "export const formatAmount = (value: number) => value.toFixed(2)\n",
            )?;
            write(path,"tests/columns.spec.ts","it('优先使用当前视图的列', () => {\n  expect(getColumns([], view)).toEqual(view)\n})\n\nit('未指定视图时使用默认配置', () => {\n  expect(getColumns([])).toEqual(schema.columns)\n})\n")?;
        }
    }
    core.update(&r, |d| {
        for (path, base, oid, back) in info {
            if let Some(item) = d.works.iter_mut().find(|w| w.path == path) {
                item.base = base;
                item.base_oid = oid;
                item.back = back;
            }
        }
        d.last_fetch = now()
    })?;
    core.repo(&r.id)
}
