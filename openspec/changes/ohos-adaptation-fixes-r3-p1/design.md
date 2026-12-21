# Design — ohos-adaptation-fixes-r3-p1

## Context

动机与范围见 `proposal.md` 与 `openspec/changes/ohos-adaptation-fixes-r3-master/roadmap.md`
（Phase 1）。当前实现位于 `ohos-baseline-p9`，关键现状：

- `packages/cli/src/cli/ohos_scaffold.rs` 把 `#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]`
  写进 managed block 模板（`OHOS_LIB_APP_TEMPLATE`，49 行）；用户已有代码追加/更新时该
  inner attribute 落在 item 之后，Rust 拒绝编译。`rewrite_dioxus_dependency`（530-563 行）
  只过滤 `version`，`workspace = true` 与 `path` 同时保留。`update_ohos_main_rs`（295-321
  行）用正则 `(?m)^fn\s+App\s*\(` 仅识别行首私有 `fn App(`；`pub(self)`/`pub(in ...)`/
  `async fn`/属性前缀均漏判。`is_ohos_project`（133-162 行）用 `contains("[ohos]")` 子串
  判定。
- `packages/cli/src/build/ohos_deploy.rs` 的 `ensure_hdc_success` 只看 `status.success()`；
  mkdir/send/ftpget/sandbox 调用各自只判退出码，忽略 hdc 退出 0 但输出 `[Fail]`/`error:`
  的情况；staging 错误文案写死 `hotreloaded`（补丁 `.so` 也走该函数）；bftpd 进程匹配硬编码
  `"-p 9021"`；`ohos_open_command_plan` 不接收 `args`；`open_ohos` 丢弃 `args`。
- `packages/cli/src/build/builder.rs` 的 `hotreload_bundled_assets`（1004 行起）忽略
  `process_file_to` 错误后仍继续推送；`open_debugger`（1864 行）OHOS 分支 `spawn()` 后丢弃
  `Child`，stderr 管道无人读取、子进程退出状态无人观察。
- `packages/cli/src/build/request.rs` 把 `OHOS_NDK_HOME` 导出为 `paths.sdk_root`
  （378 行；测试 `ohos_env_vars_with_merges_flags_and_tool_paths` 于 4858 行，4892 行断言
  `/sdk/12`），而 `scripts/ohos/build-multiarch.ps1::Resolve-OhosNativeRoot`（108-133 行）
  把 `OHOS_NDK_HOME` 当作 native root 直接返回；`OHOS_ABILITY_PACKAGES`（~3995 行）版本为
  字面量；`rewrite_ohos_workspace_spec`（4179 行）只替换 menu/ability 两个固定字符串；
  `copy_ohos_package_dir`（4405 行）复制前不清理目标；`collect_vendor_manifests`
  （`ohos_project.rs:104-139`）递归所有目录。
- `packages/cli/src/build/ohos_manifest.rs` 只读取 `config.ohos.permissions`，统一
  `permissions`（`packages/cli/src/config/manifest_mapper.rs` 映射到 Android/iOS）不产出
  OHOS 权限；`validate_deep_link_host` 只校验字符集与非空，接受 `-bad.com`、`bad..com`、
  `bad-.com` 等。
- `packages/cli/src/serve/runner.rs::hotpatch_target_supported` 对所有 `BundleFormat`
  返回 `true`；`packages/cli/src/build/patch.rs::anchor_instruction_bytes`（68-74 行）仅对
  Aarch64 / X86_64 返回指令字节，armv7/i686 到补丁生成期才报错。`runner.rs` 与
  `packages/cli/src/cli/hotpatch.rs:53` 仅调用 bundle 级校验。
- `scripts/ohos/build-multiarch.ps1::Set-ArchCompilerEnv`（135-161 行）把 armv7 映射为
  `armv7-linux-ohos`（sysroot 为 `arm-linux-ohos`）；`Resolve-OhosNativeRoot` 对
  `OHOS_SDK_NATIVE`/`OHOS_NDK_HOME` 不做 `llvm/bin` 归一化；`Find-MultiarchHap`（328-347
  行）硬编码 `target\dx\<pkg>\<profile>\ohos\entry\build\default\outputs\default`。本地
  `.cargo/config.toml` 存在同样的 armv7 目标错误与个人绝对路径，且被 `.gitignore:49` 忽略。
- `examples/ohos/hello-ohos/Cargo.toml` `default = []`；`assets/large-8mb.bin` 与
  `build-ohos.log` 已在根 `.gitignore:52-53` 忽略但工作树仍存在未跟踪副本，示例目录无局部
  `.gitignore`。
- `packages/cli/Cargo.toml:63-69` 已直接依赖 `proc-macro2`（`span-locations`）与 `syn`
  （`full`/`extra-traits`/`visit`/`visit-mut`），本 phase 无需新增依赖。

约束：p1 不修改 `packages/cli/assets/ohos/ffi/**`、`packages/cli/src/build/ohos_ffi.rs`
（p2）、`deps-tauri3/**`（p3）及 p2 文件；`.cargo/config.toml` 不入库、签名材料不读写；
设计阶段不运行 cargo/dx 构建；新增行为需 host UT，增量覆盖率目标 ≥80%。范围补充声明：
`packages/cli/src/cli/create.rs` 仅用于既有 scaffold 测试断言的必要更新（测试代码，非生产
逻辑）；`packages/cli/src/cli/hotpatch.rs` 仅一行 triple 校验调用点替换；二者已写入
`proposal.md` Impact。

## Goals / Non-Goals

**Goals:**

- 脚手架产物可编译且幂等；`--dioxus-path` 产物为合法 Cargo 依赖；`App` 识别覆盖常见
  语法；OHOS 工程判定不受注释/字符串干扰。
- hdc 调用统一错误判定、文案准确、端口常量化；dev 启动透传 `args`；热重载失败不推送
  旧文件；lldb-server 退出可观测。
- `OHOS_NDK_HOME` 在 CLI/脚本/生成器三处语义一致；armv7 目标与 sysroot 一致；能力包版本
  单点定义；workspace 依赖/目录复制/vendor 清单范围一致；统一权限映射到 OHOS；host 校验
  严格；hot-patch 门控与锚点能力一致。
- 脚本与示例卫生（SelfTest 覆盖、`hello-ohos` 默认 feature 与产物清理）。
- 每项新行为有具体可追溯的 host UT 或脚本 SelfTest 断言。

**Non-Goals:**

- 不在 p1 实现 `dioxus.args` Want 参数在桌面/ability 侧的消费（p1 只负责 CLI 编码与透传，
  交接给 p2/p3）。
- 不修改 `deps-tauri3` 的 NewWant 解析、ability 模板或 JS/ArkTS 运行时。
- 不修复 `packages/cli-config/src/lib.rs` 的 release 环境变量读取（报告 §8，仅记录）。
- 不提交 `.cargo/config.toml`、不触碰 `D:\xuqiu\dioxus-ohos\signing\`。
- 不新增 crate 依赖（复用 `toml_edit`、已直接依赖的 `syn`/`proc-macro2`、`serde_json5`、
  `serde_json`、`target-lexicon`、`object`）。

## Decisions

### D1 — 脚手架 inner attribute 提到文件顶部

- 拆分模板常量：
  - `pub(crate) const OHOS_LIB_INNER_ATTR: &str = "#![cfg_attr(not(target_env = \"ohos\"), allow(dead_code))]";`
  - `OHOS_LIB_APP_TEMPLATE` 去掉首行 inner attribute（保留 `#[path = "main.rs"] mod main_app;`
    及其后内容）。
- 新增纯函数 `pub(crate) fn ensure_inner_attr_at_top(content: &str) -> String`：
  - 保留可选 UTF-8 BOM（`\u{feff}`），其余部分按行处理。
  - 删除所有 `line.trim() == OHOS_LIB_INNER_ATTR` 的整行（含可能带 BOM 的首行），其余行
    保持原顺序与内容（注释/空白/用户 item 保留）。
  - 在剩余内容前插入 `{OHOS_LIB_INNER_ATTR}\n\n`；剩余内容为空时仅 `{OHOS_LIB_INNER_ATTR}\n`。
  - 结果保证：属性位于首行（BOM 之后）、全文件仅出现一次；对结果再次调用字节不变；前导
    空白/注释/旧 block 内属性均被规范化。
- `managed_lib_template(has_public_app)` 仅拼接 `OHOS_LIB_BEGIN`/block/`OHOS_LIB_END`。
- `write_ohos_lib_rs`：
  - `has_public_app == true` 时，Created / UpdatedManaged / RewroteLegacy / Appended 四条路径
    的最终文本都经 `ensure_inner_attr_at_top`；`Unchanged` 比较基于处理后文本。
  - `has_public_app == false` 使用 `OHOS_LIB_COMPILE_ERROR_TEMPLATE`，不写 inner attribute。
- 备选：把 attr 留在模板但检测用户代码并移动——需要解析/重写用户文件，易破坏用户格式；
  选择“行级归一化 + 顶部插入”方案。

### D2 — `--dioxus-path` 清除冲突依赖源键

