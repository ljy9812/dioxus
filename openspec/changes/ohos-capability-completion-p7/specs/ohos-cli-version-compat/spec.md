# ohos-cli-version-compat Specification

## Purpose

定义 `dx` CLI 与工作区 `dioxus` 库版本的兼容判定与告警行为，使上游 v0.7.11 仓库中
workspace 0.7.10 / CLI 0.7.11 的组合不再误报，同时保留对真正不兼容组合的非静默告警。

## ADDED Requirements

### Requirement: dx / dioxus 版本兼容判定

`dx` SHALL 将某个工作区 `dioxus` 版本判定为与当前 `dx` 兼容，当且仅当：二者 major 相同、
minor 相同、`dioxus` 版本不大于（不新于）`dx` 版本、且 prerelease 元数据完全一致。工作区
存在多个 `dioxus` 版本时 SHALL 要求每个版本均兼容；工作区没有任何 `dioxus` 版本时 SHALL
视为兼容而不告警。任一 `dioxus` 版本不兼容时 SHALL 输出包含 dx 版本与全部 dioxus 版本的
错误日志（不得静默或降级为仅 trace），兼容时 SHALL NOT 输出该不兼容错误。

#### Scenario: dx patch 高于 dioxus 时兼容
- **WHEN** `dx` 版本为 `0.7.11`，工作区 `dioxus` 版本为 `0.7.10`（均为正式版）
- **THEN** 判定为兼容，不输出 `dx and dioxus versions are incompatible` 错误

#### Scenario: 相同版本兼容
- **WHEN** `dx` 与 `dioxus` 均为 `0.7.11`
- **THEN** 判定为兼容，不输出不兼容错误

#### Scenario: dioxus 新于 dx 时不兼容且告警
- **WHEN** `dx` 为 `0.7.11`，`dioxus` 为 `0.7.12`
- **THEN** 判定为不兼容，输出错误日志并列出 `dx version: 0.7.11` 与 dioxus 版本列表

#### Scenario: major 或 minor 不同不兼容
- **WHEN** `dx` 为 `0.7.11`，`dioxus` 为 `0.6.99` 或 `0.8.0`
- **THEN** 判定为不兼容并输出错误日志

#### Scenario: prerelease 不一致不兼容
- **WHEN** `dx` 为 `0.7.11`（无 prerelease），`dioxus` 为 `0.7.11-beta.1`；或二者 prerelease 字符串不同（如 `beta.1` 与 `beta.2`）
- **THEN** 判定为不兼容并输出错误日志

#### Scenario: 多版本工作区任一不兼容即告警
- **WHEN** 工作区 `dioxus` 版本集合为 `[0.7.10, 0.7.12]` 且 `dx` 为 `0.7.11`
- **THEN** 判定为不兼容，错误日志列出全部 dioxus 版本

#### Scenario: 空 dioxus 版本列表兼容
- **WHEN** 工作区不包含任何 `dioxus` 包（版本列表为空）
- **THEN** 判定为兼容，不输出不兼容错误

### Requirement: 版本策略取舍文档化

项目 SHALL 保持上游 v0.7.11 的版本号现状（workspace `dioxus` 0.7.10、`dioxus-cli` 0.7.11），
SHALL NOT 为消除告警而强行对齐版本号；兼容规则、0.7.10/0.7.11 组合被接受的依据以及
“不兼容必须告警、不可静默”的策略 SHALL 记录在 `notes/dioxus-ohos-implementation.md`。

#### Scenario: 版本策略书面记录
- **WHEN** 检查 `notes/dioxus-ohos-implementation.md`
- **THEN** 文档包含版本兼容策略小节，说明 0.7.10/0.7.11 组合兼容、同 major.minor 且 dioxus ≤ dx 与 prerelease 一致的规则，以及保持上游版本号不变的取舍
