# ohos-ability-lifecycle-fixes Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r6-p3. Update Purpose after archive.

## Requirements

### Requirement: 生命周期插件派发错误可观测
`openharmony-ability/crates/ability/src/lifecycle.rs` 中全部 `dispatch_plugin_lifecycle` 调用 SHALL 在返回 `Err` 时记录 warn 日志（经统一 helper，包含调用点标识），MUST NOT 以 `let _ =` 丢弃。

#### Scenario: 无静默丢弃源断言
- **WHEN** 检查 `lifecycle.rs` 生产段源码
- **THEN** 不含 `let _ = dispatch_plugin_lifecycle`，且存在记录错误的 helper 调用

### Requirement: AvoidArea 锁毒化恢复
`lifecycle.rs` 中 AvoidArea 写锁（实际字段为 `avoid_area_change_app.inner`）SHALL 使用 poison 恢复（`unwrap_or_else(|p| { warn!(...); p.into_inner() })`），MUST NOT 使用 `inner.write().unwrap()`。

#### Scenario: AvoidArea 锁毒化恢复
- **WHEN** 检查 `lifecycle.rs` 生产段源码
- **THEN** 不含 `inner.write().unwrap()`，且含 `inner.write().unwrap_or_else` 与 `into_inner`（并记录 warn）

### Requirement: window_rect_change 解析错误可观测
`window_rect_change` 的 drawable 解析失败 SHALL 记录 warn；`windowId` 字段缺失/类型错误 SHALL 返回 NAPI 错误（`?` 传播）；`on_window_stage_destroy` 的 `Option<i64>` 缺失 SHALL 记录 warn 并回退 0。

#### Scenario: drawable 解析失败
- **WHEN** 检查 `lifecycle.rs` 的 `window_rect_change` 实现
- **THEN** drawable 解析失败路径含 `warn!`，`windowId` 使用 `?` 传播

### Requirement: on_new_want 字段缺失不 panic
`on_new_want` 的 `uri` 缺失 SHALL 回退空串并记录 warn（tao 不派发 `Event::NewWant`）；`continuationData`/`parameters`/`isContinuation` 解析失败 SHALL 记录 warn 并保留空默认。

#### Scenario: NewWant 字段缺失不 panic
- **WHEN** `on_new_want` 收到缺少 `uri` 的 want
- **THEN** 记录 warn、`uri` 为空串、不派发 `Event::NewWant`，不 panic

### Requirement: restored state 与 float_registered 错误可观测
`on_ability_create` 的 restored state 读取失败 SHALL 记录 warn 并回退空串；`float_registered` 参数缺失/类型错误 SHALL 记录 warn 并返回 false（不默认 0 注册）；`AbilityInitContext::from_object_with_resources` 的 `NativeResourceManager::from_napi_value` 失败 SHALL 记录 warn 并保持 `None` 受控降级。

#### Scenario: restored state 失败回退
- **WHEN** 检查 `lifecycle.rs` 的 `on_ability_create` 与 `float_registered` 实现
- **THEN** restored state 读取失败路径含 `warn!` 并回退空串；`float_registered` 失败路径含 `warn!` 且返回 false

#### Scenario: 资源管理器失败受控降级
- **WHEN** 检查 `app/mod.rs` 的 `AbilityInitContext::from_object_with_resources`
- **THEN** `from_napi_value` 失败路径含 `warn!`，`resource_manager` 保持 `None`

### Requirement: 冷启动 want 不重复派发 NewWant
`on_ability_create_with_want` SHALL 仅存储初始 want（`initial_want_uri`/参数/continuation），MUST NOT 派发 `Event::NewWant`；冷启动深链由 desktop 启动期 `take_pending_event()` 消费；运行期仅 `on_new_want` 产生 `Event::NewWant`。相关顺序 SHALL 在注释中说明。

#### Scenario: 冷启动只存不发
- **WHEN** 检查 `on_ability_create_with_want` 与 `on_ability_create` 实现
- **THEN** 前者不含 `Event::NewWant` 派发且调用 `store_initial_want_uri`；后者不清空初始 want

### Requirement: ArkTS 窗口关闭通知链路
`NativeWindowAbility.onWindowStageDestroy` SHALL 在非 destroying 状态先通知 `notifyWindowCloseRequested`，随后 `manager.removeWindow(windowId, stageMainWindow, stage)`；`WindowManager.clearWindowState` SHALL 仅对 `wid > 0 && hadKind` 发出 `emitWindowClosed(wid)`，并注释说明主窗（id 0）关闭由 Ability 生命周期 `onWindowStageDestroy` → Rust `WindowDestroy` 通知。

