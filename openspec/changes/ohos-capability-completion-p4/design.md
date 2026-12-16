# Design — ohos-capability-completion-p4

## Context

本 change 依赖 p3（Tauri 3.0 ability 栈，tag `ohos-baseline-p3`）。当前状态：

- `packages/desktop/src/file_upload.rs`：`FileDialogRequest` 已解析 `accept/multiple/directory`，
  OHOS 落入 `not(any(win/mac/linux-non-ohos/bsd))` 组，`get_file_event*` 返回空 `vec![]`；
  rfd 分支使用私有的 `Filters` 枚举把 `.ext` / `audio/*` / `video/*` / `image/*`
  映射为扩展名（`file_upload.rs:253-283`）。
- `packages/desktop/src/protocol.rs`：`file_dialog_responder_sync` 在
  `tokio_runtime` feature 下用 `tokio::spawn`（`protocol.rs:201`），OHOS 启动路径没有
  tokio runtime；`respond_to_file_dialog` 对每个路径 `std::fs::metadata(...)?`
  （`protocol.rs:230-233`），其中一个路径失败会丢弃整个表单结果。
- `packages/desktop/src/lib.rs`：`mod file_upload` 私有；`pub mod notification`
  是“纯类型/校验常编译 + `#[cfg(target_env = "ohos")] mod imp`”的范式。
- `packages/desktop/src/launch_ohos.rs:36-114`：`setup_ohos_runtime` 幂等注册
  Webview/Window/AppControl/Resource/Notification 五个 bridge 插件，随后
  `notification::init(&ohos_app)`。
- `packages/desktop/Cargo.toml`：`[target.'cfg(target_env = "ohos")'.dependencies]`
  只有 ability + 4 个 bridge 插件 crate（app-control/notification/resource/window；
  webview 由 wry 提供）；`futures` 已是 workspace 依赖（根 `Cargo.toml:225`）。
- `packages/cli/src/build/request.rs:4003` 的 `OHOS_ABILITY_PACKAGES` 有 6 项
  （native_ability + 5 插件）；`:4169` 的 `prune_ohos_vendor` 按该表清理；
  `:4251-4305` 的模板一致性测试覆盖 import、工厂、通知 scheme、prune。
- `EntryAbility.ets.hbs:1-33` 只有 5 个插件 import 与 6 个工厂
  （Window/AppControl/Webview/WebviewSync/Resource/Notification）。
- `module.json5.hbs` 的 `requestPermissions` 只有 `ohos.permission.INTERNET`，
  `skills` 只有 home。
- `packages/cli/src/config/dioxus_config.rs` 无 OHOS 段；`manifest.rs` 有
  `DeepLinkConfig.schemes`，无 `OhosConfig`。
- 六个新插件 crate 与 ArkTS 包已在 `DIOXUS_OHOS_ABILITY_SRC` 指向的 checkout
  （workspace 根的 `deps-tauri3/openharmony-ability`）：Rust crate 名
  `openharmony-ability-plugin-{files,clipboard,url,deep-link,autostart,permission}`，
  ArkTS 包名 `@ohos-rs/ability-plugin-*`（`oh-package.json5` 的 `version` 为
  `1.0.0-beta.8`，与 `OHOS_ABILITY_REGISTRY_VERSION` 一致），hvigor 模块名分别为
  `plugin_files` / `plugin_clipboard` / `plugin_url` / `plugin_deep_link` /
  `plugin_autostart` / `plugin_permission`（各自 `src/main/module.json5`）。这六个
  新插件 HAR 的 `module.json5` 均不含 `requestPermissions`，不会与 entry 的权限声明
  竞争；`native_ability` 自带的窗口权限不在此约束内。
- `example-ohos-runner` 现有 10 条用例；`tests/notification.rs` 展示
  `cfg(target_env="ohos")` + `timeout::with_timeout` 的写法；harness 的 Manual 用例
  携带 `manual_reason`。

约束（来自 roadmap 跨 phase 架构约束 1–8）：能力接线只走 `#[cfg(target_env = "ohos")]`；
测试钩子只在 `autotest + ohos`；无 tokio，异步用 `futures-timer`/`futures`；
tao/wry/ability 同组；报告 schema 不变。

## Goals

- OHOS 文件对话框（open/save/folder、filters、多选）返回真实 URI，HTML `<input type=file>`
  可用；等待期间主线程不阻塞。
- 剪贴板文本/HTML/图片读写与 clear；读权限缺失降级为“空”而非错误。
- `open_url` / `reveal_in_dir` / 深链 initial+latest / 自启 enable+disable+is_enabled /
  权限申请均有运行时 API。
- 生成工程在 vendoring、EntryAbility 工厂、Rust 依赖、module.json5 权限/深链声明四处
  一致且可单测。
- 每个能力有宿主机 UT、runner auto/side-effect 用例、manual 文本归档。

## Non-Goals

- 不实现媒体库 URI（`file://media/...`）到文件路径的映射；p4 只接受 `file://docs/` 与
  `file:///`，其余剔除并记录。
- 不实现 `plugin-files` 的 `trash_item` / `file_icon`、`plugin-url` 的 `open_file`
  （本 phase 的 API 面只到 roadmap SC1/SC3）。