- 常量 `const DIOXUS_DEP_SOURCE_KEYS: &[&str] = &["version", "workspace", "git", "branch", "tag", "rev", "registry", "registry-index", "path"];`
- `rewrite_dioxus_dependency` 对 `dependencies.dioxus`：
  - `Value::InlineTable`：复制除 `DIOXUS_DEP_SOURCE_KEYS` 之外的所有键（保留 `features`、
    `default-features`、`package`、`optional` 及未知非源键如 `custom-key`）。
  - `Item::Table`（`[dependencies.dioxus]`）：仅复制值为 value 的键，同样过滤源键。
  - 字符串值（`dioxus = "0.7.0"`）或其他非表形式：得到空 inline table。
  - 最后 `inline.insert("path", Value::from(toml_path_string(dioxus_path)))`（`/` 分隔，
    `toml_edit` 自动转义）。
- 仅修改 `dependencies.dioxus`；其它依赖（如 `serde = { workspace = true }`）保持原样。
- 测试逐值覆盖 9 个源键的移除 + 集合外键（`features`/`default-features`/`package`/
  `optional`/`custom-key`）保留。
- 备选：只删 `workspace` 与 `version`——遗漏 `git`/`rev` 等仍会与 `path` 冲突；采用完整
  源键集合。

### D3 — `App` 入口基于 syn 语法解析与可见性补齐

- 复用已有直接依赖 `syn` 与 `proc-macro2`（`span-locations`，`packages/cli/Cargo.toml:63-69`）。
- 结构：
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub(crate) struct AppExportResult {
      pub(crate) has_public_app: bool,
      pub(crate) rewritten: Option<String>,
      pub(crate) parse_error: Option<String>,
  }

  pub(crate) fn ensure_public_app(source: &str) -> AppExportResult;
  ```
- 算法：
  1. `syn::parse_file(source)`；失败 → `{ has_public_app: false, rewritten: None, parse_error: Some(err.to_string()) }`。
  2. 收集顶层 `file.items` 中 `Item::Fn` 且 `sig.ident == "App"` 的函数（嵌套 `mod` 内不匹配）。
  3. **若集合为空** → `{ has_public_app: false, rewritten: None, parse_error: None }`。
  4. 可见性判定 `is_crate_root_visible(vis)`：
     - `Visibility::Public(_)` → true。
     - `Visibility::Restricted(r)`：`r.path` 单段且 ident 为 `crate` 或 `super` → true；
       `self`、多段路径（`crate::x`）、`in` 限定到其它模块 → false。
     - `Visibility::Inherited` → false。
  5. 若所有顶层 `App` 均已具备 crate 根可见性 → `{ has_public_app: true, rewritten: None, parse_error: None }`。
  6. 否则对每个非可见的顶层 `App` 改写：
     - `Inherited`：在 `min(byte_start(constness/asyncness/unsafety/abi/fn_token))` 处插入
       `"pub "`（位于属性之后、`async`/`unsafe`/`fn` 之前）。
     - `Restricted`：将 `vis.span()` 的字节区间替换为 `"pub"`（保留原 `fn` 前空格）。
     - 字节区间：优先使用 `proc_macro2::Span::byte_range()`（`span-locations` 开启时返回
       原字符串字节 `Range<usize>`）；若不可用，则以 `LineColumn` 的行（1-based）与字符列
       （0-based，UTF-8 字符数）换算：`line_start = 行首字节偏移`，
       `byte_offset = line_start + line[..column].chars().map(char::len_utf8).sum()`；
       end 为独占。行首偏移表由 `source.char_indices()` 记录 `\n` 后一字节位置构建。
  7. 若多个 `App` 均私有，全部改写；返回 `{ has_public_app: true, rewritten: Some(new_source), parse_error: None }`。
- `update_ohos_main_rs(path) -> Result<bool>`：读取 `src/main.rs`，调用
  `ensure_public_app`；`parse_error = Some(e)` 时 `tracing::warn!("Failed to parse ... {e}")`；
  `has_public_app == false && parse_error.is_none()` 时
  `tracing::warn!("Skipping automatic OpenHarmony App export because `src/main.rs` does not define a top-level `App`.")`；
  `rewritten = Some(s)` 时写回；返回 `has_public_app`。不再使用 `regex` 处理 `App`。
- 备选：`syn` + `quote` 重新生成整个文件——会丢失用户格式/注释；选择基于字节区间的最小
  文本编辑。

### D4 — `is_ohos_project` 精确解析 `Dioxus.toml`

- `Cargo.toml`（`target_env = "ohos"` / `openharmony-ability`）、`src/lib.rs`
  （`with_openharmony_app`）、`build.rs`（`napi_build_ohos`）既有标记保持不变。
- `Dioxus.toml` 标记改为：读取文件 → `toml_edit::DocumentMut::from_str` → 成功且
  `doc.as_table().contains_key("ohos")` 才为 true；读取失败/解析失败/无该顶层键 → false。
- 覆盖 `[ohos]` 表、`ohos = { ... }` inline table 及 `ohos = true` 顶层键；注释与字符串中
  的 `[ohos]` 不再命中。
- 备选：`toml::Value` 解析——`toml_edit` 已是 CLI 直接依赖，无需新增。

### D5 — hdc 输出统一错误判定与文案

- 新增纯函数：
  ```rust
  pub(crate) fn ohos_hdc_output_is_error(status_success: bool, stdout: &str, stderr: &str) -> bool {
      !status_success || stdout.contains("[Fail]") || stdout.contains("error:")
          || stderr.contains("[Fail]") || stderr.contains("error:")
  }
  ```
- `ensure_hdc_success(tool_label, status_success, stdout, stderr)`：改用上述判定；错误消息
  保持 `"Failed to run {tool_label}: {stdout}{stderr}"`。
- `ohos_ps_output_is_error(status_success, output)` 委托
  `ohos_hdc_output_is_error(status_success, output, "")`。
- 各调用点：
  - `stage_ohos_file_to_session_cache`：
    - mkdir：`ohos_hdc_output_is_error(create.status.success(), &stdout, &stderr)` 时返回
      错误，context/消息保留 `"Failed to create OHOS staging directory"`。
    - send：错误时 context `"Failed to stage OHOS file"`，消息
      `"Failed to stage OHOS file: {stdout}{stderr}"`（不含 `hotreloaded`）。
  - `copy_ohos_staged_file_to_sandbox`：`ftpget` 输出判定为错误时保持消息
    `"Failed to copy OHOS staged asset {} -> {}: {}{}"`（同时覆盖退出 0 但输出标记）。
  - `ensure_ohos_sandbox_dir`：`already_exists = stdout.contains("File exists") || stderr.contains("File exists")`；
    当 `ohos_hdc_output_is_error(status_success, &stdout, &stderr) && !already_exists` 时
    报错；`already_exists == true` 时直接接受（无论退出码或其它标记，如退出 1 +
    `[Fail] File exists` → Ok）。
  - 需要读取 stdout/stderr 的位置用 `Command::output()` 或保持既有 helper（按现有实现
    形式适配，确保 `stdout`/`stderr` 可获取）。
- `stage_ohos_file_to_sandbox` 公共签名不变（`cli/hotpatch.rs` 调用点无需改动）。
- `ohos_bftpd_process_running_for_port(ps_output: &str, port: u16) -> bool`：
  `line.contains("bftpd") && line.contains(&format!("-p {port}"))`；
  `ohos_bftpd_process_running(ps_output)` 委托 `OHOS_BFTPD_PORT`（`const OHOS_BFTPD_PORT: u16 = 9021;`）。
- 备选：只在 `ensure_hdc_success` 判定——无法覆盖绕过它的直接调用；统一 helper 覆盖全部
  hdc 输出。

### D6 — `args` 透传与 Want 参数编码

- 常量 `pub(crate) const OHOS_WANT_ARGS_KEY: &str = "dioxus.args";`。
- 编码（`ohos_deploy.rs`）：
  ```rust
  pub(crate) fn encode_ohos_want_args(args: &[String]) -> Option<String>;
  pub(crate) fn decode_ohos_want_args(encoded: &str) -> anyhow::Result<Vec<String>>;
  ```
  - 编码：空切片 → `None`；否则对每个 arg 输出 `format!("{}:{}", bytes.len(), hex_lower(bytes))`
    并拼接（`hex_lower` 本地实现，无需 hex crate）。例：`["a", "b c"]` →
    `"1:613:622063"`；`[""]` → `"0:"`；`["--flag", "hello world"]` →
    `"6:2d2d666c616711:68656c6c6f20776f726c64"`。
  - 解码：空串 → `Ok(vec![])`；循环解析：至少一个 ASCII 数字 + `:`，长度可 `usize` 解析，
    剩余长度足够且为偶数，两位 hex 解析为字节，`String::from_utf8` 校验；任何缺失/非法/
    越界/尾随字符返回含 `"invalid OHOS want args encoding"` 的 Err。
- 命令计划：
  ```rust
  pub(crate) fn ohos_open_command_plan(
      device: Option<&str>,
      application_id: &str,
      port: u16,
      hap_path: &Path,
      env_file: &Path,
      remote_cache: &Path,
      args: &[String],
  ) -> Vec<Vec<String>>;
  ```
  - 前 5 条命令不变；第 6 条 `aa start -a EntryAbility -b <application_id>`，当
    `encode_ohos_want_args(args)` 为 `Some(encoded)` 时追加 `"--ps", OHOS_WANT_ARGS_KEY, encoded`
    （仍为 6 条命令）。
  - 空 args 时输出与现有测试完全一致。
- 调用链（生命周期）：
  - `AppBuilder::open(...)` Ohos 分支调用
    `self.open_ohos(devserver_ip, envs, args.to_vec()).await?`（`args` 为 `&[String]`，克隆为
    owned `Vec<String>`）。
  - `open_ohos(devserver_ip, envs, args: Vec<String>)`：将 owned `args` move 进
    `tokio::spawn(async move { ... })`，在任务内调用
    `ohos_open_command_plan(..., &args)`；满足 `'static` 约束。
  - 既有测试调用 `ohos_open_command_plan` 处补 `&[]`。
