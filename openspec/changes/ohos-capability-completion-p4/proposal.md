# Proposal

## Why

P3 已把 ability 基线迁到 Tauri 3.0 栈并打通 notification，但文件对话框仍返回空
`vec![]`、剪贴板只有 WebView 内可用，deep-link / url / autostart / permission 没有运行时
API；同时生成的 OHOS 工程只 vendor 并注册 5 个插件。不补 P4，P5/P6 的窗口与菜单能力缺少
可复用的插件接线范式，P8 也无法对完整桌面能力做发布验证。

## What Changes

- `packages/desktop`：`file_upload.rs` 增加 `#[cfg(target_env = "ohos")]` 分支调用
  `plugin-files`；新增 `file_dialog` / `clipboard` / `url` / `deep_link` / `autostart` /
  `permission` 模块；`protocol.rs` 在 OHOS 上用工作线程等待系统选择结果（不阻塞主线程，
  不使用 tokio）；`launch_ohos.rs` 注册 6 个 bridge 插件并缓存 `OpenHarmonyApp`；
  `Cargo.toml` 增加 6 个 plugin crate 的 path 依赖与 `futures`（仅 OHOS target）。
- `packages/cli`：`OHOS_ABILITY_PACKAGES` 增加 6 个插件包；`EntryAbility.ets.hbs`
  增加对应 import 与 `bridgePlugins` 工厂；新增 `[ohos]` 配置（`permissions` /
  `url_schemes`），`module.json5.hbs` 渲染去重后的 `requestPermissions` 与深链 skills；
  扩展模板一致性单测覆盖三处注册面。
- `example-ohos-runner`：新增 4 条自动/side-effect、4 条 Manual 用例与一个手动操作面板；
  手动用例文本归档到 `notes/manual-tests-ohos.md` 新增的 Files / Clipboard 与 System 章节。
- 不修改 `examples/08-apis/`（无新增 patch）；不改动非 OHOS 桌面/移动端行为。

## Capabilities

### New Capabilities

- `ohos-file-dialog`: OHOS 系统文件/目录/保存选择器与 HTML 文件输入、URI→路径转换。
- `ohos-clipboard`: OHOS 系统剪贴板文本/HTML/图片读写、清空与读权限缺失降级。
- `ohos-system-integration`: 外部 URL、目录定位、深链、自启设置与权限申请。
- `ohos-ability-bootstrap`: 生成工程的插件 vendoring、EntryAbility 工厂注册、
  Rust 依赖、权限与深链 scheme 声明的一致性约束。

### Modified Capabilities

无（当前 `openspec/specs/` 为空）。

## Impact

- 依赖 p3（Tauri 3.0 ability 基线、notification 接线、tag `ohos-baseline-p3`）。
- 为 p8 提供完整的文件/剪贴板/系统集成能力清单与 release 冒烟项。
- 影响 `dioxus-desktop` 的 OHOS target 依赖与公开模块面；host/Android/iOS 行为不变。
- 报告 schema（NDJSON + JSON + hilog `DioxusRunner`）不改变，只新增用例 id。
