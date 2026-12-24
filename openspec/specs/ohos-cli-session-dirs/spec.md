# ohos-cli-session-dirs Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r5-p1. Update Purpose after archive.

## Requirements

### Requirement: OHOS 目录常量与回落分离
`dioxus-cli-config` SHALL 暴露 `OHOS_SESSION_CACHE_DIR`（`/data/local/tmp/dx/`）、`OHOS_SESSION_CACHE_FALLBACK_DIR`（`/data/storage/el2/base/files/dx/session/`）、`OHOS_ASSET_OVERRIDE_DIR`（`/data/storage/el2/base/files/dx/`）及对应 env 名常量。设备侧 session cache 解析 MUST 按 env 覆盖 → 默认可写探针 → 回落目录顺序；回落目录 MUST NOT 复用 `OHOS_ASSET_OVERRIDE_DIR`。

#### Scenario: 目录常量与回落目标
- **WHEN** 查询上述常量，或在无 env 覆盖且默认临时目录不可写时解析 OHOS session cache 目录
- **THEN** 常量值分别为 `/data/local/tmp/dx/`、`/data/storage/el2/base/files/dx/session/`、`/data/storage/el2/base/files/dx/`；解析结果为 `/data/storage/el2/base/files/dx/session/` 且不等于 `OHOS_ASSET_OVERRIDE_DIR`

#### Scenario: 探针可写命中临时目录
- **WHEN** 无 env 覆盖且默认临时目录探针返回可写
- **THEN** 设备侧解析结果为 `/data/local/tmp/dx/`

### Requirement: 环境变量语义与写入方
`DIOXUS_OHOS_SESSION_CACHE_DIR` SHALL 作为外部 runtime override：trim 后非空生效，空白等价未设置；设备侧解析与宿主侧规划均以它优先，CLI MUST NOT 将其注入 `.env`。`DIOXUS_OHOS_ASSET_OVERRIDE_DIR` SHALL 以非空 trim 值覆盖 asset override 目录，并由 CLI 在写 `.env` 时注入解析值。`SESSION_CACHE_DIR` MUST 仅在非 Android、非 OHOS 平台被读取。

#### Scenario: 会话目录优先级矩阵
- **WHEN** `session_cache_dir()` 在 Android、OHOS、桌面三种平台判定下解析，且 `DIOXUS_SESSION_CACHE_DIR` 已设置或未设置
- **THEN** Android 返回 Android 目录、OHOS 返回 OHOS 解析结果、桌面返回 `DIOXUS_SESSION_CACHE_DIR`（未设置返回 `None`）；OHOS/Android 结果不受 `DIOXUS_SESSION_CACHE_DIR` 影响

#### Scenario: 空白与显式覆盖
- **WHEN** env 值为 `"/tmp/custom"`、`"  /tmp/custom  "`、`"   "` 或未设置，分别解析 session cache、asset override、规划 session 目录与暂存目录
- **THEN** 非空 trim 值返回 trim 后路径；空白或未设置时 session cache 按探针/回落解析、asset override 返回 `OHOS_ASSET_OVERRIDE_DIR`、规划 session 目录返回 `OHOS_SESSION_CACHE_FALLBACK_DIR`、暂存目录返回 `OHOS_SESSION_CACHE_DIR`

### Requirement: 宿主侧路径规划不触碰宿主文件系统
宿主 CLI 规划设备路径的公开函数（`ohos_planned_session_cache_dir()`、`ohos_planned_env_dirs()`、`ohos_remote_staging_dir()` 及其纯解析函数）MUST 为纯计算：MUST NOT 探测、创建或删除任何宿主文件系统路径。非 OHOS 构建下调用 `ohos_session_cache_dir()` MUST 返回与 `ohos_planned_session_cache_dir()` 相同的规划值，MUST NOT 探测或创建宿主路径。

#### Scenario: 宿主规划返回设备路径
- **WHEN** 在宿主上调用 `ohos_planned_session_cache_dir()`、`ohos_planned_env_dirs()`、`ohos_remote_staging_dir()` 与 `ohos_session_cache_dir()`
- **THEN** 无 env 时分别返回 `/data/storage/el2/base/files/dx/session/`、`[/data/storage/el2/base/files/dx/session/, /data/local/tmp/dx/]`、`/data/local/tmp/dx/`、`/data/storage/el2/base/files/dx/session/`；`ohos_session_cache_dir()` 等于规划值且宿主上不创建任何目录或探针文件

