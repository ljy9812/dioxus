# Spec Delta

## ADDED Requirements

### Requirement: OHOS_NDK_HOME 导出语义与脚本一致
CLI 为 OHOS 构建导出的环境变量 SHALL 将 `OHOS_NDK_HOME` 与 `OHOS_SDK_NATIVE` 均设为 native root；多架构脚本 SHALL 按 `OHOS_SDK_NATIVE`、`OHOS_NDK_HOME`、`OHOS_SDK_HOME`、`DEVECO_SDK_HOME` 顺序对每个变量值归一化（接受 native root 本身、`<root>/native`、`<root>/default/openharmony/native`，以 `llvm/bin` 存在为准），无效值继续回退，全部无效后执行既有 autodetect。

#### Scenario: CLI 将 OHOS_NDK_HOME 导出为 native root
- **WHEN** 以 sdk root `/sdk/12` 与 native root `/sdk/12/native` 生成 OHOS 构建环境变量
- **THEN** `OHOS_NDK_HOME` 为 `/sdk/12/native`，`OHOS_SDK_NATIVE` 为 `/sdk/12/native`

#### Scenario: 脚本对四个环境变量统一归一化
- **WHEN** 多架构脚本在以下环境组合下解析 native root：仅 `OHOS_NDK_HOME` 为 `<tmp>/sdk/native` 或 `<tmp>/sdk`（其下含 `native/llvm/bin`）；`OHOS_SDK_NATIVE=<tmp>/a/native` 且 `OHOS_NDK_HOME=<tmp>/b/native`；无效 `OHOS_NDK_HOME` 且 `OHOS_SDK_HOME=<tmp>/sdk`；无效 `OHOS_SDK_HOME` 且 `DEVECO_SDK_HOME=<tmp>/sdk`
- **THEN** 解析结果依次为 `<tmp>/sdk/native`、`<tmp>/sdk/native`、`<tmp>/a/native`（SDK_NATIVE 优先）、`<tmp>/sdk/native`（回退 SDK_HOME）、`<tmp>/sdk/native`（回退 DEVECO_SDK_HOME）

### Requirement: 能力包版本常量与 vendored 清单一致
能力包版本 SHALL 由集中常量定义：通用发布版本为 `1.0.0-beta.11`，`plugins/webview` 为 `1.0.0-beta.12`；能力包表 SHALL 引用这些常量；常量值 SHALL 与 vendored 包的 `oh-package.json5` 版本一致。

#### Scenario: 版本常量值与表项一致
- **WHEN** 读取能力包版本常量与 14 项能力包表
- **THEN** 通用常量为 `1.0.0-beta.11`，webview 常量为 `1.0.0-beta.12`，表中 webview 项使用 webview 常量，其余 13 项使用通用常量

#### Scenario: 版本常量与 vendored 清单一致
- **WHEN** 存在 vendored 能力包清单时比较其 `version` 与对应常量
- **THEN** 每个 vendored 清单版本与对应常量相等（无 vendored 目录时该检查跳过）

### Requirement: OHOS workspace 依赖改写覆盖所有 workspace: 协议
改写 `oh-package.json5` 时 SHALL 结构化解析 JSON5，对 `dependencies` 与 `devDependencies` 中值以 `workspace:` 开头的条目统一改写：`@ohos-rs/ability` 映射为 `file:../../native_ability`，`@ohos-rs/ability-plugin-<name>` 映射为 `file:../<name>`；未知包名 SHALL 返回包含包名与清单路径的错误；无 `workspace:` 条目时 SHALL 不重写文件（字节不变）；清单缺失 SHALL 视为成功；非法 JSON5 SHALL 返回错误；改写结果 SHALL 为合法 JSON（pretty 加换行）且再次执行保持字节不变。

#### Scenario: dependencies 与 devDependencies 的 workspace 前缀映射到本地 file 路径
- **WHEN** 清单的 `dependencies` 含 `@ohos-rs/ability: "workspace:*"`、`@ohos-rs/ability-plugin-menu: "workspace:^"`、`@ohos-rs/ability-plugin-webview: "workspace:~"`，且 `devDependencies` 含 `@ohos-rs/ability: "workspace:1.0.0"`
- **THEN** 对应值分别改写为 `file:../../native_ability`、`file:../menu`、`file:../webview`、`file:../../native_ability`