- 不把统一 `[permissions]` 段映射为 OHOS 权限名；OHOS 使用显式 `[ohos] permissions`。
- 不在非 OHOS 平台实现这些 API 的空桩；非 OHOS 编译面只保留纯校验函数。
- 不修改 `examples/08-apis/`（p4 无新增 patch）。
- 不评估 release 体积/TLS（p8）。

## Decisions

### D1 模块形态：纯校验常编译，桥接实现 `cfg(target_env = "ohos")`

六个能力模块统一采用 `notification.rs` 的形态：

```text
pub mod clipboard;           // 纯函数 + #[cfg(ohos)] mod imp，imp 内容经 pub use 导出
pub mod file_dialog;         // 纯类型/校验/URI 转换 + #[cfg(ohos)] imp::show
pub mod permission;          // PermissionResult + validate_permissions + #[cfg(ohos)] imp
pub mod url;                 // validate_url/validate_reveal_path + #[cfg(ohos)] imp
#[cfg(target_env = "ohos")] pub mod autostart;
#[cfg(target_env = "ohos")] pub mod deep_link;
```

`autostart` / `deep_link` 没有可在宿主机测试的纯逻辑，故整模块只在 OHOS 编译，避免
扩大非 OHOS 公共面。其余模块的公共项必须带文档注释（`lib.rs` 有
`#![deny(missing_docs)]`）。

备选：所有模块整段 `cfg(ohos)`。拒绝原因：`file_upload.rs` 在非 OHOS 仍需共享
accept 映射；且校验逻辑无法宿主机 UT。

### D2 三个注册面单一事实源

三处必须同步，且由测试强制：

1. `packages/cli/src/build/request.rs::OHOS_ABILITY_PACKAGES` 追加

| relative | package | module |
|---|---|---|
| `plugins/files` | `@ohos-rs/ability-plugin-files` | `plugin_files` |
| `plugins/clipboard` | `@ohos-rs/ability-plugin-clipboard` | `plugin_clipboard` |
| `plugins/url` | `@ohos-rs/ability-plugin-url` | `plugin_url` |
| `plugins/deep-link` | `@ohos-rs/ability-plugin-deep-link` | `plugin_deep_link` |
| `plugins/autostart` | `@ohos-rs/ability-plugin-autostart` | `plugin_autostart` |
| `plugins/permission` | `@ohos-rs/ability-plugin-permission` | `plugin_permission` |

2. `EntryAbility.ets.hbs` 增加六个 import 与六个
`new LazyPlugin(() => new <Factory>())`：`FilesPlugin`、`ClipboardPlugin`、`UrlPlugin`、
`DeepLinkPlugin`、`AutostartPlugin`、`PermissionPlugin`。新增常量
`OHOS_PLUGIN_FACTORIES: &[(&str, &str)]`（package, factory）作为 CLI 测试的映射表。
3. `packages/desktop/Cargo.toml` 的 OHOS target 段增加六个
`openharmony-ability-plugin-*` path 依赖与 `futures = { workspace = true }`。

`prune_ohos_vendor` 已按 `OHOS_ABILITY_PACKAGES` 工作，无需改逻辑；扩展测试覆盖
`plugins/files-old` 这类过期目录被删、`plugins/files` 保留。

备选：在 `build-profile.json5.hbs` 里手写 6 个模块。拒绝原因：与 vendoring 表重复，
已有测试范式就是遍历表。

### D3 文件对话框线程模型：专用工作线程 + `futures::executor::block_on`

`protocol.rs` 的分发改写为互斥三组：

```text
#[cfg(target_env = "ohos")]                      → std::thread::spawn + futures::executor::block_on
#[cfg(all(not(ohos), feature = "tokio_runtime"))] → 现有 tokio::spawn
#[cfg(all(not(ohos), not(feature = "tokio_runtime")))] → 现有同步调用
```

OHOS 线程执行 `file_dialog.get_file_event_async().await`，然后调用
`respond_to_file_dialog`。`wry::RequestAsyncResponder` 在 OHOS 上 `Send`，请求体与
响应器整体 move 进线程；主线程不等待。`tokio_runtime` feature 在 OHOS 上可能被默认
启用，但该分支完全绕过 tokio。实现首步先写一个最小 `std::thread::spawn` +
`block_on` 的编译验证，确认响应器可 move（若不可 `Send`，改为在线程内取结果的
callback 方案并回写 design）。

`respond_to_file_dialog` 构造 `SerializedFormObject` 时，OHOS 使用“逐项容错”辅助
`fn append_ohos_file_entries(...)`：`metadata` / `modified` 失败时 `tracing::warn!` 并跳过
该文件，已成功项按选择顺序插入（`position_of_entry + inserted`）。非 OHOS 保留现有
`?` 行为与插入位置语义，避免改变桌面端结果。

备选：复用 `tokio::task::spawn_blocking`。拒绝原因：OHOS 无 runtime，`tokio::spawn`
已知 panic。

### D4 文件对话框选项校验在 Dioxus 侧先做

`file_dialog::FileDialogOptions::validate` 在调用桥前执行，规则与消息按顺序：

