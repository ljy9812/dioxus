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