- 交接：设备侧/桌面侧解析 `dioxus.args`（hex 解码）不在 p1；在 design 与 notes 记录
  `OHOS_WANT_ARGS_KEY`/格式供 p2/p3 使用。

### D7 — 热重载资源处理失败跳过推送

- 在 `builder.rs` 新增：
  ```rust
  pub(crate) fn process_hotreloaded_asset(
      options: &manganis::AssetOptions,
      changed_file: &Path,
      output_path: &Path,
      esbuild: Option<&Path>,
  ) -> bool
  ```
  调用 `crate::opt::process_file_to(options, changed_file, output_path, esbuild)`；`Err(e)`
  时 `tracing::warn!("Failed to process hotreloaded asset {}: {e}", changed_file.display())`
  并返回 `false`；`Ok(())` 返回 `true`。
- 推送决策纯函数（便于 UT）：
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub(crate) enum HotreloadPushTarget { Skip, Android, Ohos, Local }

  pub(crate) fn hotreload_push_target(
      bundle: BundleFormat,
      processed_ok: bool,
  ) -> HotreloadPushTarget
  ```
  `processed_ok == false` → `Skip`；true 时 Android → `Android`，Ohos → `Ohos`，其余 → `Local`。
- `hotreload_bundled_assets` 循环：先移除旧 output（保持现状），调用
  `process_hotreloaded_asset`；`match hotreload_push_target(bundle, ok)`：`Skip => continue`，
  `Android =>` 既有 Android 推送，`Ohos =>` 既有 `copy_file_to_ohos_tmp` 推送，`Local =>`
  加入 bundled names。失败资源不推送、不加入返回列表。
- `manganis::AssetOptions` 需在 `builder.rs` 引入（`use manganis::AssetOptions;`）。

### D8 — lldb-server 子进程退出跟踪

- 在 `builder.rs`：
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub(crate) struct LldbServerExit {
      pub(crate) success: bool,
      pub(crate) summary: String,
      pub(crate) stderr: String,
  }

  pub(crate) fn lldb_server_exit_summary(success: bool, code: Option<i32>) -> String {
      if success {
          "OpenHarmony lldb-server exited cleanly".to_string()
      } else {
          match code {
              Some(code) => format!("OpenHarmony lldb-server exited with status {code}"),
              None => "OpenHarmony lldb-server terminated by signal".to_string(),
          }
      }
  }

  pub(crate) async fn monitor_ohos_lldb_server(mut child: Child) -> LldbServerExit
  ```
  - `monitor_ohos_lldb_server`：`let mut stderr = String::new(); if let Some(mut pipe) = child.stderr.take() { let _ = pipe.read_to_string(&mut stderr).await; }`（`tokio::io::AsyncReadExt`）；`let status = child.wait().await`；`Ok(status)` →
    `success = status.success()`，`code = status.code()`，`summary = lldb_server_exit_summary(success, code)`；`Err(e)` → `success = false`，`summary = format!("OpenHarmony lldb-server wait failed: {e}")`。
- `open_debugger` OHOS 分支：保留 `let mut child = Command::new(...).stdout(Stdio::null()).stderr(Stdio::piped()).kill_on_drop(false).spawn()?;`（`spawn()` 失败仍走既有错误传播）；`tokio::spawn(async move { let exit = monitor_ohos_lldb_server(child).await; if exit.success { tracing::debug!(...exit.summary, stderr = %exit.stderr); } else { tracing::warn!(...exit.summary, stderr = %exit.stderr); } });`。stdout 置 null 避免无人读管道阻塞；stderr 由监视任务排空。
- 备选：只 `wait()` 不读 stderr——lldb-server 输出多时可能阻塞；选择排空后 wait。

### D9 — `OHOS_NDK_HOME` 语义统一

- CLI：`ohos_env_vars_with_lookup` 中 `("OHOS_NDK_HOME", paths.sdk_native)`（原为
  `paths.sdk_root`）；`("OHOS_SDK_NATIVE", paths.sdk_native)` 保持。更新 request.rs 现有测试
  `ohos_env_vars_with_merges_flags_and_tool_paths`（4858 行）断言
  `OHOS_NDK_HOME == Some("/sdk/12/native")`（4892 行）。
- 脚本：`scripts/ohos/build-multiarch.ps1` 新增/复用 `Resolve-NativeRootFromEnvValue`
  - 接受 `<p>`（`<p>/llvm/bin` 存在）、`<p>/native`（`<p>/native/llvm/bin` 存在）、
    `<p>/default/openharmony/native`（含 `llvm/bin`）三种形态，返回 native root；
  - 顺序：`OHOS_SDK_NATIVE` → `OHOS_NDK_HOME` → `OHOS_SDK_HOME` → `DEVECO_SDK_HOME`；
    每个变量值无效（路径不存在或无 `llvm/bin`）则继续下一个；
  - 全部无效后回退 `%LOCALAPPDATA%\OpenHarmony\Sdk` autodetect（既有逻辑）。
- `scripts/ohos/gen-cargo-config.ps1` 复用同一归一化顺序（独立脚本内实现相同 helper，
  SelfTest 覆盖）。
- SelfTest 用仓库外临时目录（`[System.IO.Path]::GetTempPath()` 下唯一子目录）构造
  `<tmp>/sdk/native/llvm/bin` 并保存/恢复四个环境变量；用例覆盖：仅 `OHOS_NDK_HOME=<native>`
  → native；仅 `OHOS_NDK_HOME=<sdk>` → `<sdk>/native`；`OHOS_SDK_NATIVE` 存在时优先于
  `OHOS_NDK_HOME`；`OHOS_NDK_HOME` 无效 + `OHOS_SDK_HOME` 有效 → SDK_HOME 归一化；`OHOS_SDK_HOME`
  无效 + `DEVECO_SDK_HOME` 有效 → DEVECO 归一化。

### D10 — 能力包版本常量

- `request.rs`：
  ```rust
  pub(crate) const OHOS_ABILITY_PACKAGE_RELEASE: &str = "1.0.0-beta.11";
  pub(crate) const OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE: &str = "1.0.0-beta.12";
  ```
  `OHOS_ABILITY_PACKAGES` 14 项中 `plugins/webview` 使用
  `OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE`，其余 13 项使用 `OHOS_ABILITY_PACKAGE_RELEASE`。
- 既有测试 `ohos_ability_package_versions_match_the_release_pin` 与
  `ohos_ability_package_versions_match_vendored_manifests` 保留并新增对常量字面值的直接断言。

### D11 — workspace 依赖结构化改写

- `rewrite_ohos_workspace_spec` 改为：
  - 读取清单（缺失 → `Ok(())`）；`serde_json5::from_str::<serde_json::Value>`（非法 →
    `Err` 含路径）。
  - 遍历 `dependencies` 与 `devDependencies` 对象（若存在且为对象）：对字符串值以
    `"workspace:"` 开头者：
    - `"@ohos-rs/ability"` → `"file:../../native_ability"`
    - `"@ohos-rs/ability-plugin-<name>"` → `"file:../<name>"`（`<name>` 非空）
    - 其它 → `bail!("{path}: unsupported workspace dependency `{dep}`")`（含清单路径与包名）
  - 无任何改写 → 不写文件（字节不变）。
  - 有改写 → `serde_json::to_string_pretty(&value)` + `"\n"` 写回。
  - 幂等：改写后值不再以 `workspace:` 开头，二次调用不写。
- 覆盖 `workspace:*`、`workspace:^`、`workspace:~`、`workspace:1.0.0` 等所有前缀。
- 备选：字符串 `.replace`——只覆盖固定包且会误替换注释/非依赖字段；选择 JSON5 解析。

### D12 — 包目录复制清理与 vendor 清单范围一致

- `ohos_project.rs` 定义共享常量：
  ```rust
  pub(crate) const OHOS_VENDOR_SKIP_DIRS: &[&str] =
      &["oh_modules", "node_modules", "build", ".hvigor"];
  ```
- `collect_vendor_manifests` 递归时：若目录名在 `OHOS_VENDOR_SKIP_DIRS` 中 → 跳过该目录
  （不进入、不收集其中清单）。
- `copy_ohos_package_dir(src, dst)`（在 `request.rs`）：若 `dst` 存在，先 `read_dir(dst)`，
  对每个条目：名称为 `"oh_modules"` → 保留；否则目录 `remove_dir_all`、文件
  `remove_file`。随后按现有递归复制，跳过 `OHOS_VENDOR_SKIP_DIRS` 同名目录。