| # | 条件 | 错误消息 |
|---|---|---|
| V1 | `parent_window_id < 0` | `parent_window_id must not be negative` |
| V2 | `OpenFolder && allow_many` | `open-folder dialogs do not support allow_many` |
| V3 | `SaveFile && allow_many` | `save-file dialogs do not support allow_many` |
| V4 | `suggested_name.is_some() && type != SaveFile` | `suggested_name requires a save-file dialog` |
| V5 | `suggested_name` 为空白 | `suggested_name must not be empty` |
| V6 | filter `pattern` 为空白 | `file dialog filter pattern must not be empty` |
| V7 | pattern 含 `|`、`,` 或空白 | `file dialog filter pattern must not contain '|', ',' or whitespace` |
| V8 | filter `name` 为 `Some` 且空白 | `file dialog filter name must not be empty` |
| V9 | `default_location` 为 `Some` 且空白 | `default_location must not be empty` |

V2/V3 是插件没有的约束（插件只校验 parent/type/suggested/pattern），用于满足 roadmap
SC1 的“folder 与 allow_many 互斥”。`allow_many` 与 `OpenMixed` 允许。

公共类型与到 ArkTS 选项的映射：

```rust
pub enum FileDialogType { OpenFile, SaveFile, OpenFolder, OpenMixed }
pub struct FileDialogFilter { pub name: Option<String>, pub pattern: String }
pub struct FileDialogOptions {
    pub dialog_type: FileDialogType,
    pub allow_many: bool,
    pub suggested_name: Option<String>,
    pub default_location: Option<String>,
    pub filters: Vec<FileDialogFilter>,
    pub parent_window_id: i32,
}
pub struct FileDialogSelection { pub files: Vec<String>, pub filter_index: i32 }
pub fn accept_to_filters(accept: Option<&str>) -> Vec<FileDialogFilter>;
pub fn file_uri_to_path(uri: &str) -> Result<PathBuf, String>;
#[cfg(target_env = "ohos")]
pub async fn show(options: FileDialogOptions) -> anyhow::Result<FileDialogSelection>;
```

- `dialog_type` → ArkTS `type` 字符串 `open-file` / `save-file` / `open-folder` /
  `open-mixed`；
- `allow_many` → `allow_many`；`suggested_name` → `suggested_name`；
  `default_location` → `default_location`；
- `filters` → `Vec<String>`，每项 `name|pattern`，`name=None` 时仅 `pattern`；
- `parent_window_id` 只参与 V1 校验，OHOS 无父窗口概念，不传给 ArkTS；
- 响应 `files: Vec<String>`（file URI）与 `filter_index: i32` 原样映射为
  `FileDialogSelection`。

### D5 HTML accept 映射保持现有扩展名表

`accept_to_filters` 与 rfd 分支共用 `file_upload::Filters`（改为 `pub(crate)`）：

- `s.trim()` 后以 `.` 开头且长度 > 1 → 该后缀；
- `audio/*` → `mp3,wav,ogg`；`video/*` → `mp4,webm`；
- `image/*` → `png,jpg,jpeg,gif,webp`；
- 其他（MIME、空串）→ 无扩展名。

按出现顺序去重；结果非空时返回单个
`FileDialogFilter { name: Some("Files"), pattern: exts.join(";") }`，否则空 vec。
固定 name 为 `Files`，避免 accept 文本包含 `|`/`,` 时破坏 ArkTS 的
`name|suffix1,suffix2` 语法（ArkTS 会把 name 中的 `|` 替换为空格，pattern 直接拼接）。

### D6 URI → 路径算法

`file_uri_to_path` 的输入、处理与输出：

1. 去掉第一个 `?` / `#` 及其后内容；
2. 必须以 `file://` 开头，否则 `Err("not a file URI: <uri>")`；
3. 取 `file://` 后文本 `rest`：
   - `rest` 以 `/` 开头 → 路径为 `rest`（对应 `file:///abs/path`）；
   - 否则按第一个 `/` 切出 `authority` 与 `tail`：
     - `authority == "docs"` 且 `tail` 非空 → 路径为 `"/" + tail`；
     - `authority == "docs"` 且 `tail` 为空 → `Err("file URI has an empty path")`；
     - `authority == "media"` → `Err("unsupported file URI authority 'media'")`；
     - 其他 authority → `Err("unsupported file URI authority '<authority>'")`；
     - 没有 `/` → `Err("file URI has an empty path")`；
4. 以 `percent_decode_str(...).decode_utf8()` 解码；失败 → `Err("file URI path is not valid UTF-8")`；
5. 含 NUL → `Err("file URI path contains NUL")`。

`file_upload.rs` 的 OHOS 多选结果用 `filter_map(file_uri_to_path)`，每个失败项
`tracing::warn!` 后跳过，避免一个坏 URI 清空整个表单。

### D7 剪贴板与权限降级

公共纯函数：

```rust
pub fn validate_rgba(rgba: &[u8], width: u32, height: u32) -> Result<(), String>;
pub(crate) fn read_error_degrades(message: &str) -> bool;
```

`validate_rgba` 复刻插件规则：`width == 0 || height == 0` 或
`rgba.len() != width*height*4`（含乘法溢出）→ `Err`；合法 → `Ok`。

`read_error_degrades` 将消息转小写，命中任一即视为读权限缺失：

- 子串 `read_pasteboard`；
- 子串 `authorization`；
- 子串 `permission denied`；
- 独立数字 token `201`：按非数字字符切分后存在恰好为 `"201"` 的一段（因此 `4201`
  不命中）。