#### Scenario: 独立窗口关闭链路
- **WHEN** 独立 UIAbility 窗口被关闭
- **THEN** `removeWindow` → `clearWindowState`（wid > 0）→ `emitWindowClosed` → `WindowEventObserver.onClosed` → `onSubWindowClosed` → Rust `SubWindowClosed` → tao `handle_window_closed` 派发 `Destroyed`

#### Scenario: 主窗关闭不重复发子窗事件
- **WHEN** 主 Ability 窗口销毁
- **THEN** `clearWindowState(0)` 不发 `emitWindowClosed`，主窗关闭经 `NativeAbility.onWindowStageDestroy` → Rust `on_window_stage_destroy` → `WindowDestroy{0}`

### Requirement: WindowEventObserver 错误不吞
`WindowEventObserver.onClosed` SHALL 调用 `lifecycle.windowStageEventCallback.onSubWindowClosed(wid)` 并以 try/catch + `hilog.warn` 包裹；`detach()` 的监听移除失败 SHALL 记录 `hilog.warn`（不再空 catch）。

#### Scenario: Observer 空 catch 移除
- **WHEN** 检查 `WindowEventObserver.ets` 源码
- **THEN** `detach()` 不含空 `catch {}`，每处 catch 含 `hilog.warn`；`onClosed` 的 `onSubWindowClosed` 调用在 try/catch 内

### Requirement: AppControlPlugin 能力检查与错误
`AppControlPlugin.ets` 的 `hide-ability`/`show-ability` SHALL 同步检查 `typeof ctx.hideAbility`/`typeof ctx.startAbility`，缺失时 `throw new Error(...)`（不 ack(true) 伪造成功）；异步 promise 拒绝 SHALL `hilog.error` 记录；`terminate` 保留异步 `terminateSelf` 并在 catch 中 `hilog.error`；退出码作为 advisory 日志记录。

#### Scenario: hide-ability 能力检查
- **WHEN** 在无 `ctx.hideAbility` 的设备上调用 `hide-ability`
- **THEN** 同步抛出包含 `hideAbility` 的错误，Rust `call_sync` 得到 `Err`，tao 记录 error 并返回显式失败

### Requirement: WindowManager topmost 与 WindowPlugin destroy 文案
`WindowManager.setWindowTopmostForWindow` 在 API < 14 时 SHALL `throw new Error("setWindowTopmost requires API 14+ ...")`，异步失败 catch 记录后 rethrow。`WindowPlugin.ets` 对 `windowId === 0` 的 `destroy-window` 拒绝文案 SHALL 指向 app-control terminate；`set-draggable` 保持 API 20 抛错。

#### Scenario: topmost API 版本抛错
- **WHEN** 检查 `WindowManager.ets` 的 `setWindowTopmostForWindow`
- **THEN** API < 14 分支含 `throw new Error` 与 `API 14`，不含仅 `hilog.warn` 后 return

#### Scenario: WindowPlugin 主窗拒绝
- **WHEN** 检查 `WindowPlugin.ets` 的 `destroy-window` 分支
- **THEN** `windowId === 0` 仍抛出错误，文案含 `app-control terminate`

### Requirement: ResourcePlugin 通知结果检查
`ResourcePlugin.ets` 的 `onInstall` 中 `invokeNativeSync` 返回拒绝（`accepted === false` 或布尔 false）SHALL `throw new Error(...)`。

#### Scenario: 资源管理器通知被拒绝
- **WHEN** `invokeNativeSync(RESOURCE_MANAGER_READY_EVENT, ...)` 返回拒绝
- **THEN** `onInstall` 抛出包含 `Resource manager ready notification was rejected` 的错误

### Requirement: AutostartPlugin 显式原因错误
`AutostartPlugin.ets` 在非 PC/2in1 设备、API < 21 时 `enable`/`disable` SHALL `throw new Error(...)` 且错误消息包含原因（如 `PC/2in1`、`API 21`）；`queryAutostartStatus` 保持返回 false；Rust 侧错误消息 SHALL 保留该原因。

#### Scenario: Autostart 原因保留
- **WHEN** 在非 PC/2in1 设备上调用 `enable`
- **THEN** 抛出包含 `PC/2in1` 的错误，Rust 侧错误消息保留该原因

### Requirement: AccessibilityPlugin 取消失败保留 handler
`AccessibilityPlugin.ets` 的 `removeMotionHandler` SHALL 以 try/catch 包裹 `offAnimationReduceStateChange`，失败时记录错误并 rethrow 且 MUST NOT 置空 `motionHandler`；`removeScreenReaderHandler` 保持 try/catch；Rust `unsubscribe_with` 失败时 SHALL 恢复旧 slot 并有 UT。