- `clean_ohos_ohpm_state` 不变（只清根与 entry 的 `oh_modules` 与 lockfile）；vendor 内
  `oh_modules` 由 `prune_ohos_vendor`/`copy_ohos_package_dir` 管理。
- 备选：复制前清空整个 dst——会删除已安装的 `oh_modules` 导致重复安装；选择保留。

### D13 — 统一 `permissions` 映射到 OHOS

- `packages/cli/src/config/manifest_mapper.rs`：
  - `ManifestMapper` 增加 `pub ohos_permissions: Vec<String>`。
  - `from_config(permissions, deep_links, background, android, ios, macos)` 中调用
    `map_ohos_permissions(permissions)`（纯函数，按固定字段顺序，先 Read 后 Write 等）填充。
  - 映射表（OpenHarmony API 12 权限名；标注 ACL 需求供文档记录）：

    | 统一字段 | 配置值（serde） | OHOS 权限（顺序） |
    |---|---|---|
    | `location` | `fine` | `ohos.permission.LOCATION`, `ohos.permission.APPROXIMATELY_LOCATION` |
    | `location` | `coarse` | `ohos.permission.APPROXIMATELY_LOCATION` |
    | `camera` | any | `ohos.permission.CAMERA` |
    | `microphone` | any | `ohos.permission.MICROPHONE` |
    | `photos` | `read` / `write` / `read-write` | `ohos.permission.READ_IMAGEVIDEO` / `WRITE_IMAGEVIDEO` / both |
    | `bluetooth` | any | `ohos.permission.ACCESS_BLUETOOTH` |
    | `background-location` | any | `ohos.permission.LOCATION_IN_BACKGROUND` |
    | `contacts` | `read` / `write` / `read-write` | `ohos.permission.READ_CONTACTS` / `WRITE_CONTACTS` / both |
    | `calendar` | `read` / `write` / `read-write` | `ohos.permission.READ_CALENDAR` / `WRITE_CALENDAR` / both |
    | `biometrics` | any | `ohos.permission.ACCESS_BIOMETRIC` |
    | `nfc` | any | `ohos.permission.NFC_TAG` |
    | `motion` | any | `ohos.permission.ACTIVITY_MOTION` |
    | `health` | `read` / `write` / `read-write` | `ohos.permission.READ_HEALTH_DATA` / `WRITE_HEALTH_DATA` / both |
    | `speech` | any | `ohos.permission.MICROPHONE` |
    | `media-library` | any | `ohos.permission.READ_AUDIO` |
    | `nearby-wifi` | any | `ohos.permission.GET_WIFI_INFO` |
    | `notifications` | any | 无（OHOS 通知无 requestPermission） |
    | `siri` / `homekit` / `local-network` | any | 无（iOS 专属；`local-network` 由 INTERNET 覆盖） |

- `packages/cli/src/build/ohos_manifest.rs`：
  - `ohos_request_permissions(config)` 顺序：`INTERNET_PERMISSION` → 统一映射
    （`ManifestMapper::from_config(...).ohos_permissions` 或直接调用共享映射函数）→
    `config.ohos.permissions`（trim/校验/去重）→ 全局保序去重。
  - `config.ohos.permissions` 中非法名仍返回错误（既有行为）。
- `packages/cli/src/config/dioxus_config.rs` 的 `permissions` 字段文档注释更新提及 OHOS
  （`manifest.rs` 仅作为类型定义只读引用，不修改）。
- 备选：在 `ohos_manifest.rs` 内复制映射逻辑——会与 Android/iOS 映射漂移；选择
  `ManifestMapper` 单一映射源。
- 风险：权限名/ACL 级别需在真机 `module.json5` 验证；设计以 API 12 常用名为准并在 notes
  标注待真机核对。

### D14 — DeepLink host 校验

- `validate_deep_link_host(host: &str) -> Result<()>`：
  - `let rest = host.strip_prefix("*.").unwrap_or(host);`
  - 拒绝：`rest.is_empty()`；`rest.starts_with('.')`；`rest.ends_with('.')`；
  - 按 `.` 分割，每个 label：非空；首字符与尾字符均不为 `-`；所有字符为 ASCII 小写字母、
    数字或 `-`（因此拒绝大写、空格、`*`、`_`）。
  - 错误信息包含原 host 与 `[deep_links] hosts`。
- 合法：`example.com`、`*.example.com`、`a-b.example.com`、`localhost`、`127.0.0.1`。
- 非法：`-bad.com`、`bad-.com`、`bad..com`、`.example.com`、`example.com.`、`*.`、
  `*..example.com`、`*.*.example.com`、`a.-b.com`、`Example.com`、`a b.com`、`_x.com`。

### D15 — hot-patch 按架构门控

- `build/patch.rs`：
  ```rust
  pub(crate) fn ohos_hotpatch_triple_supported(triple: &target_lexicon::Triple) -> bool {
      use target_lexicon::Architecture;
      let arch = match triple.architecture {
          Architecture::Aarch64(_) => object::Architecture::Aarch64,
          Architecture::X86_64 => object::Architecture::X86_64,
          Architecture::Arm(_) => object::Architecture::Arm,
          Architecture::X86_32(_) => object::Architecture::I386,
          _ => return false,
      };
      anchor_instruction_bytes(arch).is_some()
  }
  ```
  `anchor_instruction_bytes` 保持 Aarch64/X86_64 为 `Some`，其余 `None`；OHOS 生成路径继续
  返回 `"unsupported architecture for OHOS hot-patch anchor: {}"`。
- `serve/runner.rs`：
  ```rust
  pub(crate) fn hotpatch_target_supported_for_triple(
      bundle: BundleFormat,
      triple: &target_lexicon::Triple,
  ) -> bool {
      match bundle {
          BundleFormat::Ohos => crate::build::ohos_hotpatch_triple_supported(triple),
          _ => hotpatch_target_supported(bundle),
      }
  }

  pub(crate) fn validate_hotpatch_support_for_triple(
      bundle: BundleFormat,
      triple: &target_lexicon::Triple,
      enabled: bool,
  ) -> anyhow::Result<()> {
      if !enabled || hotpatch_target_supported_for_triple(bundle, triple) {
          return Ok(());
      }
      if bundle == BundleFormat::Ohos {
          anyhow::bail!(
              "Hot-patching is not supported for the Ohos target on {triple}: \
               OHOS hot-patch anchors are only available for aarch64 and x86_64"
          );
      }
      anyhow::bail!("Hot-patching is not supported for the {bundle:?} target");
  }
  ```
  保持 `hotpatch_target_supported(bundle)` 对所有格式 true（既有契约/测试不变）与
  `validate_hotpatch_support(bundle, enabled)`（既有测试不变，供兼容）。
- 调用点：`runner.rs` 两处（client/server）改用
  `validate_hotpatch_support_for_triple(bundle, &triple, use_hotpatch_engine)`；
  `cli/hotpatch.rs:53` 改为
  `validate_hotpatch_support_for_triple(request.bundle, &request.triple, true)?`（`request`
  已有 `triple: Triple` 字段；此一行为 p1 文件范围外的必要调用点修改，已在 proposal 声明）。
- 备选：直接让 `hotpatch_target_supported(Ohos)` 返回 false——会破坏既有“OHOS bundle 支持”
  语义及 source-inspection 测试；选择 triple 维度扩展。

### D16 — 脚本修复与生成器

- `scripts/ohos/build-multiarch.ps1`：
  - `Resolve-OhosNativeRoot`：四变量归一化（见 D9），返回 native root。
  - `Set-ArchCompilerEnv`：`$clangTarget = Get-SysrootTargetForTriple -Triple $triple`
    （aarch64 → `aarch64-linux-ohos`，armv7 → `arm-linux-ohos`，x86_64 →
    `x86_64-linux-ohos`）；flags 仍 `"--target=$clangTarget --sysroot=$sysrootFlag -D__MUSL__"`；
    `CC_/CXX_/CFLAGS_/CXXFLAGS_/AR_` 变量名仍按 triple 下划线形式。
  - `Find-MultiarchHap`：新增 `-Root`（默认 `$RepoRoot`）；
    `$sanitized = $Package.Replace('-', '_')`；先查
    `Join-Path $Root "target/dx/$sanitized/$profileDir"` 递归收集
    `entry-default-*.hap`；选择规则：若存在未签名文件（文件名含 `unsigned` 或非
    `signed`），只在未签名集合中按 `LastWriteTimeUtc` 降序取首个；否则在签名集合中取最新；
    未找到则查 `Join-Path $Root "target/dx/$sanitized"` 递归按同一规则取最新；仍无 →
    `$null`。
  - `Invoke-SelfTest` 增加：四变量归一化与优先级用例（保存/恢复 env）、三架构
    `Set-ArchCompilerEnv` flags 断言、`Find-MultiarchHap` 标准/替代布局/profile/未签名优先
    于最新签名/同集合取最新/null 用例。
