# ohos-runtime-handles Specification

## Purpose
Define refreshable process-global runtime handles for OpenHarmony Ability sessions so repeated initialization never silently keeps stale bridge clients, and define deterministic menu write ordering and window targeting.

## Requirements

### Requirement: 进程级运行时会话句柄可刷新
OHOS 运行时保存的 Ability 会话对象（`OHOS_APP`、asset ResourceManager provider、notification client、menubar client、trayicon statusbar client、wry sync app）SHALL 在每次初始化时以本次会话对象覆盖旧值；后续能力读取 MUST 返回最新会话对象。剪贴板等按调用解析句柄的模块 MUST 继续读取最新 Ability。

#### Scenario: 重复 setup 刷新 Ability 句柄
- **WHEN** 进程内第二次运行运行时 setup，传入新的 Ability 会话对象
- **THEN** 后续读取 `OHOS_APP`、插件客户端、资源 provider 与 wry sync app 均返回新对象；旧句柄不再被返回

#### Scenario: 初始化失败不保留半初始化句柄
- **WHEN** notification、menubar 或 trayicon 初始化中创建客户端、订阅、注册 sender 或启动转发线程失败
- **THEN** 对应能力读取返回未初始化错误（notification 精确为 `"the OHOS notification bridge is not initialized"`，trayicon 为 `TrayError::BridgeUnavailable`，menubar 为 `MenuError::BridgeUnavailable`），且 trayicon 托盘项为空、不暴露旧客户端

### Requirement: 菜单默认初始化与用户设置无时序竞争
OHOS 菜单默认自动初始化与用户调用 `set_menubar` SHALL 串行写入并保证：无论调度顺序如何，用户显式设置的菜单 MUST 最终生效；默认初始化 MUST NOT 在用户设置之后覆盖它；菜单快照 MUST 只反映成功写入的菜单。

#### Scenario: 用户设置在默认写入之后到达
- **WHEN** 默认菜单写入正在进行，用户随后调用 `set_menubar`
- **THEN** 用户写入覆盖默认菜单，最终快照为用户菜单

#### Scenario: 默认写入晚于用户设置执行
- **WHEN** 默认菜单初始化已调度但尚未写入，用户先完成 `set_menubar`
- **THEN** 默认初始化跳过写入，快照保持用户菜单

#### Scenario: 用户写入失败不回写默认菜单
- **WHEN** 用户 `set_menubar` 返回插件错误
- **THEN** 不触发默认菜单补写，错误返回调用方，快照不更新为失败内容

### Requirement: Autotest 菜单操作使用实际窗口键
OHOS autotest 的 `simulate_menu_click` 与 `query_menu_items` SHALL 使用运行时从实际窗口 id 解析并记录的菜单窗口键，不得硬编码 `"main"`；未记录窗口键时 MUST 返回精确错误 `"menu window is not initialized"`。

#### Scenario: 主窗口键从实际窗口解析
- **WHEN** 主窗口初始化菜单后调用 `simulate_menu_click(item_id)` 与 `query_menu_items()`
- **THEN** 注入事件的 `window_id` 与查询的快照键等于已记录的主窗口键（窗口 id 0 时为 `"main"`，正 id 时为十进制字符串）

#### Scenario: 窗口未就绪返回错误
- **WHEN** 尚无已记录菜单窗口键时调用 autotest 菜单操作
- **THEN** 返回精确错误 `"menu window is not initialized"`，不发送任何事件

### Requirement: 菜单事件转发器可随重建刷新
OHOS 菜单事件转发线程 SHALL 绑定到当前初始化会话；重新初始化 MUST 安装新的 sender 与事件循环 proxy 并令旧转发线程退出或失效，不得因旧 sender 已存在而跳过注册。

#### Scenario: 重新初始化菜单客户端
- **WHEN** 运行时在已有菜单客户端时再次调用 `menubar::init`
- **THEN** 新菜单客户端与事件 sender 生效，旧转发线程不再向旧 proxy 投递事件
