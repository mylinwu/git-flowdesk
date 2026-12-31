# 参与 FlowDesk

项目聚焦多任务 Git 开发。欢迎先用内置练习仓库验证问题，描述能省掉的一步、失败后的可恢复性，或界面里难以判断的操作结果。项目许可证尚待权利人确认。在许可确定前，请先讨论，不提交需要界定授权的外部代码。

## 环境与最短验证路径

Windows x64，Git for Windows、WebView2、Visual Studio C++ 构建工具、Windows SDK、Rust MSVC、Node 24 与 `pnpm@10.33.2`。参考 [Tauri Windows 环境](https://v2.tauri.app/start/prerequisites/)。常规测试不要求 AI 或 GitHub 登录。

```powershell
pnpm install --frozen-lockfile
pnpm desktop dev
```

在另一窗口按需运行以下命令。执行打包前关闭开发实例。

```powershell
pnpm format:check
pnpm check
pnpm lint:rust
pnpm notices
pnpm build:desktop
$env:FLOWDESK_TEST_BINARY = (Resolve-Path -LiteralPath 'src-tauri/target/release/flowdesk.exe').Path
node tests/files.mjs
node tests/stashes.mjs
node tests/recovery.mjs
node tests/navigation.mjs
```

- `pnpm format` 会修改文件。`pnpm check` 运行前端类型检查、规则测试和 Rust 真实 Git 测试。`pnpm e2e` 覆盖桌面主流程、并发更新与本机远程。`pnpm e2e:layout` 检查窄屏、主题与大仓库。
- `pnpm e2e:ai` 会调用已配置的本机 CLI，可能联网并计费。仅在允许发送合成数据时单独执行。涉及合并与搁置恢复的联动改动，可额外运行 `node tests/mergeRecovery.mjs --live-ai` 验证连续两轮冲突和本机远程收到的内容。`pnpm e2e:remote` 可访问指定远程，需另行指定授权的空白实验仓库。两者均不进入常规 CI。
- `.lab` 存测试仓库、Git 数据与隔离 WebView 配置。`.artifacts` 存测试日志、截图与生成的组件声明。勿上传这些目录或本机工作区配置。
- 发布构建见 [README](README.md)。CI 使用只读权限运行独立的 Windows 验证，不发布、不签名、不需要密钥。

## 修改原则

| 改动 | 检查点 |
| --- | --- |
| 界面与交互 | 鼠标、右键和快捷键进入相同的操作。验证空态、长路径、中文、浅深主题和最窄窗口。只用虚构数据截图 |
| Git 写入 | 执行前重新核对仓库、方向、引用和工作区状态。用独立测试仓库验证成功、阻止、取消、部分成功，检查其他工作树与暂存内容 |
| 工作树 | 对缺失、锁定、未知链接及被忽略文件给出原因。清理不能以递归强删为兜底 |
| 本机 CLI | 最小化传入内容。测试关闭 AI、返回不完整、旧请求晚到和用户已有手改。不要记录提示词、令牌和原始差异 |
| 新依赖 | 更新对应锁文件，运行 `pnpm notices`。核对来源、许可和新增运行权限。不要为单个交互引入独立应用框架 |

## 从哪段代码开始

先读 [架构与交互决策](docs/架构与交互决策.md) 和 [技术设计](docs/技术设计.md)。快速定位使用 `src/lib/search.ts`，任务建议使用 `taskPolicy.ts`，文件树与选区使用 `fileTree.ts`。Git 入口在 `src-tauri/src/api.rs`。修复问题时，优先补能重现原问题的测试。

提交首行使用 `type(scope): 摘要` 或 `type: 摘要`。正文记录原因、影响和实际验证。PR 请说明场景、数据影响、如何恢复、未验证项。安全问题请按 [安全说明](SECURITY.md) 私下报告。