来源：`plugin-clipboard` 的 `AuthorizationRequired` Display 含
`check READ_PASTEBOARD and the signing profile ACL`
（`mime.rs:32-35`），`read_native` 的 Native 错误含
`native clipboard read failed: {error}; check READ_PASTEBOARD and signing profile ACL`
（`lib.rs:499-504`）。写错误（非法 RGBA、空二进制、API 不足）不降级。

OHOS API：

```rust
pub async fn read_text() -> anyhow::Result<Option<String>>;
pub async fn write_text(text: impl Into<String>) -> anyhow::Result<()>;
pub async fn read_html() -> anyhow::Result<Option<String>>;
pub async fn write_html(html: impl Into<String>) -> anyhow::Result<()>;
pub async fn read_image_png() -> anyhow::Result<Option<Vec<u8>>>;
pub async fn write_image_png(png: &[u8]) -> anyhow::Result<()>;
pub async fn write_image_rgba(rgba: &[u8], width: u32, height: u32) -> anyhow::Result<()>;
pub async fn clear() -> anyhow::Result<()>;
```

`read_text` 用 `ClipboardClient::read_text`（`text/plain`）；`read_html` 用
`read_mime(vec!["text/html"], false)` 后 `String::from_utf8`；
`read_image_png` 用 `read_content().png`；写用 `write_text` / `write_html` /
`write_encoded_image` / `write_image`；`clear` 用 `clear`。读操作返回
`Err(e)` 且 `read_error_degrades(&e.to_string())` 时返回 `Ok(None)` 并
`tracing::warn!`。

### D8 OHOS 配置与 module.json5 单一渲染

新增 `OhosConfig`（`manifest.rs`）：

```toml
[ohos]
permissions = ["ohos.permission.READ_PASTEBOARD"]   # 额外系统权限
url_schemes = ["dioxusrunner"]                      # 额外深链 scheme
```

`DioxusConfig.ohos: OhosConfig`，`#[serde(default)]`，加入 `Default`。

新模块 `packages/cli/src/build/ohos_manifest.rs`（`mod ohos_manifest;`）：

```rust
pub(crate) fn ohos_request_permissions(config: &DioxusConfig) -> anyhow::Result<Vec<String>>;
pub(crate) fn ohos_url_schemes(config: &DioxusConfig) -> anyhow::Result<Vec<String>>;
```

权限算法：结果以 `ohos.permission.INTERNET` 开头；遍历
`config.ohos.permissions`，`trim()` 后按精确值去重追加。每个名字必须是
`ohos.permission.` 前缀 + 非空 + 仅 ASCII 大写字母/数字/`_`，否则构建失败，消息含
`invalid OHOS permission name '<name>'`。`ohos.permission.CAMERA`、
`ohos.permission.READ_PASTEBOARD` 等为合法正例。

scheme 算法：依次遍历 `config.deep_links.schemes` 与 `config.ohos.url_schemes`，
`trim()`；按小写比较去重（保留首次出现的拼写）；每个值必须首字符 ASCII 字母、其余为
ASCII 字母/数字/`+`/`-`/`.`，否则构建失败，消息含
`invalid OHOS URL scheme '<scheme>'`。`myapp`、`com.example.my-app`、`my+app` 等为
合法正例。

`build_ohos_app_dir` 的 `OhosHandlebarsObjects` 增加
`request_permissions: Vec<String>`、`url_schemes: Vec<String>`，渲染前调用上述两个
函数。`module.json5.hbs`：

- `skills` 的 home 项后追加，逐个 scheme 输出
  `{"entities":["entity.system.browsable"],"actions":["ohos.want.action.viewData"],"uris":[{"scheme":"<s>"}]}`；
- `requestPermissions` 用循环输出 `{ "name": "<p>" }`，逗号由
  `{{#unless @last}}` 控制。

插件 HAR 不写权限的约束由 CLI 测试扫描
`<DIOXUS_OHOS_ABILITY_SRC>/<relative>/src/main/module.json5` 保证，扫描对象是
`OHOS_ABILITY_PACKAGES` 中 `plugins/` 下的 11 个插件 HAR（排除 `native_ability`，
其窗口权限不受约束）；环境变量缺失时该测试打印说明并返回（环境相关守卫，不算失败）。

备选：把 `READ_PASTEBOARD` 硬编码进模板。拒绝原因：会让所有应用申请不必要的敏感权限，
且违反 roadmap SC2“按配置开关写入”。

### D9 自启与权限语义直接沿用插件

- `autostart::is_enabled()`：插件在 `sdk_api_version() < 21` 时返回 `Ok(false)`
  （`plugin-autostart/src/lib.rs:156-160`），无需 Dioxus 侧再判断。
- `autostart::enable()` / `disable()`：打开系统“应用启动管理”设置页，返回系统确认；
  不承诺程序化开关。
- `permission::request_permissions(Vec<String>)`：先 `validate_permissions`
  （非空且无空白项），再 `PermissionRequest::from(...)` 调 `request_permission`；
  插件保证返回顺序与请求一致、数量一致（`plugin-permission/src/lib.rs:136-150`）。
  返回 `Vec<PermissionResult { permission, code }>`。

`deep_link::initial_uri()` / `latest_uri()` 直接映射 `DeepLinkClient`，空字符串由插件
归一化为 `None`（`plugin-deep-link/src/lib.rs` 的 `normalize_uri`）。

### D10 共享 app 句柄