- `scripts/ohos/gen-cargo-config.ps1`（新增）：
  - 参数：`-NativeRoot <path>`（可选，缺省按四变量归一化 + autodetect）、`-OutFile <path>`
    （默认 `<RepoRoot>/.cargo/config.toml`）、`-SelfTest`。
  - 生成内容：对三个 triple（`aarch64-unknown-linux-ohos`、`armv7-unknown-linux-ohos`、
    `x86_64-unknown-linux-ohos`）输出：
    ```toml
    [target.<triple>]
    linker = "<native>/llvm/bin/clang.exe"   # Windows；Unix 为 <native>/llvm/bin/<triple>-clang
    rustflags = [
      "-C", "link-arg=--target=<sysroot target>",
      "-C", "link-arg=--sysroot=<native>/sysroot",
      "-L", "native=<native>/sysroot/usr/lib/<sysroot target>",
    ]
    ```
    路径分隔符统一 `/`；armv7 的 `<sysroot target>` 为 `arm-linux-ohos`；Unix linker 命名
    与 `build-multiarch.ps1:149` 一致（`<triple>-clang`，不存在时回退 `clang`）。
  - 无有效 native root → 非零退出且不写文件；写入前确保父目录存在；不触碰 `.gitignore`。
  - `-SelfTest`：用临时 fake native root 生成到临时 OutFile，断言三段、`--target=`、
    `usr/lib/<target>`、armv7 无 `armv7-linux-ohos`、所有 linker/rustflags 路径均以传入
    native root 开头且不含仓库工作区路径（`$RepoRoot`/`D:/xuqiu`）、缺省 native root
    归一化（保存/恢复 env）、缺根失败、仓库 `.gitignore` 含 `/.cargo/config.toml`。
    不断言“不含 `C:/Users/`”——Windows 临时目录位于用户目录下，改用“仅引用传入 native root”
    的判定。
- 本地 `.cargo/config.toml` 由 developer 运行生成器重建（本地文件，不提交）；文档记录在
  `../notes/ohos-setup.md` / `../notes/ohos-native-build-guide.md`。

### D17 — hello-ohos 默认 feature 与产物卫生

- `examples/ohos/hello-ohos/Cargo.toml`：`default = ["mobile"]`（`mobile = ["dioxus/mobile"]`
  不变）。
- 新增 `examples/ohos/hello-ohos/.gitignore`：
  ```
  /assets/large-8mb.bin
  /build-ohos.log
  ```
- 删除工作树中未跟踪的 `examples/ohos/hello-ohos/assets/large-8mb.bin` 与
  `examples/ohos/hello-ohos/build-ohos.log`（仅删除生成物，不删 `assets/` 下其它文件）。
- `build.rs` 不变（仍按需生成 8 MiB `assets/large-8mb.bin`）。
- 验证：`cargo metadata --manifest-path examples/ohos/hello-ohos/Cargo.toml --no-deps`
  解析 features；`git check-ignore`（或根/局部 `.gitignore` 文本断言）验证忽略；无 host UT
  （非 Rust 库代码，列入覆盖率豁免）。

### D18 — §8 记录项（只记录，不修改代码）

- 核实结论：`packages/cli-config/src/lib.rs` 的 `read_env_config!` 在 debug 构建使用运行时
  `std::env::var`，release 构建使用编译期 `option_env!`；`is_cli_enabled()` 与 `build_id()`
  在两种构建均使用运行时 `std::env::var`。OHOS debug 启动通过
  `packages/desktop/src/launch_ohos.rs::load_debug_env_file()` 在 debug 构建把 session
  `.env` 写入进程环境；release 独立启动不加载 `.env`，仅能读取构建期 `option_env!` 捕获
  的 `read_env_config!` 键。p1 不修改 `cli-config`/desktop 代码，只在 design 与
  `../notes/ohos-setup.md`（或 `manual-tests-ohos.md`）记录结论与卡点。

## Risks / Trade-offs

- [OpenHarmony 权限名/ACL 级别与设备 SDK 版本相关] → 采用 API 12 常用权限名，映射为纯函数
  便于修正；在 notes 记录待真机核对清单。
- [span 区间编辑对宏/注释边界敏感] → 优先使用 `Span::byte_range()`；回退按 UTF-8 字符列
  换算字节；仅对 `App` 可见性区间做最小替换；失败时保持文件不变并回退 compile_error
  模板，幂等测试覆盖。
- [hdc 输出错误标记可能误伤正常文件名含 `error:`] → 与既有 `ohos_ps_output_is_error` 语义
  一致，仅匹配 `[Fail]`/`error:` 子串；`File exists` 例外单独放行。
- [`.cargo/config.toml` 为本地未跟踪文件] → 生成器默认输出路径即本地文件，SelfTest 只写
  临时目录；不提交、不读取个人路径。
- [hello-ohos 删除生成物可能被构建重新创建] → 已由局部 `.gitignore` 忽略；`build.rs`
  保留按需生成。
- [`dioxus.args` 设备侧消费未实现] → 交接给 p2/p3；p1 测试覆盖编码/计划/透传接线。
- [p1 范围外两处必要小改动] → `cli/hotpatch.rs` 一行调用点与 `cli/create.rs` 既有测试断言
  更新已在 proposal Impact 声明；其余 p2/p3 文件不触碰。

## Test Design

口径：新增/修改生产行以 host 可插桩为准，排除 `#[cfg(test)]` 模块与测试文件；增量覆盖率
目标 ≥80%。Rust UT 均用 `tempfile::tempdir()` 隔离文件系统；fake hdc 复用
`ohos_deploy.rs` 既有脚本模式扩展。脚本用 `-SelfTest`；hello-ohos 用 metadata/ignore
断言（非 host UT，豁免覆盖率）。

**期望值来源锚点**（“来源”列 `Dn` 对应上文决策；关键权威位置）：
- 锚点指令字节与支持架构：`packages/cli/src/build/patch.rs:65-74`（`OHOS_ANCHOR_SYMBOL`/
  `anchor_instruction_bytes`）。
- 能力包版本与清单：`packages/cli/src/build/request.rs:~3995` 的
  `OHOS_ABILITY_PACKAGES` 与 vendored `oh-package.json5`。
- `OHOS_NDK_HOME` 旧断言位置：`packages/cli/src/build/request.rs:4858-4893`。
- 存储读写 serde 值：`packages/cli/src/config/manifest.rs:242-258`（`read`/`write`/`read-write`）。
- 脚本 clang/linker 命名与映射：`scripts/ohos/build-multiarch.ps1:135-161`；环境归一化
  `108-133`；HAP 探测 `328-347`。
- 检视报告：`D:\xuqiu\dioxus-ohos\review-report\ohos-adaptation-gap-audit-round3.md` §1/§2/§8。

