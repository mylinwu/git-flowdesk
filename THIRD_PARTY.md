# 第三方组件与署名

`pnpm notices` 读取当前安装的前端生产依赖和 `cargo metadata --locked --filter-platform x86_64-pc-windows-msvc` 的解析结果。从组件目录提取许可、版权和通知文本，按文本 SHA-256 去重。Windows 分发物包含以下两个文件。

- `THIRD_PARTY_NOTICES.txt` 列出组件版本、上游来源和许可正文。
- `dependencies.json` 按包名、生态与版本列出对应的文本指纹，便于复核。

其中包括部分仅参与构建的 Rust 包。清单不等同于完整的法律意见或标准 SBOM。依赖有各自的授权，项目自身的许可证仍需单独确认。系统 Git、编辑器和用户自行安装的 AI CLI 不随应用分发。

## 补充文本来源

以下固定版本的包在本机解析的包根目录没有完整声明。脚本只对指定版本使用备份文本。升级后需要重新核对。

| 组件 | 处理 |
| --- | --- |
| `alloc-stdlib@0.3.0` | [上游许可](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE) 保存在 `third-party/alloc-stdlib.BSD-3-Clause.txt` |
| `tauri-plugin@2.8.1` | [Tauri 的 MIT 文本](https://github.com/tauri-apps/tauri/blob/e8a798648533627cda58889c09ec970a47e56dc8/LICENSE-MIT) 保存在 `third-party/tauri-plugin.MIT.txt` |
| `webview2-com@0.39.1`、`webview2-com-sys@0.39.1`、`webview2-com-macros@0.8.1` | [上游版本一](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) 与 [版本二](https://github.com/wravery/webview2-rs/blob/dffa41a8a46d3f5565eefbff2de57d38d399f158/LICENSE) 使用相同文本，保存在 `third-party/webview2-rs.MIT.txt` |
| `selectors@0.41.0` | 使用同一依赖集中 `cssparser` 的标准 [MPL 2.0 正文](https://www.mozilla.org/en-US/MPL/2.0/)。未修改这些上游文件。对应版本源码见 [selectors](https://crates.io/crates/selectors/0.41.0) |

发布前仍需逐项复核双重许可选项、字体再分发、源码可获取性、商标与新增组件。若后续修改上游代码，要重新核对适用条款并更新来源和声明。
