# proposal: ohos-adaptation-fixes-r3-p3

## Why

`D:\xuqiu\dioxus-ohos\review-report\ohos-adaptation-gap-audit-round3.md` 在 round1 修复后的代码上扫描 `deps-tauri3`（wry / tao / openharmony-ability），收敛出 §5.1 wry、§5.2 tao、§5.3 openharmony-ability 的 bug、功能未实现项、优化与卫生项，以及 §8 归属 p3 的无法判定项（仅核实记录）。这些缺陷导致 OHOS 上 WebView 创建属性被静默丢弃、HTTPS 拦截丢失请求体与长度头、scheme handler 注册/回滚不一致、tao 标题缓存未初始化且锁中毒可 panic、子窗口可见性失败不回滚、`WindowResize` 不派发、rwh_04/05 `unreachable!` 崩溃面、bridge runtime `expect` 崩溃面等，影响主仓 desktop/FFI 在真机上的正确性与稳定性。

本 phase 是 roadmap `ohos-adaptation-fixes-r3-master` 的 p3：仅修改 `deps-tauri3/**`（wry/tao/openharmony-ability），外加主仓 `patches/upstream/tao-wry-ability.md` 与 `patches/upstream/rwh-04-05.md` 的文档更新及 `notes/**` 记录；同步 companion 仓 `ljy9812/dioxus-ohos-deps`；不修改主仓 `packages/**` 与 `examples/**`。

## What Changes

- **wry**（§5.1 可判定项）：显式解构并消费 `WebViewAttributes`（`focused` 经创建后 `handle.focus()` 应用；无 `title` 字段；6 个不支持字段显式忽略并文档化）；`PlatformSpecificWebViewAttributes`/`WebViewBuilderExtOhos` 增加 `parent_handle: Option<u32>` 与 `dom_storage_access`/`underlay`/`native_keyboard`（`Option<bool>`）及对应 builder 方法；`WebviewNewWindowRequest` 增加可选几何字段并映射 `NewWindowFeatures`；拖拽 enter 路径恒为空且显式化；初始化脚本合并 helper；打印临时文件名唯一化；`close_devtools` 仅成功后清状态并支持排队；`set_cookie` URL 含去点 domain 与补全 path；cookie 读取含 HttpOnly；`dispose_child` 失败告警；响应头非 UTF-8 有损保留；HTTPS 拦截转发请求体并保留 `content-length`（丢弃 `transfer-encoding`）；JS 求值失败返回 JSON 错误对象；`BridgeExecutor::new/new_exclusive/shared -> Result` 并新增 `inert()`。
- **tao**（§5.2 可判定项）：首个 UIAbility 窗口应用 builder 几何/背景色并消费 `focused/focusable/visible/preferred_theme/window_icon`；标题缓存从 builder 初始化并容忍锁中毒；`set_cursor_grab`/`set_ignore_cursor_events`/`set_cursor_visible`/`set_content_protection` 客户端未就绪时排队降级；子窗口 `set_visible(false)` 失败回滚镜像位；`set_cursor_position` 明确 `NotSupported`；scancode 双向映射；`request_user_attention` 传递 `Informational`/`Critical`/`None`（"information"/"critical"/"cancel"）；rwh_04/05 编译期明确拒绝而非 `unreachable!`；`WindowResize` 按 `source`（`Window`/`Surface`）刷新缓存并去重派发 `Resized`；IME 删除/移动光标事件映射为合成按键、预览/选择仅日志；未知按键 Action 忽略；`EventLoop::new` 记录初始化错误不 panic；`run()` 去除 `Box::leak`；NewWant 解析失败不派发空 `Opened`；`Pause` 派发 `Suspended`；monitor 回退命名与缩放值清理。
- **openharmony-ability**（§5.3 可判定项）：scheme handler 重复注册覆盖旧回调、安装失败回滚；`clear_scheme_handlers` 结果上抛；`https_protocol_for_url` 正确处理 IPv6/用户信息/子域 localhost（大小写敏感）；响应头非 UTF-8 跳过并告警；HTTPS 拦截请求体契约扩展；js_proxy 安装失败回滚；create 失败回滚 https 拦截记录与回调选项；`set_web_debugging_access` 专用契约；cookie 读取 HttpOnly；窗口置顶 API 门控；`request_user_attention` 类型校验与取消语义（ArkTS 按窗口记录通知 id 并 `notificationManager.cancel`）；自启动 API 门控；剪贴板 HTML 读取与图片解码错误上报；accessibility 退订失败回滚；资源管理器锁中毒恢复；几何/布局回退可观测（`try_window_rect_for`/`try_content_rect_for`、`set_inner_rect_size` 保留 drawable 偏移）；软键盘失败记录错误；`Event::WindowResize` 增加 `source: ResizeSource`；ArkTS `notifyWindowRectLayout` 合成 rect 刷新。
- **记录与同步**：§8 归属 p3 的无法判定项在设计文档/notes 记录核实结论（不改代码）；`patches/upstream/rwh-04-05.md` 与 `tao-wry-ability.md` 更新；`notes/manual-tests-ohos.md` 新增第十八章（真机项标注「待真机验证」）；companion 仓同步与 commit 记录到 `notes/ohos-setup.md`。

