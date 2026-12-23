## ADDED Requirements

### Requirement: ability 源候选
脚手架与构建代码 SHALL 识别环境变量 `DIOXUS_OHOS_ABILITY_SRC` 作为 ability 源候选；`ability_crates_candidates` MUST 按顺序返回候选：显式 `DIOXUS_OHOS_ABILITY_SRC`（`<src>/crates`）→ 各祖先目录的 `deps-tauri3/openharmony-ability/crates` → 各祖先目录的 `openharmony-ability/crates`；仅当候选目录下 `ability/Cargo.toml` 与 `derive/Cargo.toml` 均存在时命中；env 指向无效目录时 MUST 回落到后续候选。候选布局目录名 MUST 收敛为命名常量并注释优先级。

#### Scenario: 候选顺序与 env 回落
- **WHEN** 调用 `ability_crates_candidates` 并检查 `OHOS_ABILITY_REV`；env 指向有效目录、无效目录，或仅祖先 `deps-tauri3`/sibling 目录存在
- **THEN** 候选顺序为 env → 祖先 `deps-tauri3/openharmony-ability/crates` → 祖先 `openharmony-ability/crates`；env 无效时回落到祖先 `deps-tauri3` 候选；`OHOS_ABILITY_REV == "2a74f81d"`；无候选命中返回 `None`

#### Scenario: ability 源环境变量在脚手架与构建中一致
- **WHEN** 通过 `DIOXUS_OHOS_ABILITY_SRC` 指定有效 ability 源并运行脚手架/构建准备
- **THEN** 脚手架与构建均使用该源目录的 ability/derive crate；未设置或无效时按候选顺序回落

### Requirement: 脚手架 README 与注释一致
`OHOS_README_SECTION` SHALL 准确描述实现：占位 PNG 在文件缺失或内容仍等于内置占位图时写入，自定义 `background.png`/`foreground.png`/`startIcon.png` 保留（MUST NOT 出现 "only written when absent"）；debugger 段 MUST 描述按构建目标 ABI 选择设备 `lldb-server`，候选路径 `native/llvm/lib/clang/<version>/bin/<abi>-linux-ohos/lldb-server` 与 `hms/native/lldb/<abi>-linux-ohos/lldb-server`，推送到 `/data/local/tmp/dx/lldb-server`，`hdc fport` 转发端口 10086 并打开 CodeLLDB attach URL（MUST NOT 出现 `llvm/bin/lldb-server`）。

#### Scenario: README lldb-server 与图标语义
- **WHEN** 检查 `OHOS_README_SECTION` 及脚手架生成的 README 输出
- **THEN** 含 `native/llvm/lib/clang/`、`hms/native/lldb/`、`/data/local/tmp/dx`、`fport`、`10086`、`placeholder`、`custom`；不含 `llvm/bin/lldb-server` 与 `only written when absent`；生成 README 含同一段落

### Requirement: 代码卫生与占位项记录
`ohos_permission_entries` MUST NOT 保留未使用参数（签名仅为 `config`）；`OHOS_PLUGIN_FACTORIES` MUST 位于 `request.rs` 的 `#[cfg(test)]` 模块内并注释用途；`decode_ohos_want_args`/`hex_nibble` MUST 仅存在于 `ohos_deploy.rs` 测试模块且注释用途；`rewrite_ohos_workspace_spec` 的 `workspace:*` 说明文档 MUST 位于该函数上，`resolve_ohos_hap_path` 保留自身 HAP 路径文档；默认 description MUST 保持 `"{executable_name} (Dioxus OHOS app)"` 并在文档/测试记录；占位 PNG 写入语义 MUST 为"缺失或内容等于内置占位图时写入，自定义文件（含空文件）保留"；p1 范围内 MUST NOT 新增或保留无依据的 `allow(dead_code)`。

#### Scenario: 未使用参数与测试夹具收敛
- **WHEN** 调用 `ohos_permission_entries(&config)` 并检查 `request.rs`/`ohos_deploy.rs` 生产段
- **THEN** 编译通过且权限条目/原因结果与既有断言一致；`request.rs` 生产段不含 `OHOS_PLUGIN_FACTORIES`（测试模块含之且 `every_bridge_factory_is_registered` 通过）；`ohos_deploy.rs` 生产段不含 `decode_ohos_want_args`/`hex_nibble`

#### Scenario: 注释归位与默认 description
- **WHEN** 检查 `request.rs` 文档注释并调用 `ohos_default_description`
- **THEN** "Upstream plugin packages declare" 文档紧邻 `fn rewrite_ohos_workspace_spec`，`resolve_ohos_hap_path` 文档以 "Resolve the final HAP path" 开头；默认 description `my-app` → `"my-app (Dioxus OHOS app)"`，不出现 `"Please describe the basic information."`

#### Scenario: 占位 PNG 写入语义
- **WHEN** 目标路径缺失、已有内容等于内置占位图、已有自定义 PNG（含空文件）
- **THEN** 缺失时写入内置占位图；等于占位图时返回 `Ok` 且内容不变；自定义文件内容保留