`launch_ohos.rs` 增加：

```rust
#[cfg(target_env = "ohos")]
static OHOS_APP: std::sync::OnceLock<OpenHarmonyApp> = std::sync::OnceLock::new();

#[cfg(target_env = "ohos")]
pub(crate) fn ohos_app() -> Option<&'static OpenHarmonyApp>;
```

`setup_ohos_runtime` 在取得 `ohos_app` 后 `let _ = OHOS_APP.set(ohos_app.clone());`，
并追加六个插件的幂等注册块（`registered_plugin` + `register_plugin`，错误
`tracing::error!`），顺序为 Files、Clipboard、Url、DeepLink、Autostart、Permission，
放在 notification 注册之后、`notification::init` 之前。各 `imp` 用
`crate::launch::ohos_app().ok_or_else(|| anyhow!("OHOS ability runtime is not initialized"))`
获取句柄，插件错误用 `.map_err(|e| anyhow!(e.to_string()))` 转 `anyhow`。

备选：每个模块各自 `OnceLock` + `init(app)`。拒绝原因：六份样板；共享句柄在
`setup_ohos_runtime` 内一次设置，测试/调用统一报“未初始化”。

### D11 文件粒度

| 文件 | 变更 | 预估 |
|---|---|---|
| `packages/desktop/src/file_dialog.rs` | 新增：类型、校验、accept、URI 转换、OHOS show | ~330 行 |
| `packages/desktop/src/clipboard.rs` | 新增：RGBA 校验、降级判定、OHOS 客户端 | ~230 行 |
| `packages/desktop/src/url.rs` | 新增：URL/路径校验、OHOS imp | ~130 行 |
| `packages/desktop/src/autostart.rs` | 新增：OHOS imp | ~90 行 |
| `packages/desktop/src/deep_link.rs` | 新增：OHOS imp | ~80 行 |
| `packages/desktop/src/permission.rs` | 新增：结果类型、校验、OHOS imp | ~110 行 |
| `packages/desktop/src/file_upload.rs` | cfg 重组 + OHOS async | +120 行 |
| `packages/desktop/src/protocol.rs` | 线程分发 + 容错插入 | +60 行 |
| `packages/desktop/src/launch_ohos.rs` | app 静态 + 六插件注册 | +90 行 |
| `packages/cli/src/build/ohos_manifest.rs` | 新增：权限/scheme 解析与校验 + 测试 | ~200 行 |
| `packages/cli/src/build/request.rs` | 表项 + 字段 + 测试扩展 | +100 行 |
| `packages/cli/src/config/manifest.rs` / `dioxus_config.rs` | `OhosConfig` | ~30 行 |
| `packages/cli/assets/ohos/gen/entry/src/main/module.json5.hbs` | 权限/skills 循环 | +20 行 |
| `packages/cli/assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs` | import/工厂 | +14 行 |
| runner `src/tests/{mod,files,clipboard,system}.rs` | 8 条用例（4 auto/side-effect + 4 manual） | ~300 行 |
| runner `src/views/{mod,manual}.rs`、`Dioxus.toml` | 手动面板 + 配置 | ~160 行 |

`request.rs` 已有 4341 行，属既有超限债务；本 phase 不重构它，只加表项与调用，
新增逻辑放入 `ohos_manifest.rs`，避免继续膨胀。

## Risks and Trade-offs

- [非 2in1 / 低 API 设备不支持目录选择] → 插件返回平台错误；runner 手动用例标 T1，
  失败时记录设备与 API 版本，不把自动用例判 Fail。
- [`READ_PASTEBOARD` 未授予或签名 ACL 不含该权限] → `read_*` 降级 `Ok(None)`；runner
  `clipboard.write_read_text` 在写成功而读为空时返回 Skip 并写明原因；手动跨应用粘贴
  标注需要该权限。
- [`file://docs/` 选区授权只覆盖 URI，`std::fs::metadata` 可能失败] → OHOS 逐项容错，
  失败项剔除并 warn；若真机所有项都失败，把结论记入 concerns，后续以“复制到应用缓存”
  另行设计（p4 不做）。
- [六个插件同时影响 module.json5 / bridgePlugins] → 单一模板渲染 + 权限去重 + 工厂仅
  出现在 `LazyPlugin` 一次；CLI 测试扫描 `plugins/` 下 11 个 HAR 不含
  `requestPermissions`。
- [工作线程持有 `RequestAsyncResponder` 导致未响应] → 实现首步先验证响应器在 OHOS 上
  可 move 进线程；线程内无条件调用 `respond_to_file_dialog`（失败仅日志），响应器只
  move 一次；不 join 主线程。
- [六个新 crate 增大 HAP/依赖面] → p8 度量；本 phase 只增加 OHOS target 依赖，host
  构建不受影响。
- [修复 `respond_to_file_dialog` 时误改非 OHOS 行为] → 容错逻辑只用
  `#[cfg(target_env = "ohos")]` 分支；非 OHOS 保留 `?` 与插入位置。
- [新增 `Dioxus.toml` 改变 runner 构建行为] → 只写 `[ohos]` 段，其余沿用默认；构建
  后核对 bundle id 与既有签名目录一致。

## Migration Plan

