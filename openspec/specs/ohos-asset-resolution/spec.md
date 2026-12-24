# ohos-asset-resolution Specification

## Purpose
Define how Dioxus resolves and reads native assets on OpenHarmony and host targets without requiring a tokio runtime, while isolating Linux desktop bundle discovery from OHOS and keeping the rawfile ResourceManager provider refreshable.

## Requirements

### Requirement: 资产读取不依赖 tokio runtime
`read_asset_bytes` 的原生路径 SHALL 不调用 `tokio::task::spawn_blocking` 或其他 tokio runtime API，MUST 能在只有普通 futures executor 或同步上下文的进程中完成读取并映射错误。

#### Scenario: 无 tokio runtime 读取现有资产
- **WHEN** 在未启动 tokio runtime 的 host 进程中用 `futures::executor::block_on` 读取一个存在的临时文件资产路径
- **THEN** 返回文件字节，不 panic

#### Scenario: 资产不存在返回 IO 错误
- **WHEN** 读取不存在的资产路径
- **THEN** 返回包含 `IoError(NotFound)` 的解析错误，不含 tokio JoinError 依赖

### Requirement: 资产根目录与路径解析无 panic
原生资产根目录与 URI 路径解析 SHALL 对缺失可执行文件父目录、无效 UTF-8 percent 解码与缺少前导斜杠的路径做安全处理并返回未找到或合理回退，不得使用 `unwrap`/`expect` 导致 panic。Linux 桌面 `lib/` 扫描 MUST 仅在非 OHOS 的 Linux 目标编译。

#### Scenario: 无效路径安全失败
- **WHEN** 资产路径的 percent 编码不是有效 UTF-8，或可执行文件无父目录
- **THEN** 解析返回未找到，不 panic

#### Scenario: OHOS 不编入 Linux 桌面扫描
- **WHEN** 以 OHOS 目标编译 asset-resolver
- **THEN** Linux 桌面 `lib/` 目录扫描代码不参与编译，OHOS 走 ResourceManager 或回退目录逻辑

### Requirement: ResourceManager Provider 可刷新
OHOS asset-resolver 的 ResourceManager provider SHALL 支持覆盖设置；`set_ohos_resource_manager_provider` 的后续调用 MUST 替换旧 provider；`read_rawfile` MUST 通过最新 provider 取 manager，同时在读取原生资源时保持串行化。

#### Scenario: 替换 provider 后使用新 provider
- **WHEN** 先设置返回 manager A 的 provider，再设置返回 manager B 的 provider 并读取 rawfile
- **THEN** 读取通过 manager B 完成，不再使用 manager A

#### Scenario: provider 缺失返回未找到
- **WHEN** 尚未设置 provider 或 provider 返回 `None`
- **THEN** rawfile 读取返回 `None`，不 panic

### Requirement: OHOS rawfile 存在性检查不读取文件内容

OHOS 资产路径解析的存在性检查 SHALL 基于 ResourceManager raw 目录元数据
（`raw_dir.files` 键查找）判断资产是否存在，MUST NOT 调用 `open_file64` 或读取文件内容；
实际读取路径 SHALL 保持完整读取；路径归一化与候选选择 SHALL 为可 host 测试的纯逻辑。

#### Scenario: 路径归一化

- **WHEN** 以 `/assets/img/logo.png`、`\assets\img\logo.png`、`/img/logo.png`、`img/logo.png` 调用归一化
- **THEN** 均得到 `img/logo.png`；以空白、`/`、`dir/` 或无效 percent 编码 `%FF` 调用得到 `None`

#### Scenario: rawfile 候选选择

- **WHEN** 以归一化路径和仅含 `assets/img.png`、仅含 `img.png`、或空集合的 raw 目录元数据选择候选
- **THEN** 依次得到 `Some("assets/img.png")`、`Some("img.png")`、`None`（顺序为 `img.png` 优先，其次 `assets/img.png`）

#### Scenario: 存在性检查不读取内容

- **WHEN** 检查 `resolve_native_asset_path` 的 OHOS 分支与 rawfile 存在性实现
- **THEN** 存在性路径仅调用目录元数据键查找（`raw_dir.files.contains_key`；debug 构建允许 `is_file()` 覆盖检查），不调用 `open_file64`/`file_size`/`read`

### Requirement: OHOS debug 资产覆盖读取失败记录告警并回落 rawfile
OHOS debug 构建的资产读取 SHALL 在覆盖目录存在可读覆盖文件时返回其字节；覆盖文件不存在时 MUST 静默回落 rawfile；覆盖路径存在但读取失败时 SHALL 记录含覆盖路径与错误信息的告警并回落 rawfile，不得 panic 或返回错误。告警通过可注入回调发出，使逻辑可在 host 测试。

