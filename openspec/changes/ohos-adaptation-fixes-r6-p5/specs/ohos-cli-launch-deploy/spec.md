# Spec Delta — ohos-cli-launch-deploy

## MODIFIED Requirements

### Requirement: 端口转发清理使用调试端口常量
`serve/runner.rs::cleanup_ohos_port_forwards` MUST 使用解析后的调试端口（默认 `OHOS_DEBUGGER_HOST_PORT` = 10086，可由 `DIOXUS_OHOS_DEBUGGER_HOST_PORT` 覆盖）构造清理计划，MUST NOT 硬编码 `10086`；清理计划仍包含 `rport rm tcp:<devserver_port> tcp:<devserver_port>` 与 `fport rm tcp:<debugger_port> tcp:<debugger_port>`（带可选设备前缀）。runner SHALL 提供按端口参数化的清理入口供测试注入。

#### Scenario: 清理计划与常量
- **WHEN** 生成清理计划并执行 runner 关闭清理（未设置覆盖环境变量）
- **THEN** 带设备 `SERIAL`、devserver 端口 8080 时两条命令为 `["-t","SERIAL","rport","rm","tcp:8080","tcp:8080"]` 与 `["-t","SERIAL","fport","rm","tcp:10086","tcp:10086"]`；无设备时无 `-t` 前缀；OHOS 清理流程使用解析后的端口值

#### Scenario: 清理计划使用覆盖端口
- **WHEN** 设置 `DIOXUS_OHOS_DEBUGGER_HOST_PORT=10087` 或通过按端口参数化的清理入口传入 10087 执行 runner 关闭清理
- **THEN** `fport rm` 命令使用 `tcp:10087` 而非 `tcp:10086`
