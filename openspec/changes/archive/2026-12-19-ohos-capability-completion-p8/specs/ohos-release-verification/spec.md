# ohos-release-verification Specification

## Purpose

定义 release HAP 安装与 T0 冒烟、首帧标记、体积/启动对比、可选性能基线与 Release
核心功能手工清单归档。

## ADDED Requirements

### Requirement: Release HAP 安装与 T0 冒烟

runner SHALL 在 ability 启动记录 boot 时刻并在首次组件渲染输出非测试日志
`first frame <n>ms`。仓库 SHALL 提供 `scripts/ohos/release-smoke.ps1`，以 release 模式
（不启用 autotest）构建或读取 HAP，先运行钩子产物扫描，再经 hdc 安装/启动，断言进程
存活、hilog 无崩溃字符串、含首帧日志且无测试摘要，写出 summary/hilog。脚本 SHALL 在
任一断言失败时 exit 1 且不写 `ok=true`；签名材料仅本地只读复用。

#### Scenario: release-smoke 流程与首帧标记
- **WHEN** 运行 `first_frame_message` 测试或 `release-smoke.ps1`
- **THEN** `first_frame_message(0)="first frame 0ms"`、`first_frame_message(123)="first frame 123ms"`；成功冒烟 summary `ok=true`、`firstFrameMs` 为匹配整数、`hookScanOk=true`、日志无测试摘要

#### Scenario: 冒烟失败语义不伪造 PASS
- **WHEN** release 冒烟缺少 `first frame`、出现崩溃字符串或钩子扫描失败
- **THEN** 脚本 exit 1，summary `ok=false` 并记录原因，不产生通过标志

### Requirement: 体积/启动对比与性能基线

`../notes/release-ohos.md` SHALL 记录 debug/release 体积与首帧启动对比及可复现方法。
仓库 SHALL 提供可选非门控 `scripts/ohos/perf-baseline.ps1`，从 hilog/report/自检日志
提取首帧、IPC 往返与资产批量指标，缺失输入记录 `skipped` 且 exit 0，不设阈值。

#### Scenario: 体积启动对比与性能基线方法
- **WHEN** 检查 notes 或运行 `perf-baseline.ps1` 处理合成输入
- **THEN** notes 含 debug/release HAP/cdylib 与首帧对比及三指标方法；合成 `first frame 321ms`→321、`core.eval_roundtrip` `duration_ms=12`→12、`single` ms=45→45；缺失输入输出 `skipped` 且 exit 0

### Requirement: Release 核心功能手工清单归档

`../notes/manual-tests-ohos.md` SHALL 新增 `## 十、Release（发布构建核心功能）`，
含 7 个 T0 行（启动、渲染、输入、文件、剪贴板、菜单、托盘）并说明 release 无 runner
autotest 钩子；SHALL 重排统计/执行记录章节、更新章节列表与统计，并追加 p8 执行记录。

#### Scenario: 手工 Release 章节与统计更新
- **WHEN** 检查 `../notes/manual-tests-ohos.md`
- **THEN** 存在“十、Release”章节与 7 个 T0 ID；章节顺序为 Toolchain→Release→统计→执行记录；§1.4 含 Release；统计 Release 7/0、总计 25/18/43；§1.2 说明 release 无 runner autotest 钩子

#### Scenario: 执行记录归档
- **WHEN** 检查执行记录章节
- **THEN** 追加 p8/Release 行含日期、设备、release 构建与 7 行执行结果；未执行前如实标记待执行，不伪造通过
