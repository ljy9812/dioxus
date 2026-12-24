# Spec Delta: ohos-asset-resolution

## ADDED Requirements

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