#### Scenario: Accessibility 取消失败不丢 handler
- **WHEN** `removeMotionHandler` 的 `offAnimationReduceStateChange` 抛错
- **THEN** 记录错误并 rethrow，`motionHandler` 引用保留，后续可重试

#### Scenario: Rust 取消恢复旧 slot
- **WHEN** `unsubscribe_with` 的底层调用返回错误
- **THEN** 旧 handler slot 被恢复（UT 断言）

### Requirement: NotificationPlugin 授权复检
`NotificationPlugin.ets` 的 publish 在 `requestEnableNotification` 后 SHALL 复检 `await notificationManager.isNotificationEnabled()`，仍为 false 时 `throw new Error("Notification permission was not granted")`；查询失败 SHALL 抛出可读错误。

#### Scenario: Notification 授权复检
- **WHEN** `requestEnableNotification` 完成但 `isNotificationEnabled()` 仍为 false
- **THEN** publish 抛出 `Notification permission was not granted`，不继续发布

### Requirement: Notification 授权状态查询 bridge 方法
`NotificationPlugin.ets` SHALL 新增 action `is-enabled`：校验 `typeof notificationManager.isNotificationEnabled === "function"`（缺失抛可读错误），调用并返回 `NotificationEnabledResponse { enabled }`，会话失活抛错。`plugin-notification/src/lib.rs` SHALL 新增 `NotificationEnabledResponse { pub enabled: bool }`（类型名 `ohos.notification.EnabledResponse`）与 `NotificationClient::is_enabled(&self) -> Result<bool>`，错误经 `?` 透传。

#### Scenario: 授权状态查询契约
- **WHEN** 检查 `plugin-notification/src/lib.rs` 与 `NotificationPlugin.ets` 生产段及 `notification_contracts_are_named` UT
- **THEN** 含 `is-enabled` action、`is_enabled` 方法、`ohos.notification.EnabledResponse` 类型名断言与 `typeof ... === "function"` 检查，无 `catch {}` 吞错

### Requirement: Notification 授权请求 bridge 方法
`NotificationPlugin.ets` SHALL 新增 action `request-enable`：校验 `requestEnableNotification` 与 `isNotificationEnabled` 存在，`await notificationManager.requestEnableNotification(context.abilityContext)` 后复检 `isNotificationEnabled()` 并返回 `{ enabled }`，拒绝/失败直接抛出。`NotificationClient::request_enable(&self) -> Result<bool>` SHALL 调用该 action（`with_timeout_ms(120_000)`）并返回 `.enabled`；p4 在 `false` 时返回显式授权未授予错误，MUST NOT 自动订阅。

#### Scenario: request-enable 未授予返回 false
- **WHEN** `requestEnableNotification` 完成但复检 `isNotificationEnabled()` 为 false
- **THEN** ArkTS 返回 `{ enabled: false }`，Rust `request_enable()` 返回 `Ok(false)`，由 p4 映射为显式错误

#### Scenario: p3→p4 交接签名
- **WHEN** 检查 p3 交接说明与 tasks.md
- **THEN** 记录 `NotificationClient::{is_enabled, request_enable} -> Result<bool>` 签名与"p4 不得自动订阅/未授权显式错误"

### Requirement: Clipboard 与 MIME 读取错误可观测
`ClipboardPlugin.ets` 保持所有 action 显式 throw unsupported；`plugin-clipboard/mime.rs` 的 `read_entry` 表示读取失败 SHALL 记录 warn 并继续收集其它表示（不 panic）。

#### Scenario: 表示读取失败仍收集其它表示
- **WHEN** 一个表示的读取返回错误而其它表示成功
- **THEN** 返回成功表示集合且记录 warn

### Requirement: ArkTS 静态核对与 companion 同步清单
ArkTS 修改 SHALL 按 design.md D15 的静态核对方法验证（类型注解完整、无 `any`、错误路径显式、API 版本检查、try/catch 不吞错、LocalUnit 测试建议、静态检索脚本）；companion 仓同步文件清单 SHALL 与 design.md D15 一致。

#### Scenario: 静态检索检查
- **WHEN** 对 `native_ability/src/main/ets` 与 `plugins/**/src/main/ets` 执行静态检索
- **THEN** 目标文件不再包含 `WindowEventObserver.detach` 空 catch、`setWindowTopmostForWindow` 的 API<14 no-op、`AutostartPlugin` 的 `ack(false)`、旧主窗 destroy 文案、`requestEnableNotification` 后无 `isNotificationEnabled` 复检