| Capability | Scenario | 测试锚点 | 具体预期（可断言值） | 来源 |
|---|---|---|---|---|
| ohos-cli-scaffold | Created 模板首行含 inner attribute 且仅一次 | `cli/ohos_scaffold/tests.rs::scaffold_inner_attr_created_template_at_top` | 空 `src/lib.rs` + `pub fn App(){}` → 文本以 `#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]\n` 开头；`matches(attr).count() == 1`；`#[path = "main.rs"]` 索引 > attr 索引 | D1; `ohos_scaffold.rs:49-80` |
| ohos-cli-scaffold | Appended 与旧 managed block 升级后 inner attribute 位于顶部且幂等 | `cli/ohos_scaffold/tests.rs::scaffold_inner_attr_appended_and_legacy_idempotent` | 用户 `pub fn helper() {}` → 文件首行 attr、helper 保留、block 内无 `#![`、count==1；前导空行/注释 `// 你好\nfn x(){}` → attr 在第 1 行、注释保留、count==1；旧 block（body 内含 attr）→ 升级后首行 attr、count==1、二次执行字节相同 | D1; `ohos_scaffold.rs:333-387` |
| ohos-cli-scaffold | 无 App 的 compile_error 模板不写 inner attribute | `cli/ohos_scaffold/tests.rs::scaffold_compile_error_template_has_no_inner_attr` | 无 App 项目 → lib.rs 不含 `#![cfg_attr(not(target_env = "ohos")`；含 `compile_error!` | D1; `ohos_scaffold.rs:82-87` |
| ohos-cli-scaffold | workspace 与表形式依赖改写后仅保留 path 及兼容键 | `cli/ohos_scaffold/tests.rs::dioxus_path_removes_conflicting_source_keys` | 逐值构造含每个源键（`version`、`workspace`、`git`、`branch`、`tag`、`rev`、`registry`、`registry-index`、`path`）的 inline/table 依赖 + 兼容键 `features`/`default-features`/`package`/`optional`/`custom-key` → 输出键集 == {`path`, `features`, `default-features`, `package`, `optional`, `custom-key`}（9 个源键逐一不出现）；`features == ["router"]` | D2; `ohos_scaffold.rs:530-563` |
| ohos-cli-scaffold | 字符串依赖转换为仅 path 的 inline table | `cli/ohos_scaffold/tests.rs::dioxus_path_string_dependency_becomes_inline_table` | `dioxus = "0.7.0"` → 解析后 `dependencies.dioxus` 为表且键集 == {`path`}，`path` 指向传入路径且用 `/` | D2 |
| ohos-cli-scaffold | 其它依赖的 workspace 键不受影响 | `cli/ohos_scaffold/tests.rs::dioxus_path_preserves_other_workspace_dependencies` | `serde = { workspace = true }` 解析后 `workspace == true` 且无 `path` | D2 |
| ohos-cli-scaffold | 属性、async 与私有 App 被补齐为 pub 且其余语法保留 | `cli/ohos_scaffold/tests.rs::app_export_rewrites_attr_async_private` | `#[component]\nasync fn App() -> Element { rsx!{} }` → 含 `#[component]`、`pub async fn App()`、函数体不变；`unsafe fn App` → `pub unsafe fn App`；`// 你好\nasync fn App()`（非 ASCII 前缀）→ `// 你好\npub async fn App()`；`has_public_app=true` | D3; `ohos_scaffold.rs:295-321` |
| ohos-cli-scaffold | 已具备 crate 根可见性的 App 不改写而受限可见性被替换为 pub | `cli/ohos_scaffold/tests.rs::app_export_preserves_crate_visible_and_rewrites_restricted` | `pub(crate) fn App`、`pub(super) fn App` → 文件字节不变；`pub(self) fn App`、`pub(in crate::views) fn App` → 变为 `pub fn App` 且无原限定残留 | D3 |
| ohos-cli-scaffold | 嵌套、缺失或不可解析的 App 不改写并返回未找到 | `cli/ohos_scaffold/tests.rs::app_export_skips_nested_missing_and_invalid` | `mod inner { fn App(){} }` → `has_public_app=false, parse_error=None`；无 App → 同上；`fn App( {` → `has_public_app=false, parse_error=Some(_)`；`update_ohos_main_rs` 返回 false 且 main.rs 字节不变 | D3 |
| ohos-cli-scaffold | App 可见性补齐幂等 | `cli/ohos_scaffold/tests.rs::app_export_is_idempotent` | 对 `fn App(){}` 改写结果再次 `ensure_public_app` → `rewritten=None`、`has_public_app=true`、`parse_error=None` | D3 |
| ohos-cli-scaffold | 注释与字符串中的 [ohos] 不误判 | `cli/ohos_scaffold/tests.rs::is_ohos_project_ignores_comments_and_strings` | Dioxus.toml 为 `# [ohos]\ntitle = "[ohos]"\n` 或 `[application]\ntitle = "[ohos]"` → `is_ohos_project` false | D4; `ohos_scaffold.rs:143-150` |
| ohos-cli-scaffold | 合法表与 inline 表判定为 OHOS 而非法 TOML 判定为非 OHOS | `cli/ohos_scaffold/tests.rs::is_ohos_project_detects_table_and_inline_and_rejects_invalid_toml` | `[ohos]\n` → true；`ohos = { permissions = [] }` → true；`[ohos` → false | D4 |
| ohos-cli-device-deploy | 退出码为 0 但输出含 [Fail] 或 error: 判为失败 | `build/ohos_deploy.rs::tests::hdc_success_rejects_zero_exit_error_markers` | `ensure_hdc_success("x", true, "[Fail] bad", "")` Err 含 `Failed to run x:` 与 `[Fail] bad`；stderr `"error: y"` 同样 Err；`(true, "", "")` Ok | D5; `ohos_deploy.rs` `ensure_hdc_success` |
| ohos-cli-device-deploy | mkdir、send、ftpget 与 sandbox 目录的标记错误均报错 | `build/ohos_deploy.rs::tests::stage_helpers_reject_error_markers_on_zero_exit` | fake hdc 新 `*_fail_marker` 模式（exit 0 + `[Fail]`）→ 分别 Err 含 `Failed to create OHOS staging directory` / `Failed to stage OHOS file` / `Failed to copy OHOS staged asset` / sandbox 目录错误前缀 + `[Fail]` | D5 |
| ohos-cli-device-deploy | sandbox File exists 例外仍视为成功 | `build/ohos_deploy.rs::tests::sandbox_dir_accepts_file_exists_marker` | `ftpget -M` 退出 1 且 stdout `[Fail] File exists` → Ok；退出 0 且 `[Fail]`（无 File exists）→ Err | D5 |
| ohos-cli-device-deploy | send 失败文案不含 hotreloaded | `build/ohos_deploy.rs::tests::staging_error_wording_is_generic` | send 失败 Err 含 `Failed to stage OHOS file` 且不含 `hotreloaded`；`stage_ohos_file_to_sandbox` 签名编译通过 | D5 |
| ohos-cli-device-deploy | 按端口参数化的 bftpd 进程匹配 | `build/ohos_deploy.rs::tests::bftpd_process_matches_parameterized_port` | `ohos_bftpd_process_running_for_port("x bftpd -D -p 9022 -S", 9022) == true`、端口 9021 false；`ohos_bftpd_process_running("bftpd -p 9021") == true`、`("bftpd -p 9022") == false`；`OHOS_BFTPD_PORT == 9021`；源码匹配处无字面量 `"-p 9021"` | D5; `OHOS_BFTPD_PORT` |
| ohos-cli-device-deploy | 空 args 的命令计划保持 6 条 | `build/ohos_deploy.rs::tests::open_plan_without_args_keeps_six_commands` | `args = &[]` → `plan.len() == 6`；最后命令 == `["shell","aa","start","-a","EntryAbility","-b","com.example.app"]`（按既有 device 前缀），不含 `--ps` | D6 |
| ohos-cli-device-deploy | 非空 args 在 aa start 追加 Want 参数 | `build/ohos_deploy.rs::tests::open_plan_appends_want_args_to_aa_start` | `["a","b c"]` → 最后命令末尾 `["--ps","dioxus.args","1:613:622063"]`；`["--flag"]` → `"6:2d2d666c6167"`；仍 6 条 | D6 |
| ohos-cli-device-deploy | Want 参数编码往返与非法输入拒绝 | `build/ohos_deploy.rs::tests::want_args_encoding_roundtrip_and_rejections` | `encode([])==None`；`encode([""])==Some("0:")`；`encode(["a"])==Some("1:61")`；`["--flag","hello world"]` → `"6:2d2d666c616711:68656c6c6f20776f726c64"`；`["--flag","你好"]` 往返相等；`decode("")==Ok(vec![])`；`decode` 对 `"abc"`、`"1"`、`"1:"`、`"1:6"`、`"1:6g"`、`"2:61"`、`"1:61x"`、`"1:ff"`、`":61"`、`"-1:61"` 均 Err | D6 |
| ohos-cli-device-deploy | open 调用链透传 args 切片 | `build/builder.rs::tests::builder_open_wiring_forwards_args` | source 断言 `open` Ohos 分支含 `self.open_ohos(devserver_ip, envs, args.to_vec())`；`open_ohos` 含 `args: Vec<String>` 且 spawn 内以 `&args` 调用 `ohos_open_command_plan(` | D6 |
| ohos-cli-device-deploy | lldb-server 退出摘要字符串 | `build/builder.rs::tests::lldb_server_exit_summary_strings` | `(true, Some(0))` → `"OpenHarmony lldb-server exited cleanly"`；`(false, Some(1))` → `"...exited with status 1"`；`(false, None)` → `"...terminated by signal"` | D8 |
| ohos-cli-device-deploy | 后台监视任务排空 stderr 并报告退出状态 | `build/builder.rs::tests::monitor_lldb_server_reports_exit_and_stderr` | `tokio::process::Command` 启动 `cmd /C "echo boom 1>&2 & exit /b 3"`（Unix `sh -c "echo boom >&2; exit 3"`）→ `success == false`、`summary` 含 `status 3`、`stderr` 含 `boom`；exit 0 → `success == true`、summary `exited cleanly`；`open_debugger` 源码含 `monitor_ohos_lldb_server(` 与 `Stdio::null()` | D8; `builder.rs:1864` |
| ohos-cli-serve-hmr | aarch64 与 x86_64 OHOS 通过门控 | `serve/runner.rs::tests::ohos_hotpatch_triple_gate_accepts_aarch64_and_x86_64` | `validate_hotpatch_support_for_triple(Ohos, aarch64-unknown-linux-ohos, true)` Ok；x86_64 Ok；`ohos_hotpatch_triple_supported` 两者 true；`anchor_instruction_bytes(Aarch64)==Some([0xC0,0x03,0x5F,0xD6])`、`X86_64==Some([0xC3])` | D15; `patch.rs:68-74` |
| ohos-cli-serve-hmr | armv7 与 i686 OHOS 被明确拒绝 | `serve/runner.rs::tests::ohos_hotpatch_triple_gate_rejects_armv7_and_i686` | armv7-unknown-linux-ohos Err 含 `Hot-patching`、`armv7-unknown-linux-ohos`、`aarch64`；i686 同理；`ohos_hotpatch_triple_supported` 两者 false；`anchor_instruction_bytes(Arm)==None`、`I386==None` | D15; `patch.rs:68-74` |
| ohos-cli-serve-hmr | 禁用与非 OHOS 不受架构门控影响 | `serve/runner.rs::tests::hotpatch_triple_gate_disabled_and_non_ohos` | Ohos armv7 `enabled=false` → Ok；Linux bundle + x86_64-unknown-linux-gnu → Ok；`validate_hotpatch_support(Ohos, true)` → Ok；`hotpatch_target_supported` 全 8 格式 true | D15; `runner.rs:34-60` |
| ohos-cli-serve-hmr | serve 与 hotpatch 入口使用 triple 校验 | `serve/runner.rs::tests::hotpatch_entry_points_use_triple_validator` | source 断言 runner.rs 含 `validate_hotpatch_support_for_triple(` 且带 `client.bundle`/`server.bundle` 与 `triple`；`cli/hotpatch.rs` 含 `validate_hotpatch_support_for_triple(request.bundle, &request.triple, true)` | D15 |
| ohos-cli-serve-hmr | 资源处理成功写出输出并返回 true | `build/builder.rs::tests::process_hotreloaded_asset_writes_output_on_success` | temp 源 `hello.txt` 内容 `"abc"` → 返回 true、output 存在且内容 `"abc"` | D7; `builder.rs:1004-1056` |
| ohos-cli-serve-hmr | 资源源缺失返回 false 且无输出 | `build/builder.rs::tests::process_hotreloaded_asset_skips_missing_source` | 源不存在 → 返回 false、output 不存在 | D7 |
| ohos-cli-serve-hmr | 失败资源被跳过不推送也不记入 bundled names | `build/builder.rs::tests::hotreload_push_target_skips_failed_assets` | `hotreload_push_target(Android/Ohos/Web, false) == Skip`；循环源码在 `process_hotreloaded_asset` 后含 `Skip => continue` | D7 |
| ohos-cli-serve-hmr | 成功资源按平台选择推送目标 | `build/builder.rs::tests::hotreload_push_target_selects_platform_on_success` | `(Android,true)==Android`、`(Ohos,true)==Ohos`、`(Web,true)==Local`、`(Linux,true)==Local` | D7 |
| ohos-cli-build-config | CLI 将 OHOS_NDK_HOME 导出为 native root | `build/request.rs::tests::ohos_env_vars_with_merges_flags_and_tool_paths`（更新 4892 行断言） | sdk_root=`/sdk/12`、sdk_native=`/sdk/12/native` → `OHOS_NDK_HOME == Some("/sdk/12/native")` 且 `OHOS_SDK_NATIVE == Some("/sdk/12/native")` | D9; `request.rs:4858-4893` |
| ohos-cli-build-config | 脚本对四个环境变量统一归一化 | `scripts/ohos/build-multiarch.ps1::Invoke-SelfTest`（`-SelfTest`） | fake `<tmp>/sdk/native/llvm/bin`：`OHOS_NDK_HOME=<tmp>/sdk/native` → native；`OHOS_NDK_HOME=<tmp>/sdk` → `<tmp>/sdk/native`；`OHOS_SDK_NATIVE=<tmp>/a/native` + `OHOS_NDK_HOME=<tmp>/b/native` → `<tmp>/a/native`（优先级）；`OHOS_NDK_HOME=bad` + `OHOS_SDK_HOME=<tmp>/sdk` → `<tmp>/sdk/native`；`OHOS_SDK_HOME=bad` + `DEVECO_SDK_HOME=<tmp>/sdk` → `<tmp>/sdk/native`；退出码 0 | D9/D16; `build-multiarch.ps1:108-133` |
| ohos-cli-build-config | 版本常量值与表项一致 | `build/request.rs::tests::ability_version_constants_match_table` | `OHOS_ABILITY_PACKAGE_RELEASE == "1.0.0-beta.11"`、`OHOS_ABILITY_PACKAGE_WEBVIEW_RELEASE == "1.0.0-beta.12"`；表 14 项中 webview 用后者、其余 13 项用前者 | D10; `request.rs:~3995` |
| ohos-cli-build-config | 版本常量与 vendored 清单一致 | `build/request.rs::tests::ohos_ability_package_versions_match_vendored_manifests`（保留） | vendored `oh-package.json5` version 与常量/表一致（无 vendor 目录时 skip，与既有行为一致） | D10 |
| ohos-cli-build-config | dependencies 与 devDependencies 的 workspace 前缀映射到本地 file 路径 | `build/request.rs::tests::workspace_specs_rewritten_for_all_workspace_protocols` | `"@ohos-rs/ability": "workspace:*"` → `"file:../../native_ability"`；`"@ohos-rs/ability-plugin-menu": "workspace:^"` → `"file:../menu"`；`"@ohos-rs/ability-plugin-webview": "workspace:~"` → `"file:../webview"`；`devDependencies["@ohos-rs/ability"] = "workspace:1.0.0"` → `"file:../../native_ability"` | D11; `request.rs:4179` |
| ohos-cli-build-config | 未知 workspace 依赖返回含包名与清单路径的错误 | `build/request.rs::tests::workspace_spec_unknown_dependency_errors` | `"lodash": "workspace:*"` → Err 字符串含 `lodash` 与 `oh-package.json5` | D11 |
| ohos-cli-build-config | 无 workspace 条目字节不变而缺失清单成功、非法 JSON5 报错 | `build/request.rs::tests::workspace_spec_no_workspace_unchanged_missing_ok_invalid_err` | 普通清单（含 `"@ohos-rs/ability": "file:../../native_ability"`）字节不变；不存在路径 Ok；`"{ bad"` → Err 含路径 | D11 |
| ohos-cli-build-config | workspace 改写幂等 | `build/request.rs::tests::workspace_spec_rewrite_is_idempotent` | 首次改写后 `serde_json5::from_str` 成功；二次调用字节相同 | D11 |
| ohos-cli-build-config | 复制前清理目标残留并保留 oh_modules | `build/request.rs::tests::copy_package_dir_cleans_stale_keeps_oh_modules` | dst 预置 `stale.txt`、`old/x`、`oh_modules/keep.txt`；src 含 `a.txt`、`sub/b.txt`、`oh_modules/dep.txt`、`node_modules/n.txt`、`build/b.txt`、`.hvigor/h.txt` → stale/old 不存在；keep.txt 存在；a.txt/sub/b.txt 存在；dep.txt/n.txt/b.txt/h.txt 不存在 | D12; `request.rs:4405` |
| ohos-cli-build-config | vendor 清单递归跳过依赖与构建目录 | `build/request.rs::tests::vendor_manifests_skip_dependency_and_build_dirs` | `vendor/a/oh_modules/x/oh-package.json5`、`node_modules`、`build`、`.hvigor` 下清单不出现在 `collect_ohos_dependency_manifests` 路径列表；修改这些文件不改变 `ohos_dependency_fingerprint`；正常 `vendor/a/oh-package.json5` 仍收集 | D12; `ohos_project.rs:104-139` |
| ohos-cli-build-config | clean_ohos_ohpm_state 仍只清理根与 entry | `build/ohos_project/tests.rs::ohos_install_needed_and_clean_removes_state`（扩展断言） | 根/entry `oh_modules` 与 lockfile 被删除；`vendor/a/oh_modules/keep.txt` 保留 | D12; `ohos_project.rs:151-165` |
| ohos-cli-build-config | 合法 host 通过校验 | `build/ohos_manifest.rs::tests::deep_link_host_accepts_valid` | `example.com`、`*.example.com`、`a-b.example.com`、`localhost`、`127.0.0.1` 全部 Ok | D14 |
| ohos-cli-build-config | 非法 host 被拒绝且错误包含原值 | `build/ohos_manifest.rs::tests::deep_link_host_rejects_invalid` | `-bad.com`、`bad-.com`、`bad..com`、`.example.com`、`example.com.`、`*.`、`*..example.com`、`*.*.example.com`、`a.-b.com`、`Example.com`、`a b.com`、`_x.com` 均 Err 且消息含原 host 与 `[deep_links] hosts` | D14 |
| ohos-cli-build-config | deep link skills 渲染透传 host 与错误 | `build/ohos_manifest.rs::tests::deep_link_skills_render_host_and_error` | `hosts = ["*.example.com"]` → skills 中 host == `"*.example.com"`；`hosts = ["-bad.com"]` → Err 含 `-bad.com` | D14 |
| ohos-ability-bootstrap | 默认仅声明 INTERNET | `build/ohos_manifest.rs::tests::ohos_permissions_default_internet_only` | 空 `PermissionsConfig` + 空 `[ohos] permissions` → `vec!["ohos.permission.INTERNET"]` | D13; `ohos_manifest.rs` |
| ohos-ability-bootstrap | 位置精度映射 | `build/ohos_manifest.rs::tests::ohos_permissions_location_precision` | Fine → `[INTERNET, LOCATION, APPROXIMATELY_LOCATION]`；Coarse → `[INTERNET, APPROXIMATELY_LOCATION]` | D13; `manifest.rs:233-235` |
| ohos-ability-bootstrap | 相机、麦克风、语音、蓝牙、后台定位、生物识别、NFC 与运动映射 | `build/ohos_manifest.rs::tests::ohos_permissions_core_sensors_and_media` | 各字段单独开启 → 追加对应 `ohos.permission.CAMERA`、`MICROPHONE`、`ACCESS_BLUETOOTH`、`LOCATION_IN_BACKGROUND`、`ACCESS_BIOMETRIC`、`NFC_TAG`、`ACTIVITY_MOTION`；microphone+speech → `MICROPHONE` 仅 1 次 | D13; `manifest.rs` 字段名 |
| ohos-ability-bootstrap | 存储读写精度映射 | `build/ohos_manifest.rs::tests::ohos_permissions_storage_precision` | 配置值 `read`/`write`/`read-write`：photos/contacts/calendar/health 各 Read → `READ_*`；Write → `WRITE_*`；`read-write` → 两者且顺序 READ 在前（如 `READ_IMAGEVIDEO`,`WRITE_IMAGEVIDEO`） | D13; `manifest.rs:242-258` |
| ohos-ability-bootstrap | 媒体库与附近 Wi-Fi 映射 | `build/ohos_manifest.rs::tests::ohos_permissions_media_library_and_nearby_wifi` | `media-library` → `ohos.permission.READ_AUDIO`；`nearby-wifi` → `ohos.permission.GET_WIFI_INFO` | D13; `manifest.rs:92,108` |
| ohos-ability-bootstrap | 无 OHOS 对应权限的字段不声明 | `build/ohos_manifest.rs::tests::ohos_permissions_skips_unmapped_fields` | 仅开 notifications/siri/homekit/local-network → 结果仅 `[INTERNET]` | D13 |
| ohos-ability-bootstrap | 显式 OHOS 权限追加并去重 | `build/ohos_manifest.rs::tests::ohos_permissions_appends_and_dedups_explicit` | camera + `[ohos] permissions = ["ohos.permission.CAMERA","ohos.permission.READ_PASTEBOARD"]` → `[INTERNET, CAMERA, READ_PASTEBOARD]`；非法显式名仍 Err | D13 |
| ohos-ability-bootstrap | 渲染的 module.json5 包含映射权限且去重 | `build/ohos_manifest.rs::tests::module_template_renders_mapped_permissions_once` | camera + microphone 渲染 `MODULE_TEMPLATE` → 解析 JSON5 后 `requestPermissions` 名称序列 == `[INTERNET, CAMERA, MICROPHONE]`，每项含 `reason` 与 `usedScene`，无重复 | D13 |
| ohos-ability-bootstrap | 统一权限映射覆盖所有字段（补充） | `config/manifest_mapper.rs::tests::mapper_ohos_permissions_covers_all_fields` | 逐字段构造 `PermissionsConfig`，`ManifestMapper::from_config(...).ohos_permissions` 等于 D13 映射表对应序列（19 字段全遍历） | D13 |
| ohos-cli-scripts | armv7 clang target 使用 arm-linux-ohos | `scripts/ohos/build-multiarch.ps1::Invoke-SelfTest` | 三架构 `CFLAGS_<triple>`/`CXXFLAGS_<triple>`：aarch64 含 `--target=aarch64-linux-ohos`；armv7 含 `--target=arm-linux-ohos` 且不含 `armv7-linux-ohos`；x86_64 含 `--target=x86_64-linux-ohos`；各含 `-D__MUSL__` | D16; `build-multiarch.ps1:135-161` |
| ohos-cli-scripts | SelfTest 覆盖环境归一化与三架构 flags 并通过 | `scripts/ohos/build-multiarch.ps1::Invoke-SelfTest` | `pwsh -File scripts/ohos/build-multiarch.ps1 -SelfTest` 退出码 0 | D16 |
| ohos-cli-scripts | 标准与替代输出布局均可找到 HAP | `scripts/ohos/build-multiarch.ps1::Find-MultiarchHap`（SelfTest 断言） | temp root 下 `target/dx/pkg/release/ohos/entry/build/default/outputs/default/entry-default-unsigned.hap` 找到；`target/dx/pkg/release/ohos/entry/build/default/outputs/entry/entry-default-signed.hap` 找到 | D16; `build-multiarch.ps1:328-347` |
| ohos-cli-scripts | 按 profile 与最新时间选择 HAP | `scripts/ohos/build-multiarch.ps1::Find-MultiarchHap`（SelfTest 断言） | debug 与 release 均存在：`-Release` 返回 release 路径、不带返回 debug；同 profile 两个 unsigned 文件（时间不同）→ 较新者；unsigned 较旧 + signed 较新 → unsigned 胜出（未签名优先）；仅两个 signed → 较新者 | D16 |
| ohos-cli-scripts | 无 HAP 时返回 null | `scripts/ohos/build-multiarch.ps1::Find-MultiarchHap`（SelfTest 断言） | 空 `target/dx` → 返回 `$null` | D16 |
| ohos-cli-scripts | SelfTest 覆盖 HAP 探测场景 | `scripts/ohos/build-multiarch.ps1::Invoke-SelfTest` | 上述探测用例全部通过，退出码 0 | D16 |
| ohos-cli-scripts | 生成三段目标配置且 armv7 目标正确 | `scripts/ohos/gen-cargo-config.ps1::Invoke-SelfTest`（生成到临时文件断言） | OutFile 含 `[target.aarch64-unknown-linux-ohos]`、`[target.armv7-unknown-linux-ohos]`、`[target.x86_64-unknown-linux-ohos]`；每段含 `--target=<sysroot target>` 与 `usr/lib/<sysroot target>`；armv7 含 `--target=arm-linux-ohos` 且全文不含 `armv7-linux-ohos`；Windows linker 指向 `<native>/llvm/bin/clang.exe` 且路径用 `/` | D16 |
| ohos-cli-scripts | 缺省 native root 归一化与无根失败 | `scripts/ohos/gen-cargo-config.ps1::Invoke-SelfTest` | `OHOS_NDK_HOME=<tmp>/sdk/native` 与 `OHOS_SDK_HOME=<tmp>/sdk` 均解析出 `<tmp>/sdk/native`；无有效 root 时退出码非 0 且 OutFile 未创建/未改动 | D16 |
| ohos-cli-scripts | SelfTest 与 gitignore 检查 | `scripts/ohos/gen-cargo-config.ps1::Invoke-SelfTest` | `pwsh -File scripts/ohos/gen-cargo-config.ps1 -SelfTest` 退出码 0；断言仓库根 `.gitignore` 含 `/.cargo/config.toml`；OutFile 中每个 linker/rustflags 路径均以传入 native root 开头且不含 `$RepoRoot`/`D:/xuqiu` 工作区路径 | D16 |
| ohos-hello-example | default 包含 mobile | `examples/ohos/hello-ohos/Cargo.toml`（PowerShell 解析 / `cargo metadata --no-deps`） | `[features].default == ["mobile"]`；`mobile == ["dioxus/mobile"]`；metadata features 中 default 含 `mobile`（非 host UT，覆盖率豁免） | D17 |
| ohos-hello-example | 局部 gitignore 覆盖产物且文件不存在 | `examples/ohos/hello-ohos/.gitignore`（文件断言 / `git check-ignore`） | `.gitignore` 含 `/assets/large-8mb.bin` 与 `/build-ohos.log`；两文件不存在；`git check-ignore -q` 两路径返回 0 | D17 |
| ohos-hello-example | build.rs 仍生成 8MiB 资产 | `examples/ohos/hello-ohos/build.rs`（源码断言） | 含 `8 * 1024 * 1024`、`large-8mb.bin`、`DXOHOS01`；未修改 | D17 |