#### Scenario: 覆盖文件可读返回字节
- **WHEN** 在临时覆盖目录写入归一化路径 `hello.txt` 内容 `b"hi"` 并调用 `read_ohos_debug_override(&root, "hello.txt", warn)`
- **THEN** 返回 `Some(b"hi")`，`warn` 未被调用

#### Scenario: 覆盖文件缺失静默回落
- **WHEN** 覆盖目录不存在 `hello.txt` 并调用 `read_ohos_debug_override(&root, "hello.txt", warn)`
- **THEN** 返回 `None`，`warn` 未被调用，OHOS 读取路径继续调用 `ohos_resource::read_rawfile(&normalized)`

#### Scenario: 覆盖读取失败告警并回落
- **WHEN** 在覆盖路径创建同名目录使 `std::fs::read` 失败并调用 `read_ohos_debug_override`
- **THEN** 返回 `None`，`warn` 恰好调用 1 次，消息含 `failed to read OHOS asset override`、覆盖路径与 `falling back to rawfile`

#### Scenario: OHOS 读取路径使用告警 helper
- **WHEN** 检查 `packages/asset-resolver/src/native.rs` 中 `to_ohos_load_asset` 源码
- **THEN** 调用 `read_ohos_debug_override` 并以 `tracing::warn!` 作为告警回调，失败后调用 `ohos_resource::read_rawfile`

### Requirement: RefreshableSlot 无测试专用方法且无 allow(dead_code)
`RefreshableSlot` SHALL 仅保留 `new`、`replace`、`with` 三个方法，MUST NOT 提供仅测试使用的 `clear` 或 `get_cloned`；`util` 模块 SHALL 仅在 `all(feature = "native", any(target_env = "ohos", test))` 下编译；asset-resolver 源码 MUST NOT 使用 `allow(dead_code)`，OHOS 专用 helper SHALL 以 `cfg(any(target_env = "ohos", test))` 门控（仅调试调用的 `read_ohos_debug_override` SHALL 以 `cfg(any(all(target_env = "ohos", debug_assertions), test))` 门控，避免 OHOS release 死代码）。

#### Scenario: slot 仅保留生产方法语义
- **WHEN** 新建 `RefreshableSlot`，依次 `replace(1)`、`replace(2)` 并通过 `with` 读取，再以非 Clone provider 验证第二次 `replace` 后 `with` 调用新 provider
- **THEN** `new` 后 `with` 返回 `None`，`replace(1)` 后为 `Some(1)`，`replace(2)` 后为 `Some(2)`，非 Clone provider 返回 `101`

#### Scenario: 模块按 cfg 门控且无 allow(dead_code)
- **WHEN** 检查 `packages/asset-resolver/src/{lib.rs,util.rs,native.rs}` 源码并执行 `cargo test -p dioxus-asset-resolver --features native` 与 `cargo check -p dioxus-asset-resolver --features native`
- **THEN** `lib.rs` 的 `mod util` 为 `#[cfg(all(feature = "native", any(target_env = "ohos", test)))]`，三文件均不含 `allow(dead_code)`，`normalize_ohos_asset_path` 与 `find_rawfile_candidate` 使用 `#[cfg(any(target_env = "ohos", test))]`，`read_ohos_debug_override` 使用 `#[cfg(any(all(target_env = "ohos", debug_assertions), test))]`，测试通过且无 dead_code 警告

#### Scenario: OHOS provider 刷新仍可用
- **WHEN** 以 OHOS 目标编译 `example-ohos-runner`（编译 `ohos_resource` 的 `PROVIDER.replace`/`with` 分支）并执行既有 provider 替换设备用例
- **THEN** OHOS target 编译成功，`set_ohos_resource_manager_provider` 替换语义保持不变；设备用例状态如实标注「待真机验证」

### Requirement: web 分支仅 wasm32 编译与 web.rs 无 panic
`packages/asset-resolver/src/lib.rs` 的 `mod web` 与 `read_asset_bytes` web 分支 SHALL 以
`all(feature = "web", target_arch = "wasm32")` 门控；OHOS/native 目标 MUST NOT 编译
`web::resolve_web_asset` 调用。`web.rs` 生产段 MUST NOT 使用 `unwrap()` 或 `unreachable!`。

#### Scenario: 源码守卫 wasm32 门控
- **WHEN** 检查 `asset-resolver/src/lib.rs` 生产段
- **THEN** `mod web` 与 `read_asset_bytes` web 分支 cfg 含 `target_arch = "wasm32"`；`asset_path` 的 cfg 含 `all(feature = "web", target_arch = "wasm32")`；`#[allow(unused)]` 注释说明无 feature 组合下参数未用

#### Scenario: 无 panic 调用
- **WHEN** 检查 `asset-resolver/src/web.rs` 生产段
- **THEN** 不含 `unwrap()` 与 `unreachable!`；`from_js_value` 对非 `js_sys::Error` 返回 `WebAssetResolveError`；`window()` 为 `None` 时返回错误