1. 先落 CLI 三注册面与配置/模板（生成工程可编译），再落 desktop 模块，最后 runner。
2. 配置为纯增量：旧项目无 `[ohos]` 时权限只有 INTERNET，行为与 p3 相同。
3. 若生成工程已被手工改过 `module.json5`，重新 `dx build` 会覆盖；把自定义权限迁移到
   `[ohos] permissions`（文档写入 proposal 的 Impact 与 manual 备注）。
4. 回滚：撤销 `lib.rs` 模块声明、Cargo target 依赖、`OHOS_ABILITY_PACKAGES` 六项与
   模板工厂；生成工程重新构建即回到 p3 形态。

## Open Questions

无。以下行为已由插件源码固定，不再追问：
`folder` 仅部分设备可用（插件运行时决定）；`enable/disable` 只打开设置页；
权限返回顺序与请求一致。

## Test Design

### 测试策略

- 单元测试：每个新模块内 `#[cfg(test)] mod tests`；纯校验/映射/URI 转换全部在宿主机可跑。
- 模板测试：`packages/cli/src/build/{request,ohos_manifest}.rs` 的 `#[cfg(test)]`，
  使用 `include_str!` 读取 hbs、`handlebars` 渲染、`serde_json::from_str` 校验 JSON。
- 集成/设备：`example-ohos-runner` 的 auto/side-effect 用例走真实 bridge；Manual 用例
  只做 `Skip` + `manual_reason`，步骤归档到 workspace 根的 `notes/manual-tests-ohos.md`。
- 期望值来源：插件源码（`DIOXUS_OHOS_ABILITY_SRC`）与现有 dioxus 代码；无外部权威源的
  UI 行为用 manual oracle（人工观察项）。

### Runner 用例清单（8 条）

| 用例 id | 类型 | 覆盖 |
|---|---|---|
| `files.options_validation` | auto | 文件对话非法选项在设备上返回错误且不打开选择器 |
| `url.open_url_validation` | auto | 非法 URL 在设备上返回错误且不拉起外部应用 |
| `deep_link.initial_none` | auto | 普通启动 `initial_uri()==Ok(None)` |
| `clipboard.write_read_text` | side-effect | 文本/HTML/PNG 写入后读回，clear 后为空 |
| `files.dialog_manual` | manual | 打开/多选/目录/保存/非阻塞 UI 观察 |
| `clipboard.cross_app_paste` | manual | 与另一应用双向复制粘贴 |
| `deep_link.launch_manual` | manual | 外部拉起后 initial/latest URI |
| `system.autostart_permission_manual` | manual | 定位目录、自启设置页、权限对话框 |

### Spec → Test 映射