**不可达/未覆盖分支（覆盖率豁免说明）：**

- `monitor_ohos_lldb_server` 中 `child.wait()` 返回 `Err` 的 OS 级等待失败分支（host 难以
  构造）。
- `serde_json::to_string_pretty` 对 `serde_json::Value` 的序列化失败分支（值总可序列化）。
- `gen-cargo-config.ps1` 的 Unix linker 分支（`<triple>-clang`）在 Windows 主机 SelfTest
  中不可达，仅以文本断言存在；生成器非 Rust 代码不计入 Rust llvm-cov。
- `open_debugger` 的 `spawn()` 失败分支（需 hdc 缺失/权限错误，既有错误传播不变）。
- `ohos_hotpatch_triple_supported` 对非 aarch64/x86_64/arm/i686 架构的 `_ => false` 分支
  （target-lexicon 能否构造 riscv-ohos 因版本而异；若可解析则用 `riscv64gc-unknown-linux-ohos`
  补测，否则列豁免）。
- `ensure_public_app` 中多 `App` 同时存在且混合可见性的组合仅部分用例覆盖；其余组合共享
  同一循环分支。
- 脚本 SelfTest 覆盖的 PowerShell 代码与 `examples/ohos/hello-ohos` 配置不计入 Rust
  host 覆盖率。