#### Scenario: 既有 native 读取回归
- **WHEN** 运行 `cargo test -p dioxus-asset-resolver --features native`
- **THEN** `ut_read_asset_bytes_reads_temp_file_without_tokio_runtime` 读取临时文件字节成功，`ut_read_asset_bytes_missing_returns_io_not_found` 返回 `NotFound`

### Requirement: OHOS rawfile MIME 扩展名表
`native.rs::get_mime_from_ext` SHALL 使用统一扩展名表，文本类保留 HEAD 的 charset（`js`/`mjs`→
`text/javascript; charset=utf-8`、`css`→`text/css; charset=utf-8`、`json`→`application/json;
charset=utf-8`、`svg`→`image/svg+xml; charset=utf-8`、`html`/`htm`→`text/html; charset=utf-8`），
保留 `bin`/`csv`/`ico`/`jsonld`/`rtf`/`mp4` 的 HEAD 值；未知 `Some(_)` 与 `None` SHALL 返回
`application/octet-stream`（移除 `text/html` 兜底）。

#### Scenario: 文本与既有类型保持
- **WHEN** 调用 `get_mime_from_ext` 传入 `js`、`mjs`、`css`、`json`、`svg`、`html`、`htm`、`bin`、`csv`、`ico`、`jsonld`、`rtf`、`mp4`
- **THEN** 分别返回 `text/javascript; charset=utf-8`、`text/javascript; charset=utf-8`、`text/css; charset=utf-8`、`application/json; charset=utf-8`、`image/svg+xml; charset=utf-8`、`text/html; charset=utf-8`、`text/html; charset=utf-8`、`application/octet-stream`、`text/csv`、`image/vnd.microsoft.icon`、`application/ld+json`、`application/rtf`、`video/mp4`

#### Scenario: 新增类型与未知兜底
- **WHEN** 调用 `get_mime_from_ext` 传入 `png`、`jpg`、`jpeg`、`gif`、`webp`、`bmp`、`avif`、`txt`、`xml`、`pdf`、`mp3`、`wav`、`webm`、`wasm`、`unknownext`、`None`
- **THEN** 分别返回 `image/png`、`image/jpeg`、`image/jpeg`、`image/gif`、`image/webp`、`image/bmp`、`image/avif`、`text/plain; charset=utf-8`、`application/xml`、`application/pdf`、`audio/mpeg`、`audio/wav`、`video/webm`、`application/wasm`、`application/octet-stream`、`application/octet-stream`

### Requirement: MIME 路径与扩展一致性
`native.rs::get_mime_from_path` 对带扩展名路径 SHALL 返回与 `get_mime_from_ext(Some(ext))` 相同
的值；无扩展名文件 SHALL 按 `infer::get_from_path` 内容嗅探，`Some(m)` 且 `m != "text/plain"` 返回
`m`，否则返回 `application/octet-stream`。

#### Scenario: 路径与扩展一致
- **WHEN** 在临时目录创建 `a.png`、`a.js`、`a.css`、`a.html`、`a.unknownext` 及无扩展名 `noext_png`（PNG 魔数）与 `noext_txt`（`b"hello"`），比较 `get_mime_from_path` 与 `get_mime_from_ext`
- **THEN** 有扩展名文件逐项相等；`noext_png` 返回 `image/png`；`noext_txt` 返回 `application/octet-stream`

### Requirement: debug 覆盖判定统一与文档
`read_ohos_debug_override` 与 `to_ohos_load_asset_exists` SHALL 统一以 `is_file()` 判定覆盖文件：
缺失静默回落、存在非文件记录含 `not a file` 告警并回落、可读返回字节、读取失败告警回落。
`asset_path` rawfile 不可表示路径（`CannotRepresentAsPath`）与 `get_asset_root` 返回值语义 SHALL 有
文档记录。

#### Scenario: 缺失静默回落
- **WHEN** 覆盖目录不存在目标文件调用 `read_ohos_debug_override`
- **THEN** 返回 `None` 且未调用 warn

#### Scenario: 目录路径告警回落
- **WHEN** 覆盖路径为同名目录调用 `read_ohos_debug_override`
- **THEN** 返回 `None`，warn 调用 1 次且消息含 `not a file`

#### Scenario: 可读返回字节
- **WHEN** 覆盖目录写入 `hello.txt` 内容 `b"hi"`
- **THEN** 返回 `Some(b"hi")`

#### Scenario: 文档与无 dead_code allow
- **WHEN** 检查 `asset-resolver/src/{lib.rs,web.rs,native.rs}` 生产段
- **THEN** 不含 `allow(dead_code)`；`lib.rs` 的 `asset_path` 文档含 `CannotRepresentAsPath`，`native.rs` 的 `get_asset_root` 文档含 `rawfile`