#### Scenario: 宿主调用不探测宿主目录
- **WHEN** 在宿主上调用上述规划函数并检查调用前后宿主文件系统
- **THEN** 不创建 `/data/local/tmp/dx`、盘符根 `\data\local\tmp\dx` 或任何探针文件，也不删除既有文件

### Requirement: 宿主 `.env` 目标覆盖设备探针结果
无 `DIOXUS_OHOS_SESSION_CACHE_DIR` 时，`ohos_planned_env_dirs()` MUST 返回 `OHOS_SESSION_CACHE_FALLBACK_DIR` 与 `OHOS_SESSION_CACHE_DIR` 两个目录；设置非空覆盖时 MUST 仅返回覆盖目录。设备侧 `resolve_ohos_session_cache_dir` 在探针 true 与 false 两种结果下返回的目录 MUST 属于宿主规划目录集合，使设备读取 `session_cache_dir().join(".env")` 时命中宿主发送的 `.env`。

#### Scenario: 无覆盖覆盖两种探针结果
- **WHEN** 未设置 `DIOXUS_OHOS_SESSION_CACHE_DIR`，分别以探针恒 true 与恒 false 解析设备 session cache 目录并比较规划目录
- **THEN** 规划目录为 `[/data/storage/el2/base/files/dx/session/, /data/local/tmp/dx/]`；探针 true 的结果 `/data/local/tmp/dx/` 与探针 false 的结果 `/data/storage/el2/base/files/dx/session/` 均在该集合内

#### Scenario: 显式覆盖单目标
- **WHEN** 设置 `DIOXUS_OHOS_SESSION_CACHE_DIR=/tmp/custom`
- **THEN** `ohos_planned_env_dirs()` 返回单元素 `[/tmp/custom]`；设备侧以探针 true 或 false 解析均返回 `/tmp/custom`

### Requirement: `probe_writable_dir` 探针语义
`probe_writable_dir(dir)` SHALL 在 `dir` 可创建且唯一探针文件可写时返回 `true`；写入成功后探针文件删除失败 MUST NOT 改变结果（仍为 `true`）；`create_dir_all` 失败或写入失败 MUST 返回 `false`。探测前 MUST best-effort 清理 `dir` 中不属于当前进程的陈旧探针文件（文件名前缀 `.dioxus_write_probe_` 且内嵌 pid 非当前进程或不可解析），并保留无关文件与当前进程其它探针；探针文件名 MUST 对同进程并发调用唯一。

#### Scenario: 清理陈旧探针
- **WHEN** 目录中存在 `.dioxus_write_probe_999999_0`、`.dioxus_write_probe_garbage`、无关文件 `keep.txt`，并调用 `probe_writable_dir`
- **THEN** 返回 `true`；两个陈旧探针文件被删除；`keep.txt` 保留；目录中无当前 pid 的 `.dioxus_write_probe_` 残留

#### Scenario: 删除失败仍判定可写
- **WHEN** 探针文件写入成功但删除操作返回失败，或对可写临时目录正常探测
- **THEN** 前者返回 `true`；后者返回 `true` 且不留下探针文件

#### Scenario: 写入或创建失败判定不可写
- **WHEN** 探针写入失败，或 `dir` 指向不可创建目录的位置（如父路径是文件）
- **THEN** 返回 `false`；两次生成探针文件名不同且前缀后可解析为当前进程 pid

### Requirement: cli-config OHOS 环境变量文档与测试核实
`packages/cli-config` SHALL 在文档与测试中一致声明 OHOS 会话缓存目录语义：`DIOXUS_SESSION_CACHE_DIR` 在 Android/OHOS 被忽略，`DIOXUS_OHOS_SESSION_CACHE_DIR` 优先于默认回落，宿主侧路径规划不触碰宿主文件系统；核实不改变运行时行为。

#### Scenario: 文档与测试一致
- **WHEN** 检查 `packages/cli-config/src/lib.rs` 文档并运行 `cargo test -p dioxus-cli-config`
- **THEN** 文档包含 `DIOXUS_OHOS_SESSION_CACHE_DIR` 与 Android/OHOS 忽略 `DIOXUS_SESSION_CACHE_DIR` 的说明；`ohos_dirs_return_documented_constants`、`ut_resolve_ohos_session_cache_dir_*`、`ut_ohos_session_cache_dir_host_uses_planned_value`、`ohos_planned_helpers_do_not_touch_host_fs` 全部通过
