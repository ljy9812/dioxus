# Spec Delta — ohos-workspace-docs

## ADDED Requirements

### Requirement: r6 状态报告分类与实测回填
`notes/dioxus-ohos-adaptation-status-report.md` SHALL 按 r6 roadmap 澄清决策 7 的分类表更新能力状态（支持/降级/平台限制）并标注负责 phase；SHALL 记录 r6 各 phase 结果、只读审计发现摘要与链接、§3.5.9 Route A 完成状态；§4/§5 的补丁数量、测试计数与覆盖率 MUST 按实测回填（不得保留与 manifest 不一致的旧数字）；未在真机验证的能力 MUST 标注「待真机验证」，MUST NOT 伪造 PASS；`usedScene.when` 取值审核 SHALL 记录为待验项。

#### Scenario: 分类表与 Route A 状态
- **WHEN** 检查状态报告能力分类章节与 §3.5.9
- **THEN** 分类表覆盖 roadmap 澄清决策 7 的能力项并标注支持/降级/平台限制与负责 phase；§3.5.9 标注 Route A 完成（muda 0.19.1 / tray-icon 0.24.0 fork pin、companion 布局、改名 path 依赖）

#### Scenario: 实测数据回填与诚实标注
- **WHEN** 检查状态报告 §4/§5/§6
- **THEN** 补丁数与重生成后 `patches/manifest.json` 一致；测试计数与覆盖率与最终回归实测输出一致；含 r6 change 链接与审计发现链接；`usedScene`/`when` 与真机项标注「待真机验证」

### Requirement: r6 手动测试章节与 setup 更新
`notes/manual-tests-ohos.md` SHALL 沿用中文序号追加 `## 二十一、` r6 真机测试章节，覆盖主窗 hide/close/show、`PRINT`/`WINDOW_TOPMOST` 权限、运行期深链接、Route A 菜单/托盘图标与状态栏、目录多选、MIME 过滤、通知授权、应用图标与 `usedScene.when` 审核，每项结果 SHALL 为实测结果或「待真机验证」。`notes/ohos-setup.md` SHALL 补充 DevEco 内置 SDK 自动探测、`USERPROFILE` 回退、`.meat` opt-in 与 companion `muda/`/`tray-icon/` 说明。

#### Scenario: r6 手动测试章节
- **WHEN** 检查 `notes/manual-tests-ohos.md` 新增的 `## 二十一、` r6 章节
- **THEN** 含上述真机项；无设备时「结果」列为「待真机验证」，不含伪造的 PASS

#### Scenario: setup 文档更新
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 含 DevEco 内置 SDK 自动探测、`USERPROFILE`、`DIOXUS_OHOS_MEAT_SDK_DIR`、`muda/`、`tray-icon/` 与环境变量 `OHOS_SDK_NATIVE`、`DEVECO_HOME`、`DEVECO_STUDIO_HOME`、`DIOXUS_OHOS_ABILITY_SRC`、`DIOXUS_OHOS_BFTPD_PORT`、`DIOXUS_OHOS_DEBUGGER_HOST_PORT`、`DIOXUS_OHOS_BFTPD_TIMEOUT_MS`；不含个人绝对路径或私钥/签名材料

### Requirement: README 与 AGENTS OHOS 段落收口
仓库 `README.md` 与 `AGENTS.md` 的 OHOS 相关段落 SHALL 反映 r6 现状：companion 仓 `ljy9812/dioxus-ohos-deps` 布局与 muda/tray-icon fork pin、改名 path 依赖、OHOS 环境变量（含 `DIOXUS_OHOS_BFTPD_PORT`/`DIOXUS_OHOS_DEBUGGER_HOST_PORT`）、补丁校验命令；两文档 MUST NOT 包含个人绝对路径或引用 `signing/`。

#### Scenario: README/AGENTS OHOS 段落一致
- **WHEN** 检查 `README.md` 与 `AGENTS.md` 的 OHOS 段落
- **THEN** 含 `ljy9812/dioxus-ohos-deps`、`muda_ohos`/`tray_icon_ohos`、`validate-patches.ps1` 与端口环境变量；不含 `D:\`、`C:\Users`、`/home/` 或 `signing/`
