# ohos-webview-capabilities Specification

## Purpose
在 OpenHarmony 设备上验证 WebView 的 cookie、PDF 导出、devtools 与 print 能力，并把验证
方式与结果归档：cookie 与 PDF 走 runner SideEffect 用例，devtools 与 print 走 manual，
release 构建保持禁用 devtools。

## Requirements

### Requirement: PDF 导出验证

runner SHALL 提供 `webview.pdf_export`（SideEffect）用例：调用 OHOS `create_pdf` 将当前页面
导出到报告目录并在回调成功后校验文件非空且以 `%PDF-` 开头；页面未加载导致失败时 SHALL
重试，最终失败或超时 SHALL 判为 `Fail`。

#### Scenario: PDF 导出有效文件
- **WHEN** 页面加载完成后调用 `create_pdf` 导出 `webview-export.pdf` 到报告目录
- **THEN** 回调返回 true，文件存在、大小大于 0 且前 5 字节为 `%PDF-`，用例返回 `Pass`

#### Scenario: 页面未加载 PDF 拒绝
- **WHEN** `create_pdf` 因页面未完全加载返回错误或回调返回 false
- **THEN** 用例按短延迟重试；超时内仍未成功则返回 `Fail` 并记录最后错误

### Requirement: Devtools 开关验证

OHOS debug（或启用 devtools feature）构建 SHALL 可通过手动面板打开/关闭 devtools 并读取
打开状态用于人工验证；release 构建 SHALL 不包含 WebView devtools 开启能力。OHOS wry 将
`open_devtools`/`close_devtools` 映射为 ArkWeb `setWebDebuggingAccess(true/false)`（远程调试），
不提供设备端独立 devtools UI 窗口；该平台差异与完整 CDP 不属于本 change 验证范围，验证结果
按平台差异豁免记录，不得伪造可视 UI 为 PASS。

#### Scenario: debug devtools 开关 manual
- **WHEN** 在 debug 构建设备面板点击打开/关闭 devtools 并查看状态
- **THEN** 打开后 `is_devtools_open()` 为 true，关闭后为 false；若平台只支持远程调试而无设备端
  devtools UI，则归档行记录状态变化与平台差异豁免；结果记录到 `webview.devtools_manual` 对应归档行

#### Scenario: release 禁 devtools
- **WHEN** 检查 release 构建代码路径
- **THEN** WebView devtools 相关能力受 `cfg(any(debug_assertions, feature = "devtools"))` 约束，默认 release 不开放 devtools UI

### Requirement: Print 验证

runner SHALL 提供 `webview.print_pdf_manual`（Manual）用例，在设备上触发系统打印并确认
打印对话框/输出，同时结合 `webview.pdf_export` 产物进行打开验证（可真机查看器目视或程序化
打开并校验内容，归档注明校验方式）。

#### Scenario: print 系统对话框 manual
- **WHEN** 在 HAP 声明 `ohos.permission.PRINT` 前提的设备手动面板点击 print，并拉取运行
  `webview.pdf_export` 生成的 PDF 打开查看
- **THEN** 系统打印对话框出现、PDF 可打开且内容正确；结果记录到归档行。若 runner HAP 受权限
  non-goal 约束未声明 `ohos.permission.PRINT` 导致平台日志 `printPdf: PRINT permission denied`
  且无对话框，则归档行 SHALL 记录 FAIL/权限豁免及 hilog 证据，不得伪造 PASS

### Requirement: 设备验证结果归档

devtools、cookie、print、PDF 的逐项验证方式与设备结果 SHALL 归档到
`notes/manual-tests-ohos.md` 的“Window / Input”章节及 P6 执行记录；每行备注 SHALL 含
`[YYYY-MM-DD <设备序列号> PASS/FAIL]` 或显式 `未验证/豁免` 标记与原因，未验证项不得声明 PASS；
print/devtools 的平台权限或平台差异豁免 SHALL 附可复核日志/布局产物。runner 报告保持既有
NDJSON/JSON/hilog 三通道 schema 不变。

#### Scenario: 设备验证结果入档
- **WHEN** 完成 P6 设备 runner 执行与 manual 验证
- **THEN** `notes/manual-tests-ohos.md` 的统计表含对应归档行且执行记录追加 P6 行（日期、total/passed/failed/skipped 与异常说明），runner 报告三通道格式与既有 schema 一致

### Requirement: Cookie 读写与 delete_cookie 显式错误
runner SHALL 提供 `webview.cookie_roundtrip`（SideEffect）用例：向带 Domain 的 cookie 写入值并通过 `cookies_for_url` 轮询读回，不依赖网络请求；失败、超时或缺失 SHALL 判为 `Fail`。OHOS 上 `delete_cookie` SHALL 返回明确的 `OpenHarmonyWebviewError` 且不作为设备验证项。

#### Scenario: Domain cookie 读回
- **WHEN** 构造 name 为 `runner_cookie`、value 为 `runner-value`、domain 为 `runner.invalid`、path 为 `/` 的 cookie 并写入，随后轮询 `cookies_for_url("https://runner.invalid/")`
- **THEN** 在超时内读回的 cookie 列表包含该 name/value，用例返回 `Pass`

#### Scenario: cookie 失败判 Fail
- **WHEN** `set_cookie` 返回错误或轮询超时仍未读回目标 cookie
- **THEN** 用例返回带原因的 `Fail`

#### Scenario: delete_cookie OHOS 明确错误
- **WHEN** 阅读 OHOS WebView cookie 能力文档或设计说明
- **THEN** 明确指出 OHOS `delete_cookie` 返回 `OpenHarmonyWebviewError`（不清理任何 cookie）、不纳入设备自动验证