| Spec Scenario | Test Function | Type | 期望值（来源） |
|---|---|---|---|
| file-dialog R1 打开单个文件 | runner `files.dialog_manual` | manual | `files.len() == 1`，页面显示所选文件 URI（SC5 manual） |
| file-dialog R1 打开多个文件 | runner `files.dialog_manual` | manual | 选择 N 个文件后 `files.len() == N`（SC5 manual） |
| file-dialog R1 选择目录 | runner `files.dialog_manual` | manual | 返回目录 URI，`file_uri_to_path` 得到存在的目录（SC5 manual） |
| file-dialog R1 保存文件 | runner `files.dialog_manual` | manual | 返回 URI 以 suggested_name 结尾（SC5 manual） |
| file-dialog R1 非 OHOS 行为不变 | `host_build_keeps_existing_file_dialog_implementations` | compile-check | host/Android/iOS `cargo check` 通过，desktop 仍走 rfd 分支（`file_upload.rs:86-145`） |
| file-dialog R2 目录与多选互斥 | `folder_with_allow_many_is_rejected` | unit | `OpenFolder + allow_many=true` → `Err` 含 `open-folder dialogs do not support allow_many`（D4 V2） |
| file-dialog R2 保存与多选互斥 | `save_with_allow_many_is_rejected` | unit | `SaveFile + allow_many=true` → `Err` 含 `save-file dialogs do not support allow_many`（D4 V3） |
| file-dialog R2 空过滤器模式被拒绝 | `empty_filter_pattern_is_rejected` | unit | pattern `""` 与 `"   "` → `Err` 含 `filter pattern must not be empty`（D4 V6） |
| file-dialog R2 空白建议文件名被拒绝 | `blank_suggested_name_is_rejected` | unit | `SaveFile + suggested_name="  "` → `Err` 含 `suggested_name must not be empty`（D4 V5） |
| file-dialog R2 过滤器模式含分隔符被拒绝 | `filter_pattern_with_separators_is_rejected` | unit | pattern `a|b`、`a,b`、`a b` → `Err` 含 `must not contain`（D4 V7） |
| file-dialog R2 空白过滤器名被拒绝 | `blank_filter_name_is_rejected` | unit | `name=Some(" ")` → `Err` 含 `filter name must not be empty`（D4 V8） |
| file-dialog R2 空白默认位置被拒绝 | `blank_default_location_is_rejected` | unit | `default_location=Some(" ")` → `Err` 含 `default_location must not be empty`（D4 V9） |
| file-dialog R2 打开对话框不接受建议文件名 | `suggested_name_outside_save_is_rejected` | unit | `OpenFile + suggested_name="a.txt"` → `Err` 含 `suggested_name requires a save-file dialog`（D4 V4） |
| file-dialog R2 负父窗口被拒绝 | `negative_parent_window_is_rejected` | unit | `parent_window_id=-1` → `Err`；`0` → `Ok`（D4 V1；插件 `validate` 同规则） |
| file-dialog R2 合法保存选项通过 | `valid_save_options_pass_validation` | unit | `SaveFile + suggested_name="report.txt" + filter{txt}` → `Ok(())`（D4） |
| file-dialog R2 非法选项在设备上被拒绝 | runner `files.options_validation` | auto | 通过运行时 API 传入 `OpenFolder + allow_many` 与空 pattern，均返回错误且无系统对话框（SC5 auto） |
| file-dialog R3 docs URI 转换 | `docs_file_uri_converts_to_decoded_path` | unit | `file://docs/storage/Users/currentUser/Documents/My%20File.txt` → `/storage/Users/currentUser/Documents/My File.txt`（D6） |
| file-dialog R3 媒体 URI 与非文件 URI 被剔除 | `media_and_non_file_uris_are_dropped` | unit | `file://media/Photo/1.jpg` 与 `http://e/x` → `Err`；`file://docs/a.txt` → `/a.txt` 保留（D6） |
| file-dialog R3 空 URI 被剔除 | `empty_file_uri_is_dropped` | unit | `""` → `Err("not a file URI: ")`；与有效项混合时只保留有效项（D6） |
| file-dialog R4 accept 映射为后缀过滤器 | `accept_maps_to_suffix_filter` | unit | `.png,image/*` → `name=Some("Files"), pattern="png;jpg;jpeg;gif;webp"`；`.txt,text/plain` → `"txt"`（D5） |
| file-dialog R4 无后缀 accept 不产生过滤器 | `mime_only_accept_yields_no_filter` | unit | `image/png,text/plain`、`None`、`""` → `vec![]`（D5） |
| file-dialog R5 等待期间 UI 可响应 | runner `files.dialog_manual` | manual | 选择器打开时点击应用其他按钮仍有响应（SC5 manual） |
| clipboard R1 文本写后读回 | runner `clipboard.write_read_text` | side-effect | 写 `dioxus-p4-text` 后 `read_text()==Some("dioxus-p4-text")`（插件 `write_text/read_text`） |
| clipboard R2 HTML 写后读回 | runner `clipboard.write_read_text` | side-effect | 写 `<b>dioxus</b>` 后 `read_html()==Some("<b>dioxus</b>")`（`read_mime(["text/html"])`） |
| clipboard R3 PNG 写后读回 | runner `clipboard.write_read_text` | side-effect | 写 1×1 RGBA `[255,0,0,255]` 后 `read_image_png()` 非空且以 `89 50 4E 47` 开头（`write_image` PNG 编码） |
| clipboard R4 清空移除内容 | runner `clipboard.write_read_text` | side-effect | `clear()` 后 `read_text()==Ok(None)`（插件 `clear`） |
| clipboard R5 读权限缺失降级为空 | `read_permission_error_degrades_to_none` | unit | 含 `READ_PASTEBOARD` / `AuthorizationRequired` / `Permission denied` / 独立 token `201` 的消息 → `true`；`API 18`、`1..512`、`4201` 消息 → `false`（D7） |
| clipboard R6 跨应用粘贴 | runner `clipboard.cross_app_paste` | manual | 另一应用复制后本应用读回；本应用写入后另一应用粘贴得到同值（SC6 manual） |
| clipboard R7 非法 RGBA 长度报错 | `invalid_rgba_dimensions_are_rejected` | unit | `(0,0,[])`、`(2,2,[0;15])` → `Err`；`(2,2,[0;16])` → `Ok`（插件 `lib.rs:318-330`） |
| system R1 合法绝对 URL | `absolute_urls_pass_validation` | unit | `https://example.com`、`mailto:a@b`、`myapp://open/path`、`http+unix://x` → `Ok`（插件 `validate_url`） |
| system R1 缺少 scheme | `url_without_scheme_is_rejected` | unit | `""`、`example.com`、`https:` → `Err`（`plugin-url/src/lib.rs:106-115`） |
| system R1 含空白 | `url_with_whitespace_is_rejected` | unit | `https://exa mple.com`、` https://x` → `Err`（同上） |
| system R1 非法 URL 在设备上被拒绝 | runner `url.open_url_validation` | auto | 传入 `example.com` 与 `https://exa mple.com`，均返回错误且未拉起外部应用（SC5 auto） |
| system R2 空 reveal 路径 | `empty_reveal_path_is_rejected` | unit | `""`、`"   "` → `Err`；`/storage/Users/currentUser/Documents` → `Ok`（插件 `validate_path`） |
| system R2 绝对路径打开文件管理器 | runner `system.autostart_permission_manual` | manual | 系统文件管理器打开目标目录（插件 ArkTS `reveal-in-dir`） |
| system R3 普通启动无 URI | runner `deep_link.initial_none` | auto | `initial_uri()==Ok(None)`（插件 `normalize_uri` 过滤空串） |
| system R3 深链启动设置初始 URI | runner `deep_link.launch_manual` | manual | 外部拉起 `dioxusrunner://demo` 后 `initial_uri()==Some("dioxusrunner://demo")` |
| system R3 onNewWant 更新最新 URI | runner `deep_link.launch_manual` | manual | 第二次 want 后 `latest_uri()` 变为新值，`initial_uri()` 保持首值（插件 `get_initial_uri/get_latest_uri` 文档） |
| system R4 API 21 以下自启为 false | source review: `plugin-autostart/src/lib.rs:156-160` | source-oracle | `sdk_api_version()<21` 时 `is_enabled()` 直接返回 `Ok(false)` |
| system R4 API 21+ 查询与设置页 | runner `system.autostart_permission_manual` | manual | `enable()`/`disable()` 打开“应用启动管理”，`is_enabled()` 反映系统开关（插件文档） |
| system R5 空权限列表被拒绝 | `permission_request_rejects_empty_list` | unit | `&[]` 与 `[" "]` → `Err`；`["ohos.permission.CAMERA"]` → `Ok`（`plugin-permission/src/lib.rs:90-100`） |
| system R5 结果与请求顺序一致 | source review: `plugin-permission/src/lib.rs:136-150` | source-oracle | 请求 `[CAMERA, MICROPHONE]` 返回同序两项、`codes.len()==2` |
| system R5 系统权限对话框 | runner `system.autostart_permission_manual` | manual | 弹出系统权限对话框并列出所请求权限（SC6 manual） |
| bootstrap R1 vendoring 与 import | `every_vendored_package_is_imported_by_the_entry_ability` | unit | 12 个包各自出现 `from '<package>'`（扩展 `request.rs` 现有断言） |
| bootstrap R1 清理过期包 | `prune_drops_stale_vendor_packages_only` | unit | `plugins/files-old` 被删；`plugins/files/oh_modules` 保留；`native_ability` 保留（`prune_ohos_vendor`） |
| bootstrap R1 包名/模块名唯一 | `ohos_ability_package_names_are_unique` | unit | 12 个 package 与 12 个 module 的 HashSet 长度均等于数组长度 |
| bootstrap R2 每个工厂恰好一次 | `every_bridge_factory_is_registered` | unit | 12 个工厂字符串在模板中 `matches(...).count()==1`（含 `new NotificationPlugin(`） |
| bootstrap R3 每个 crate 是 OHOS 依赖 | `every_bridge_crate_is_a_desktop_ohos_dependency` | unit | `[target.'cfg(target_env = "ohos")'.dependencies]` 段含 6 个 crate 名与 `futures = { workspace = true }`（`desktop/Cargo.toml`） |
| bootstrap R4 默认只声明 INTERNET 一次 | `module_json_requests_internet_once_by_default` | unit | 默认配置渲染结果中 `"ohos.permission.INTERNET"` 出现 1 次；`serde_json` 可解析（D8） |
| bootstrap R4 合法权限名语法 | `valid_ohos_permission_names_pass` | unit | `CAMERA`、`MICROPHONE`、`GET_FILE_ICON`、`READ_PASTEBOARD` 均 `Ok` 并写入渲染结果（D8） |
| bootstrap R4 额外权限去重 | `ohos_permissions_are_deduplicated` | unit | 默认 + `[READ_PASTEBOARD, INTERNET, READ_PASTEBOARD]` → `["ohos.permission.INTERNET","ohos.permission.READ_PASTEBOARD"]` |
| bootstrap R4 非法权限名构建失败 | `invalid_ohos_permission_name_fails` | unit | `camera`、`ohos.permission.`、`ohos.permission.read_pasteboard`、`ohos.permission.BAD-NAME` → `Err` 含 `invalid OHOS permission name`（D8） |
| bootstrap R5 配置的 scheme 写入 skills | `module_json_declares_configured_url_schemes` | unit | 渲染含 `"scheme": "myapp"` 与 `"ohos.want.action.viewData"`（D8） |
| bootstrap R5 合法 scheme 语法 | `valid_ohos_url_schemes_pass` | unit | `a`、`app1`、`com.example.my-app`、`my+app` 均 `Ok` 并写入 skills（D8） |
| bootstrap R5 scheme 合并去重 | `ohos_url_schemes_are_deduplicated` | unit | `[deep_links] schemes=["myapp","other"]` + `[ohos] url_schemes=["myapp"]` → `["myapp","other"]`（D8） |
| bootstrap R5 非法 scheme 构建失败 | `invalid_ohos_url_scheme_fails` | unit | `""`、`1app`、`-app`、`com.example app`、`app:` → `Err` 含 `invalid OHOS URL scheme`（D8） |
| bootstrap R6 插件 HAR 不声明权限 | `vendored_plugins_do_not_declare_request_permissions` | unit | `plugins/` 下 11 个 vendored `module.json5` 均不含 `requestPermissions`；排除 `native_ability`（环境缺失时打印并返回） |

### 测试基础设施

- Fixtures：无 mock 客户端；纯函数直接构造输入。模板测试用
  `serde_json::json!` + `handlebars::Handlebars::render_template`。
- Shared：runner 复用 `harness::timeout::with_timeout`、`TestOutcome`、
  `harness::{Category, TestCase}`；`tests/mod.rs::all()` 登记新用例。
- 外部依赖：新增 `futures = { workspace = true }`（仅 desktop OHOS）；已有
  `percent-encoding`、`handlebars`、`serde_json`、`futures-timer`。
- 设备脚本：沿用 `scripts/ohos-autotest.ps1`；报告 schema 不变。

## Task Signals

tags: [async, ohos]
routed_skills: [rust-async, rust-ohos]
