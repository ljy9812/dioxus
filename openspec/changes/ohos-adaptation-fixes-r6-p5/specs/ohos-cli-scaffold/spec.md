# Spec Delta — ohos-cli-scaffold

## MODIFIED Requirements

### Requirement: 脚手架外部依赖版本锁定
OHOS scaffold 写入的 `openharmony-ability`/`openharmony-ability-derive` 依赖 SHALL 包含 `rev` 键（值为 `OHOS_ABILITY_REV` 常量，与 `deps-tauri3` 固定 pin 对应）或 path（sibling 源码/`--dioxus-path` 模式）；已存在的旧 `rev`、`branch`、`tag`、冲突的 `path`/`git` 源键 MUST 被更新/移除，非源键（`features`、`default-features`、`package`、`optional`）SHALL 保留。`napi-ohos`、`napi-derive-ohos`、`napi-build-ohos` 版本 SHALL 被覆盖为精确版本约束 `=1.2.0`（对应 `Cargo.lock` 的 `napi-ohos 1.2.0`），不得使用宽泛的 `"1.2"` 或残留旧值；`log` 依赖 SHALL 仅在缺失时插入（不覆盖用户版本）。仅当未找到 sibling `dioxus` 源码树时使用 git 依赖。

#### Scenario: git 依赖包含 rev 且 napi 精确锁定
- **WHEN** 在没有 sibling ability 源码的项目上执行 OHOS scaffold
- **THEN** `Cargo.toml` OHOS 依赖中 `openharmony-ability` 与 `openharmony-ability-derive` 的 inline table 含 `rev = "<OHOS_ABILITY_REV>"`，`napi-ohos`/`napi-derive-ohos`/`napi-build-ohos` 值为 `=1.2.0`

#### Scenario: 路径依赖模式不受影响
- **WHEN** 以 `--dioxus-path` 指向含 sibling ability crate 的源码树执行 scaffold
- **THEN** ability 依赖使用 path，`OHOS_ABILITY_REV` 不写入

#### Scenario: 过时依赖被更新且非源键保留
- **WHEN** 已有 `Cargo.toml` 含 `napi-ohos = "1.1"`、`openharmony-ability` 旧 `rev`/`branch` 以及 `features = ["x"]`，并含 `log = "0.4.99"`
- **THEN** `napi-ohos` 被改为 `=1.2.0`；ability 依赖更新为当前 `rev` 且移除 `branch`/冲突 `path`、保留 `features`；`log` 保持 `"0.4.99"`

#### Scenario: git 与 path 源键互斥切换
- **WHEN** 依赖由 git 模式切换为 path 模式或反向切换
- **THEN** 目标源键（`path` 或 `git`+`rev`）被设置，冲突源键（`git`/`rev`/`branch`/`tag`/`version` 或 `path`）被移除，其它键保留

## ADDED Requirements

### Requirement: OHOS 依赖版本常量一致性测试
`ohos_scaffold` 测试 SHALL 校验 `OHOS_NAPI_VERSION` 去掉前缀 `=` 后与工作区 `Cargo.lock` 中 `napi-ohos`、`napi-derive-ohos`、`napi-build-ohos` 的版本一致，并校验 `OHOS_ABILITY_REV` 为 8 位十六进制短 git rev。

#### Scenario: 常量与 Cargo.lock 一致
- **WHEN** 运行 `ohos_scaffold` 单元测试
- **THEN** `OHOS_NAPI_VERSION` 与 `Cargo.lock` 中三个 napi 包版本一致；`OHOS_ABILITY_REV` 长度为 8 且全为十六进制字符
