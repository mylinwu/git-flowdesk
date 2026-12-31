# FlowDesk

**一个围绕工作树、提交和跨分支合并设计的 Windows Git 桌面工具。** 选中分支即可看提交与差异，拖动来源到目标即可预检合并。你可以留在自己的工作目录里，同时推进几个任务。

![工作区按目录查看改动，勾选范围与代码差异并排展示](docs/screenshots/tree.png)

## 从一个任务开始

仓库提供源码和[实机导览](docs/实机导览.html)。在 Windows x64 上可按[开发与验证](#开发与验证)从源码运行。已有免安装包时，解压后打开 `FlowDesk.exe`。需要 Git for Windows 和 WebView2，测试使用 Git 2.53.0。请只打开可信仓库，当前候选版未签名。

首次进入点「试用示例仓库」。这会在本机创建一个可以真实提交、合并和推送的练习项目，配套远程也在本机。可以先不用 AI。若启用 AI，所选的本机 CLI 可能将代码片段发给模型服务并产生费用。

| 我想做什么 | 最短路径 |
| --- | --- |
| 选仓库或找任务 | `Ctrl+O` 选本地仓库，`Ctrl+P` 找分支、工作树或文件，`Ctrl+Alt+W` 看任务进度 |
| 只看一个目录的改动 | 打开「更改」，展开默认文件树。勾目录选择本次提交范围，悬停文件使用 `＋` 或 `−` 实际修改暂存区 |
| 提交一组文件 | `Ctrl+Shift+G` 从所选差异生成说明，直接在输入框修改，`Ctrl+Enter` 执行提交 |
| 临时换任务 | `Ctrl+Shift+S` 搁置当前工作树。可以预览改动，再选工作树恢复 |
| 有草稿时同步代码 | 预览 Pull 或合并。写入前自动搁置目标工作树，更新后恢复暂存范围，恢复冲突沿用当前 AI 策略 |
| 比较与合并 | `Ctrl+Shift+D` 对比两个分支。把来源拖到目标，确认范围，选择仅本地、推送或发起 GitHub PR |
| 接手 IDE 中已有的合并 | 「更改 → AI 批量解决并暂存」，确认整次合并提交 |
| 检查之前的操作 | 「操作记录」比较前后版本，必要时从原提交新建恢复分支 |

![按任务状态提示下一步](docs/screenshots/overview.png)

- [快速开始](docs/快速开始.md) 可直接跟着练习仓库操作。[离线实机导览](docs/实机导览.html) 在浏览器中逐步查看桌面端截图。
- [操作指南](docs/使用指南.md) 说明任务合回、提测、多来源合并、共享依赖和失败恢复。
- [架构与交互决策](docs/架构与交互决策.md)、[技术设计](docs/技术设计.md) 和 [验证记录](docs/验证记录.md) 记录实现、边界与测试。
- [本版更新](CHANGELOG.md)、[安全说明](SECURITY.md)、[参与指南](CONTRIBUTING.md) 与 [第三方组件](THIRD_PARTY.md)。

## 写入前需要知道

- 默认只在本地合并。未提交的来源改动不会进入目标，已检出目标会在对应工作树更新。`master` 和 `main` 只允许从已配置的同名上游快进。没有强推、部署或自动回合主干入口。
- 「搁置」使用仓库共用的 Git Stash，包含暂存区。未跟踪文件默认包含，忽略文件保留在原地。手动恢复默认保留记录。自动恢复核对成功后才清掉本次记录。恢复受阻时先检查工作树和搁置，避免重复合并。
- 本机 AI CLI 可在仓库设置里关闭。默认信任通过结构检查且明确的文本冲突答案。风险文件、复杂 Git 状态或不确定的结果会停止或要求确认。自动检查无法证明业务逻辑正确。

## 开发与验证

使用 Tauri 2、Rust、Vue 3、TypeScript、Vite。差异由 diff2html、jsdiff 和 highlight.js 展示，使用 DOMPurify 清洗。Git 使用本机可执行文件，保留已配置的身份与钩子。

在 Windows 上准备 [Tauri 开发环境](https://v2.tauri.app/start/prerequisites/)、Git、Node 24 和 `pnpm@10.33.2`。本次使用 Rust MSVC 1.99.1。首次打包需准备 Tauri NSIS 工具。

```powershell
git clone https://github.com/mylinwu/git-flowdesk.git
Set-Location -LiteralPath git-flowdesk
pnpm install --frozen-lockfile
pnpm desktop dev
```

`pnpm dev` 只启动前端服务。通过桌面程序的 `--repo` 参数指定已检出的本地目录。使用绝对路径环境变量 `FLOWDESK_HOME` 可以隔离测试配置。

```powershell
pnpm format:check
pnpm check
pnpm lint:rust
pnpm build:desktop
$env:FLOWDESK_TEST_BINARY = (Resolve-Path -LiteralPath 'src-tauri/target/release/flowdesk.exe').Path
pnpm e2e
pnpm e2e:layout
```

普通测试使用本机仓库。需要模型额度或远程授权的测试单独运行，见[验证记录](docs/验证记录.md)。练习项目和输出分别在被忽略的 `.lab`、`.artifacts`。

## 交付状态

`pnpm package` 构建 Windows 桌面程序和安装包。`pnpm release` 用于干净的 Git 工作区，同时生成源码归档、免安装包、单文件导览、组件声明与校验文件。`pnpm verify:release` 重新逐项比对。构建脚本不会上传或公开文件。

当前为 0.2.1 候选版。项目本身的许可证待权利人确认。打包的第三方声明只涉及各自组件。