## Capabilities

- `ohos-deps-webview`：wry OHOS 属性消费、JS 桥与 HTTPS 拦截、scheme/proxy 注册一致性。
- `ohos-deps-tao-windowing`：tao OHOS 窗口属性/状态、事件循环、输入映射与 monitor 回退。
- `ohos-deps-ability-plugins`：openharmony-ability 几何/布局/软键盘/窗口/自启动/剪贴板/无障碍/资源能力。
- `ohos-deps-sync-records`：§8 记录、pin 文档、手动测试记录与 companion 同步流程。

## Impact

- 仅影响 `deps-tauri3/{wry,tao,openharmony-ability}/**` 与主仓 `patches/upstream/{tao-wry-ability.md,rwh-04-05.md}`、`notes/**`；不修改主仓 `packages/**`、`examples/**`。
- 保持既有公开接口兼容：`tao::window::WindowBuilder::with_background_color` 签名与语义、wry `WebViewBuilderExtOhos` 既有方法、`ResourceExt::resource_manager()` 返回 `Option`、`tao::event_loop::EventLoop::new()` 返回 `EventLoop<()>`、`BridgeExecutor::new()` 可失败（`Result`，仅 crate 内部与 OHOS 模块使用）。
- 字段/签名扩展（已 grep 确认主仓无消费方，均为 deps-tauri3 内部契约演进）：`openharmony_ability::Event::WindowResize` 增加 `source: ResizeSource`；`ClipboardContent` 增加 `html: Option<String>`；`WindowClient::request_user_attention(window_id, kind: Option<&str>)` 增加 `kind` 参数；`WebviewHttpsInterceptRequest` 增加 `body: Option<Vec<u8>>`；`WebviewNewWindowRequest` 增加可选 `width/height/x/y: Option<f64>`（`callbacks.rs` 测试字面量同步更新）；新增 `WebviewDebuggingAccessRequest { id, enabled }`、`WindowUserAttentionRequest { window_id, kind: String }`、`WebviewBuilderExtOhos::with_parent_handle/with_dom_storage_access/with_underlay/with_native_keyboard`。
- 宿主可测部分通过 `cargo test -p <ability crate> --lib` 与 wry/tao 纯 helper（`ohos_pure.rs`）UT 验证；wry/tao OHOS 模块为设备目标专属，其验证依赖 OHOS-target check/clippy 与真机手动测试。
- 新增/变更契约字段需同步 `deps-tauri3` 内 `plugins/webview`、`plugins/window` 与 `native_ability` 的 ArkTS 源码（属 `deps-tauri3` 范围）；ArkTS 无编译门控，全部行为项列入 manual-tests 第十八章「待真机验证」。
