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
