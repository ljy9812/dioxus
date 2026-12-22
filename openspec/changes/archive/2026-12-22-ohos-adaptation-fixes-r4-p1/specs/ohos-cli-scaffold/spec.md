## ADDED Requirements

### Requirement: 脚手架 ability rev 对齐
`dx new --ohos` / `dx init --ohos` 生成的 git 依赖 SHALL 使用 `openharmony-ability` rev `2a74f81d`（与同步后 `deps-tauri3/openharmony-ability` commit 对齐）与仓库 `https://github.com/harmony-contrib/openharmony-ability.git`。

#### Scenario: 脚手架 rev 与 sibling 布局
- **WHEN** 无 sibling 源码目录时生成 OHOS 依赖
- **THEN** 生成的 `Cargo.toml` 中 `openharmony-ability` 与 `openharmony-ability-derive` 的 `rev` 为 `2a74f81d`

### Requirement: sibling ability 布局可配置
sibling 源码依赖发现 SHALL 按顺序尝试：环境变量 `DIOXUS_OHOS_ABILITY_SRC` 指向的仓根下 `crates/ability` 与 `crates/derive`；`dioxus_path` 各祖先目录下 `deps-tauri3/openharmony-ability/crates`；各祖先目录下 `openharmony-ability/crates`。首个同时存在两个 `Cargo.toml` 的候选 MUST 被采用为 path 依赖；全部未命中时回退 git+rev。

#### Scenario: sibling 布局候选
- **WHEN** 设置 `DIOXUS_OHOS_ABILITY_SRC` 指向含 `crates/{ability,derive}/Cargo.toml` 的目录；或仅存在祖先 `deps-tauri3/openharmony-ability/crates`；或仅存在祖先 `openharmony-ability/crates`
- **THEN** 分别命中对应候选并使用 path 依赖；候选顺序为 env → deps-tauri3 → sibling