#### Scenario: 未知 workspace 依赖返回含包名与清单路径的错误
- **WHEN** 清单含 `"lodash": "workspace:*"`
- **THEN** 返回错误，消息包含 `lodash` 与清单文件名 `oh-package.json5`

#### Scenario: 无 workspace 条目字节不变而缺失清单成功、非法 JSON5 报错
- **WHEN** 清单只含普通 `file:` 依赖，或清单文件不存在，或清单内容为非法 JSON5 `{ bad`
- **THEN** 普通清单字节不变并成功；缺失清单成功；非法 JSON5 返回包含清单路径的错误

#### Scenario: workspace 改写幂等
- **WHEN** 对含 `workspace:` 依赖的清单连续执行两次改写
- **THEN** 首次输出可被解析为 JSON 且包含本地 file 路径，第二次输出与首次字节相同

### Requirement: 复制包目录清理目标残留且与 vendor 清单范围一致
复制 vendored 包到目标目录前 SHALL 清理目标目录中除 `oh_modules` 之外的全部文件与子目录，复制时 SHALL 跳过 `oh_modules`、`node_modules`、`build`、`.hvigor`；vendor 清单收集 SHALL 递归时跳过同名四类目录；OHPM 状态清理 SHALL 保持只清理根目录与 entry 目录的 `oh_modules` 与 lockfile，不清理 vendor 内 `oh_modules`。

#### Scenario: 复制前清理目标残留并保留 oh_modules
- **WHEN** 目标目录预置 `stale.txt`、`old/`、`oh_modules/keep.txt`，源目录含 `a.txt`、`sub/b.txt`、`oh_modules/dep.txt`、`node_modules/n.txt`、`build/b.txt`、`.hvigor/h.txt`
- **THEN** 复制后 `stale.txt` 与 `old/` 不存在，`oh_modules/keep.txt`、`a.txt`、`sub/b.txt` 存在，`oh_modules/dep.txt`、`node_modules/n.txt`、`build/b.txt`、`.hvigor/h.txt` 不存在

#### Scenario: vendor 清单递归跳过依赖与构建目录
- **WHEN** `vendor/a/` 下存在正常 `oh-package.json5`，并在 `oh_modules/x/`、`node_modules/y/`、`build/z/`、`.hvigor/w/` 下存在 `oh-package.json5`
- **THEN** 依赖清单集合仅包含正常 `vendor/a/oh-package.json5`；修改被跳过目录中的清单不改变依赖指纹

#### Scenario: clean_ohos_ohpm_state 仍只清理根与 entry
- **WHEN** 存在根与 entry 的 `oh_modules`、lockfile 及 `vendor/a/oh_modules/keep.txt`
- **THEN** 根与 entry 的 `oh_modules` 与 lockfile 被删除，`vendor/a/oh_modules/keep.txt` 保留

### Requirement: OHOS DeepLink host 标签校验
DeepLink host 校验 SHALL 允许可选的单个 `*.` 前缀；去除前缀后 host 必须非空、不以 `.` 开头或结尾、按 `.` 分割的每个标签非空且首尾字符不为 `-`、所有字符仅为 ASCII 小写字母、数字或 `-`；非法 host SHALL 返回包含原 host 值与 `[deep_links] hosts` 的错误；合法 host 渲染到 deep link skills 时 SHALL 保留原值。

#### Scenario: 合法 host 通过校验
- **WHEN** 校验 `example.com`、`*.example.com`、`a-b.example.com`、`localhost`、`127.0.0.1`
- **THEN** 全部通过

#### Scenario: 非法 host 被拒绝且错误包含原值
- **WHEN** 校验 `-bad.com`、`bad-.com`、`bad..com`、`.example.com`、`example.com.`、`*.`、`*..example.com`、`*.*.example.com`、`a.-b.com`、`Example.com`、`a b.com`、`_x.com`
- **THEN** 全部返回错误，消息包含对应原 host 与 `[deep_links] hosts`

#### Scenario: deep link skills 渲染透传 host 与错误
- **WHEN** 配置 `hosts = ["*.example.com"]` 生成 deep link skills，或配置 `hosts = ["-bad.com"]`
- **THEN** 前者渲染结果的 host 为 `*.example.com`；后者返回包含 `-bad.com` 的错误
