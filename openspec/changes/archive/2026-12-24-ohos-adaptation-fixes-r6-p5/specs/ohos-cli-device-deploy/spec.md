# Spec Delta — ohos-cli-device-deploy

## MODIFIED Requirements

### Requirement: bftpd 进程匹配使用端口常量
bftpd 进程检测 SHALL 使用解析后的 bftpd 端口（默认 `OHOS_BFTPD_PORT` = 9021，可由 `DIOXUS_OHOS_BFTPD_PORT` 覆盖）构造匹配串 `-p <port>`，不得在进程匹配处硬编码该字面量；SHALL 提供按端口参数化的匹配行为供测试。

#### Scenario: 按端口参数化的 bftpd 进程匹配
- **WHEN** 进程输出为 `x bftpd -D -p 9022 -S` 且端口参数为 9022，或进程输出含 `bftpd` 与 `-p 9021`
- **THEN** 前者匹配为 true、端口 9021 时为 false；`ohos_bftpd_process_running` 默认对 `-p 9021` 输出为 true、对 `-p 9022` 输出为 false；`OHOS_BFTPD_PORT` 等于 9021

## ADDED Requirements

### Requirement: OHOS 部署端口环境变量覆盖与校验
OHOS 部署 SHALL 支持 `DIOXUS_OHOS_BFTPD_PORT`（默认 9021）与 `DIOXUS_OHOS_DEBUGGER_HOST_PORT`（默认 10086）；取值为 1..=65535 的十进制整数时 SHALL 采用，缺失、空白或非法（0、非数字、越界）时 SHALL 记录警告并回退默认值。bftpd 轮询配置 SHALL 携带解析后的 bftpd 端口；`ensure_ohos_bftpd` 的进程匹配与启动命令（`/system/bin/bftpd -D -p <port>`）、暂存文件拷贝（`copy_ohos_staged_file_to_sandbox`）与沙箱目录创建（`ensure_ohos_sandbox_dir`）中的 `ftpget -p <port>` SHALL 使用该端口；调试器 attach 计划与端口清理计划 SHALL 使用解析后的调试端口；`ohos_open_command_plan` 的 devserver 端口参数保持既有语义。

#### Scenario: 有效端口覆盖贯通 bftpd 与 ftpget
- **WHEN** 设置 `DIOXUS_OHOS_BFTPD_PORT=9123` 与 `DIOXUS_OHOS_DEBUGGER_HOST_PORT=10087`
- **THEN** bftpd 轮询配置端口为 9123；bftpd 进程匹配与启动命令使用 `-p 9123`；暂存文件拷贝与沙箱目录创建的 `ftpget` 使用 `-p 9123`；调试器 attach 计划与端口清理计划使用 10087

#### Scenario: 非法端口告警回退
- **WHEN** 设置 `DIOXUS_OHOS_BFTPD_PORT=0`、`abc` 或 `70000`
- **THEN** 记录包含环境变量名与默认值的警告，解析结果回退为 9021
