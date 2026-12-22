# ohos-deps-sync-records Specification

## Purpose
TBD - created by archiving change ohos-adaptation-fixes-r3-p3. Update Purpose after archive.

## Requirements

### Requirement: §8 无法判定项仅记录
§8 中归属 p3 的无法判定项 SHALL 在设计文档与手动测试记录中写入核实结论，MUST NOT 修改对应代码行为。

#### Scenario: §8 条目结论记录且不修改代码
- **WHEN** 检查设计文档与 `notes/manual-tests-ohos.md` 第十六章
- **THEN** 八个 §8 条目（无痕/HTTP 认证、native-event controller、create_pdf 回调、RGBA 格式、run_return、composite 缩放、clear_all_browsing_data、ensure_engine）均有结论，且无对应代码改动

### Requirement: pin 与 rwh 文档更新
`patches/upstream/tao-wry-ability.md` SHALL 记录 round3 修复后的 pin 与修复摘要；`patches/upstream/rwh-04-05.md` SHALL 描述 OHOS 编译期拒绝与验证命令。

#### Scenario: pin 与 rwh 文档更新
- **WHEN** 检查两份文档
- **THEN** pin 文档含 round3 pin 段落与验证命令，rwh 文档含「编译期拒绝」说明与 `cargo check` 验证命令

### Requirement: 手动测试记录章节
`notes/manual-tests-ohos.md` SHALL 新增 `## 十六、P3 deps-tauri3（wry/tao/ability）修复（ohos-adaptation-fixes-r3-p3）手动用例` 章节，所有真机项 SHALL 标注「待真机验证」。

#### Scenario: 手动测试章节新增并标注待真机验证
- **WHEN** 检查手动测试文档
- **THEN** 存在第十六章标题，且「待真机验证」标注出现不少于 10 次

### Requirement: companion 仓同步记录
companion 仓 `ljy9812/dioxus-ohos-deps` 的同步步骤与结果 commit SHALL 记录到 `notes/ohos-setup.md`。

#### Scenario: companion 同步与 commit 记录
- **WHEN** 检查 `notes/ohos-setup.md`
- **THEN** 新增段落包含 `dioxus-ohos-deps` 的 40 位 commit hash 与改动文件清单

### Requirement: 覆盖率门控
实现完成后 SHALL 产出增量覆盖率报告：宿主可插桩新增/修改生产行覆盖率不低于 80%，并 SHALL 列明平台不可达文件与分支。

#### Scenario: 覆盖率报告达标并列出不可达分支
- **WHEN** 运行 `cargo llvm-cov` 增量报告并检查
- **THEN** 宿主可插桩增量行覆盖率 ≥80%，报告列明 wry/tao OHOS 模块与设备测试为平台不可达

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
