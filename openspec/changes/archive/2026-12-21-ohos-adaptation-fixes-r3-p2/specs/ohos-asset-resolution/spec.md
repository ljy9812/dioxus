# Spec Delta

## ADDED Requirements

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