## §8 记录项（只记录不修改）

- 报告 §8 归属 p1 的「CLI release 环境变量读取」核实结论见 D18：不修改
  `packages/cli-config/src/lib.rs`；在 `../notes/ohos-setup.md` 记录 debug/release 差异与
  release 独立启动的已知限制。无代码任务。

## 跨 phase 交接

- `dioxus.args`：p1 在 `aa start` 追加 `--ps dioxus.args <hex>`（格式见 D6）；设备侧/桌面侧
  读取 Want 参数并解码（`decode_ohos_want_args` 语义）由 p2（`launch_ohos`/ability 消费）或
  p3（NewWant 解析）在后续 phase 处理。p1 不修改 `packages/desktop/src/launch_ohos.rs`。
- `cli/hotpatch.rs`：仅将第 53 行调用替换为 triple 版校验（同一 crate 内调用点）；不改
  `cli/hotpatch.rs` 其它逻辑。`cli/create.rs` 仅测试断言更新；`packages/cli/Cargo.toml`
  不改（依赖已存在）。二者已在 proposal Impact 声明。
- 权限名/ACL 真机核对、`dioxus.args` 真机验证、`.cargo/config.toml` 本地生成后的多架构
  构建验证记录到 `../notes/manual-tests-ohos.md` 新章节并标注「待真机验证」。

## Task Signals

tags: [ohos, async]
routed_skills: [rust-ohos, rust-async]
