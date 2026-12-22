# Spec Delta: ohos-deps-sync-records

## ADDED Requirements

### Requirement: r4 p3 pin 与修复记录
`patches/upstream/tao-wry-ability.md` SHALL 记录 r4 同步后的 pin（tao `f667d9d3`、wry `2abf093`、openharmony-ability `2a74f81d`）、#54 由上游解决、p3 的 #16/#17/#18/#25 修复摘要与验证命令及实测结果。

#### Scenario: pin 文档含 r4 记录
- **WHEN** 检查 `patches/upstream/tao-wry-ability.md`
- **THEN** 含三个 8 位 pin、#54 已解决说明、#16/#17/#18/#25 修复摘要与验证命令

### Requirement: r4 p3 手动测试章节
`notes/manual-tests-ohos.md` SHALL 新增 `## 十九、P3 deps-tauri3 剩余修复与示例（ohos-adaptation-fixes-r4-p3）手动用例` 章节，记录 #54 已解决、§6 核实结论、#56 真机验证计划与 p3 真机项；所有真机项 SHALL 标注「待真机验证」。

#### Scenario: 第十九章记录核实结论
- **WHEN** 检查 `notes/manual-tests-ohos.md`
- **THEN** 存在第十九章标题，含 #54 已解决、§6 结论、#56 计划，且「待真机验证」出现不少于 5 次

### Requirement: r4 p3 companion 同步记录
companion 仓 `ljy9812/dioxus-ohos-deps` 的 r4 p3 同步结果 SHALL 记录到 `notes/ohos-setup.md`，包含 40 位 commit hash、改动文件清单与新 pin；同步后 companion 仓 `tao/`、`wry/`、`openharmony-ability/` SHALL 与本地 `deps-tauri3` 改动文件内容一致。

#### Scenario: companion 同步与 commit 记录
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 新增段落含 `dioxus-ohos-deps` 的 40 位 commit hash、改动文件清单与三个 pin

#### Scenario: companion 内容一致
- **WHEN** 对比 companion 仓与本地 `deps-tauri3` 的改动文件
- **THEN** 内容一致，且无本地构建产物（`Cargo.lock`、`.botgate-gate/`）被推送
