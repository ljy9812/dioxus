# ohos-input-verification Specification

## Purpose

对 OpenHarmony 输入链路完成复验分流：DOM 点击通过 `document::eval` 走真实事件入口自动
验证，外部文件拖入接线原生 overlay 并纳入手动验证，键盘/IME/软键盘与拖拽纳入手动归档；
不新增绕过真实入口的合成输入钩子。

## ADDED Requirements

### Requirement: DOM 点击往返

runner SHALL 提供 `eval.click_roundtrip`（Auto）用例：通过 `document::eval` 触发页面内
稳定点击目标的 DOM `click()`，验证点击事件经 Dioxus IPC 处理后页面状态文本发生变化；
该用例 SHALL 不依赖操作系统级合成输入。

#### Scenario: 点击目标往返
- **WHEN** 读取点击状态目标当前文本，执行 `document.getElementById('runner-click-target').click()`，并轮询状态变化
- **THEN** 在超时内 `#runner-click-state` 文本发生变化且用例返回 `Pass`

#### Scenario: 点击失败判 Fail
- **WHEN** 点击目标元素缺失、状态在超时内未变化或 eval 返回错误
- **THEN** 用例返回带原因说明的 `Fail`，不得返回 `Skip` 或 `Pass`

### Requirement: 外部文件拖入接线

OHOS 构建且未禁用文件拖放处理器时，dioxus SHALL 启用 wry 的 `with_drag_drop_overlay(true)` 并
保留 `drag_drop_handler`；禁用处理器时 SHALL 既不启用 overlay 也不注册处理器。非 OHOS
平台行为不变。

#### Scenario: OHOS 启用 drag-drop overlay
- **WHEN** 在 OHOS 上以默认配置（`disable_file_drop_handler = false`）创建 WebView
- **THEN** 调用 `with_drag_drop_overlay(true)` 并注册 `drag_drop_handler`

#### Scenario: 禁用 handler 不启用 overlay
- **WHEN** 在 OHOS 上以 `disable_file_drop_handler = true` 创建 WebView
- **THEN** 既未调用 `with_drag_drop_overlay(true)` 也未注册 `drag_drop_handler`

### Requirement: 输入复验分流结论

键盘、软键盘、中文 IME 与外部文件拖入 SHALL 以 Manual 用例归档验证；测试代码 SHALL NOT
新增模拟 OS 输入的测试钩子，未实现或设备不适用项 SHALL 记为 Skip/不支持，不得伪造 Pass。

#### Scenario: 键盘与 IME 手动验证
- **WHEN** 在设备手动面板输入文本、切换中文 IME 并完成组合/提交/退格/光标移动，以及软键盘与 ime 位置检查
- **THEN** 输入行为与观察结果记录到手动测试归档；runner 中 `input.ime_manual` 返回 manual Skip

#### Scenario: 外部文件拖入手动验证
- **WHEN** 在 desktop form（2in1/PC）设备上从外部应用将文件拖入 runner 窗口
- **THEN** 拖入事件/界面反馈观察结果记录到手动测试归档；设备形态不支持时如实记录豁免/不支持

#### Scenario: 不新增合成输入钩子
- **WHEN** 审查 OHOS 输入相关测试代码与 `window_ops`/runner 用例
- **THEN** 不存在 `simulate_*` 键盘/点击/拖拽注入函数；点击用例使用真实 DOM 事件入口，其余输入走 manual

### Requirement: 手动测试归档

`notes/manual-tests-ohos.md` SHALL 增加“Window / Input”章节，按 9 列模板记录窗口、多窗口、
输入、devtools、print/PDF 手动用例，并更新统计表与执行记录章节编号。

#### Scenario: 手动记录归档
- **WHEN** 检查 `notes/manual-tests-ohos.md`
- **THEN** 存在“七、Window / Input”章节，含 15 行 9 列用例（T0=6、T1=9），统计表新增 Window / Input 行且总计行数/级别与 Manual 用例 ID 一致，原统计/执行记录章节顺延为八/九
