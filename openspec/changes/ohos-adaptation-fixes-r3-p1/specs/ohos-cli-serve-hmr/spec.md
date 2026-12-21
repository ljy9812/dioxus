# Spec Delta

## ADDED Requirements

### Requirement: OHOS hot-patch 按架构门控与锚点能力一致
OHOS 目标的热补丁前置检查 SHALL 按构建 triple 的架构是否具备锚点指令能力进行判定：aarch64 与 x86_64 OHOS triple SHALL 通过，armv7 与 i686 OHOS triple SHALL 在启动 serve 或 `dx hotpatch` 的前置检查阶段被拒绝并给出包含 `Hot-patching`、triple 与 `aarch64` 的明确错误；bundle 级支持矩阵（所有格式均为支持）与既有 bundle 级校验 SHALL 保持兼容不变；禁用热补丁或非 OHOS 目标 SHALL 不受架构门控影响；补丁生成阶段对不支持的 OHOS 架构 SHALL 继续返回 `unsupported architecture for OHOS hot-patch anchor: <triple>` 而不 panic。

#### Scenario: aarch64 与 x86_64 OHOS 通过门控
- **WHEN** 对 `BundleFormat::Ohos` 与 `aarch64-unknown-linux-ohos` 或 `x86_64-unknown-linux-ohos` 启用热补丁执行 triple 门控，并查询锚点指令字节
- **THEN** 两者门控返回成功，triple 支持判定为 true，锚点字节分别为 `[0xC0, 0x03, 0x5F, 0xD6]` 与 `[0xC3]`

#### Scenario: armv7 与 i686 OHOS 被明确拒绝
- **WHEN** 对 `BundleFormat::Ohos` 与 `armv7-unknown-linux-ohos` 或 `i686-unknown-linux-ohos` 启用热补丁执行 triple 门控
- **THEN** 返回错误，错误消息包含 `Hot-patching`、对应 triple 与 `aarch64`；triple 支持判定为 false，锚点字节查询返回无值

#### Scenario: 禁用与非 OHOS 不受架构门控影响
- **WHEN** 对 Ohos armv7 以 `enabled=false` 执行门控、对非 OHOS 目标启用热补丁执行门控、或调用 bundle 级 `validate_hotpatch_support(Ohos, true)`
- **THEN** 均返回成功，bundle 级支持矩阵对所有格式仍为 true

#### Scenario: serve 与 hotpatch 入口使用 triple 校验
- **WHEN** 检查 serve 客户端/服务端初始化与 `dx hotpatch` 命令入口
- **THEN** 两处均调用 triple 版热补丁支持校验并传入当前 bundle 与 triple，而不是仅调用 bundle 级校验

### Requirement: 热重载资源处理失败不推送旧产物
热重载资产处理 SHALL 在源缺失或处理失败时记录日志并跳过该资产：不得调用 Android/OHOS 推送且不得将资源加入 bundled names 返回列表；处理成功时 SHALL 写出输出并按平台选择推送目标（Android 推送、OHOS 拷贝到设备临时目录、其它平台仅记入本地 bundled names）。

#### Scenario: 资源处理成功写出输出并返回 true
- **WHEN** 以存在的源文件内容 `abc` 调用热重载资源处理
- **THEN** 返回成功（true），输出文件存在且内容为 `abc`

#### Scenario: 资源源缺失返回 false 且无输出
- **WHEN** 源文件不存在时调用热重载资源处理
- **THEN** 返回失败（false）且输出文件不存在

#### Scenario: 失败资源被跳过不推送也不记入 bundled names
- **WHEN** 资源处理失败并进入推送目标决策
- **THEN** 对所有 bundle 格式决策均为跳过，循环中不调用推送函数且不加入返回列表

#### Scenario: 成功资源按平台选择推送目标
- **WHEN** 资源处理成功并进入推送目标决策
- **THEN** Android 选择 Android 推送、Ohos 选择 OHOS 推送、Web/Linux 等其它平台选择本地记录
