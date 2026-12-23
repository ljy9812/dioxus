use super::*;

fn test_asset_options() -> manganis::AssetOptions {
    manganis::AssetOptions::builder()
        .with_hash_suffix(false)
        .into_asset_options()
}
/// UT: processing a hotreloaded asset writes the output and reports success.
#[test]
fn process_hotreloaded_asset_writes_output_on_success() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("hello.txt");
    let output = dir.path().join("out").join("hello.txt");
    std::fs::write(&source, b"abc")?;
    let options = test_asset_options();
    assert!(process_hotreloaded_asset(&options, &source, &output, None));
    assert_eq!(std::fs::read(&output)?, b"abc");
    Ok(())
}

/// UT: a missing hotreload source returns false and leaves no output.
#[test]
fn process_hotreloaded_asset_skips_missing_source() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("missing.txt");
    let output = dir.path().join("out").join("missing.txt");
    let options = test_asset_options();
    assert!(!process_hotreloaded_asset(&options, &source, &output, None));
    assert!(!output.exists());
    Ok(())
}

/// UT: failed asset processing is skipped instead of pushing stale files.
#[test]
fn hotreload_push_target_skips_failed_assets() {
    for bundle in [BundleFormat::Android, BundleFormat::Ohos, BundleFormat::Web] {
        assert_eq!(
            hotreload_push_target(bundle, false),
            HotreloadPushTarget::Skip
        );
    }
    let source = include_str!("../builder.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let processed = production.find("process_hotreloaded_asset(").expect("call");
    let skip = production[processed..]
        .find("Skip => continue")
        .expect("skip");
    assert!(skip > 0);
}

/// UT: successfully processed assets select their platform push target.
#[test]
fn hotreload_push_target_selects_platform_on_success() {
    let cases = [
        (BundleFormat::Android, HotreloadPushTarget::Android),
        (BundleFormat::Ohos, HotreloadPushTarget::Ohos),
        (BundleFormat::Web, HotreloadPushTarget::Local),
        (BundleFormat::Linux, HotreloadPushTarget::Local),
    ];
    for (bundle, target) in cases {
        assert_eq!(hotreload_push_target(bundle, true), target);
    }
}

/// UT: lldb-server exit summaries cover clean, status, and signal exits.
#[test]
fn lldb_server_exit_summary_strings() {
    let cases = [
        ((true, Some(0)), "OpenHarmony lldb-server exited cleanly"),
        (
            (false, Some(1)),
            "OpenHarmony lldb-server exited with status 1",
        ),
        (
            (false, None),
            "OpenHarmony lldb-server terminated by signal",
        ),
    ];
    for ((success, code), expected) in cases {
        assert_eq!(lldb_server_exit_summary(success, code), expected);
    }
}

/// UT: the monitor drains stderr and reports the child exit status.
#[tokio::test]
async fn monitor_lldb_server_reports_exit_and_stderr() {
    let (shell, fail_args, ok_args) = if cfg!(windows) {
        (
            "cmd",
            ["/C", "echo boom 1>&2 & exit /b 3"],
            ["/C", "exit /b 0"],
        )
    } else {
        ("sh", ["-c", "echo boom >&2; exit 3"], ["-c", "exit 0"])
    };

    let child = Command::new(shell)
        .args(fail_args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn failing child");
    let exit = monitor_ohos_lldb_server(child).await;
    assert!(!exit.success);
    assert!(exit.summary.contains("status 3"), "{}", exit.summary);
    assert!(exit.stderr.contains("boom"), "{}", exit.stderr);

    let child = Command::new(shell)
        .args(ok_args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn succeeding child");
    let exit = monitor_ohos_lldb_server(child).await;
    assert!(exit.success);
    assert_eq!(exit.summary, "OpenHarmony lldb-server exited cleanly");

    let source = include_str!("../builder.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    let spawn_start = production
        .find("fn spawn_ohos_lldb_server(")
        .expect("spawn_ohos_lldb_server must exist");
    let spawn_body = &production[spawn_start..];
    assert!(
        spawn_body.contains("monitor_ohos_lldb_server("),
        "spawn_ohos_lldb_server must monitor the child"
    );
    assert!(
        spawn_body.contains("log_ohos_lldb_exit("),
        "spawn_ohos_lldb_server must log the exit through log_ohos_lldb_exit"
    );
    let debugger_start = production
        .find("fn open_debugger")
        .expect("open_debugger must exist");
    let debugger = &production[debugger_start..];
    assert!(
        debugger.contains("spawn_ohos_lldb_server(child)") && debugger.contains("Stdio::null()"),
        "open_debugger must spawn the lldb-server via spawn_ohos_lldb_server with null stdio"
    );
}

#[cfg(windows)]
fn fake_hdc(dir: &tempfile::TempDir, fail: bool) -> PathBuf {
    let path = dir.path().join("fake-hdc.cmd");
    let script = if fail {
        "@echo off\r\necho [Fail] install failed 1>&2\r\nexit /b 1\r\n"
    } else {
        "@echo off\r\nexit /b 0\r\n"
    };
    std::fs::write(&path, script).expect("write fake hdc");
    path
}

#[cfg(unix)]
fn fake_hdc(dir: &tempfile::TempDir, fail: bool) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.path().join("fake-hdc");
    let script = if fail {
        "#!/bin/sh\necho '[Fail] install failed' >&2\nexit 1\n"
    } else {
        "#!/bin/sh\nexit 0\n"
    };
    std::fs::write(&path, script).expect("write fake hdc");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("chmod fake hdc");
    path
}

/// UT: open_ohos propagates hdc command failures with label and output.
#[tokio::test]
async fn open_ohos_propagates_hdc_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let failing = fake_hdc(&dir, true);
    let commands = vec![vec![
        "shell".to_string(),
        "aa".to_string(),
        "start".to_string(),
    ]];
    let error = execute_ohos_open_commands_with_cleanup(&failing, &commands, &[])
        .await
        .expect_err("failing hdc command must propagate")
        .to_string();
    assert!(error.contains("hdc shell aa start"), "{error}");
    assert!(error.contains("[Fail] install failed"), "{error}");

    let ok = fake_hdc(&dir, false);
    execute_ohos_open_commands_with_cleanup(&ok, &commands, &[])
        .await
        .expect("successful hdc command must pass");

    let source = include_str!("../builder.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    let open_start = production
        .find("async fn open_ohos")
        .expect("open_ohos must exist");
    let open_end = production[open_start..]
        .find("\n    }\n")
        .map(|offset| open_start + offset)
        .expect("open_ohos must end");
    let open_body = &production[open_start..open_end];
    let stop_call = open_body
        .find("self.stop_ohos_lldb_server().await;")
        .expect("open_ohos must stop a previous lldb-server");
    let hap_path = open_body
        .find("ohos_hap_path()")
        .expect("open_ohos must resolve the HAP path");
    assert!(
        stop_call < hap_path,
        "open_ohos must stop the previous lldb-server before planning launch commands"
    );
    assert!(
        open_body.contains("execute_ohos_open_commands_with_cleanup("),
        "{open_body}"
    );
    assert!(
        !open_body.contains("execute_ohos_open_commands("),
        "{open_body}"
    );
    assert!(open_body.contains("ohos_planned_env_dirs"), "{open_body}");
    assert!(
        open_body.contains("ohos_env_with_override_dirs"),
        "{open_body}"
    );
    assert!(open_body.contains("ohos_open_rollback_plan"), "{open_body}");
    assert!(open_body.contains("&args"), "{open_body}");
    assert!(!open_body.contains("tokio::task::spawn"), "{open_body}");
    assert!(!open_body.contains("self.spawn_handle"), "{open_body}");
}

#[cfg(windows)]
fn logging_fake_hdc(dir: &tempfile::TempDir) -> (PathBuf, PathBuf) {
    let path = dir.path().join("logging-fake-hdc.cmd");
    let log = dir.path().join("hdc.log");
    let script = r#"@echo off
echo %*>>"%~dp0hdc.log"
echo %* | findstr /C:"FAIL" >nul
if not errorlevel 1 (
  echo [Fail] failed 1>&2
  exit /b 1
)
exit /b 0
"#;
    std::fs::write(&path, script.replace('\n', "\r\n")).expect("write logging fake hdc");
    (path, log)
}

#[cfg(unix)]
fn logging_fake_hdc(dir: &tempfile::TempDir) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.path().join("logging-fake-hdc");
    let log = dir.path().join("hdc.log");
    let script = r#"#!/bin/sh
echo "$@" >> "$(dirname "$0")/hdc.log"
case " $* " in
  *" FAIL "*) echo "[Fail] failed" >&2; exit 1 ;;
esac
exit 0
"#;
    std::fs::write(&path, script).expect("write logging fake hdc");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("chmod logging fake hdc");
    (path, log)
}

fn read_hdc_log(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// UT: a missing hdc executable is reported with the failing command label.
#[tokio::test]
async fn execute_ohos_open_commands_spawn_failure_propagates() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("missing-hdc");
    let commands = vec![vec!["shell".to_string(), "aa".to_string()]];
    let rollback = vec![vec!["rport".to_string(), "rm".to_string()]];
    let error = format!(
        "{:#}",
        execute_ohos_open_commands_with_cleanup(&missing, &commands, &rollback)
            .await
            .expect_err("missing hdc must fail")
    );
    assert!(error.contains("Failed to run"), "{error}");
    assert!(error.contains("hdc shell aa"), "{error}");
}

/// UT: lldb-server exit logs route success to debug and failure to warn without panicking.
#[test]
fn log_ohos_lldb_exit_handles_failure() {
    log_ohos_lldb_exit(LldbServerExit {
        success: true,
        summary: "OpenHarmony lldb-server exited with status 0".to_string(),
        stderr: String::new(),
    });
    log_ohos_lldb_exit(LldbServerExit {
        success: false,
        summary: "OpenHarmony lldb-server exited with status 1".to_string(),
        stderr: "boom".to_string(),
    });

    let source = include_str!("../builder.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    let start = production
        .find("fn log_ohos_lldb_exit(")
        .expect("log_ohos_lldb_exit must exist in production source");
    let rest = &production[start..];
    let end = rest
        .find("\n}\n")
        .map(|index| index + 3)
        .unwrap_or(rest.len());
    let body = &rest[..end];
    assert!(body.contains("tracing::debug!"));
    assert!(body.contains("tracing::warn!"));
}

/// UT: a mid-plan failure runs the rollback commands after the failing command.
#[tokio::test]
async fn execute_ohos_open_commands_runs_rollback_on_mid_plan_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (hdc, log) = logging_fake_hdc(&dir);
    let commands = vec![
        vec!["shell".to_string(), "cmd1".to_string()],
        vec!["shell".to_string(), "cmd2".to_string(), "FAIL".to_string()],
        vec!["shell".to_string(), "cmd3".to_string()],
    ];
    let rollback = vec![vec![
        "rport".to_string(),
        "rm".to_string(),
        "tcp:8080".to_string(),
        "tcp:8080".to_string(),
    ]];
    let error = execute_ohos_open_commands_with_cleanup(&hdc, &commands, &rollback)
        .await
        .expect_err("mid-plan failure must propagate");
    let error = format!("{error:#}");
    assert!(error.contains("hdc shell cmd2 FAIL"), "{error}");
    let calls = read_hdc_log(&log);
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(calls[0].contains("cmd1"), "{calls:?}");
    assert!(calls[1].contains("cmd2"), "{calls:?}");
    assert!(calls[2].contains("rport rm tcp:8080 tcp:8080"), "{calls:?}");
}

/// UT: a failure on the first command skips rollback.
#[tokio::test]
async fn execute_ohos_open_commands_skips_rollback_on_first_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (hdc, log) = logging_fake_hdc(&dir);
    let commands = vec![
        vec!["shell".to_string(), "cmd1".to_string(), "FAIL".to_string()],
        vec!["shell".to_string(), "cmd2".to_string()],
    ];
    let rollback = vec![vec!["rport".to_string(), "rm".to_string()]];
    let error = execute_ohos_open_commands_with_cleanup(&hdc, &commands, &rollback)
        .await
        .expect_err("first failure must propagate");
    let error = format!("{error:#}");
    assert!(error.contains("hdc shell cmd1 FAIL"), "{error}");
    let calls = read_hdc_log(&log);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].contains("cmd1"), "{calls:?}");
    assert!(
        !calls.iter().any(|call| call.contains("rport")),
        "{calls:?}"
    );
}

/// UT: rollback failures are merged into the original launch error.
#[tokio::test]
async fn execute_ohos_open_commands_merges_rollback_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (hdc, log) = logging_fake_hdc(&dir);
    let commands = vec![
        vec!["shell".to_string(), "cmd1".to_string()],
        vec!["shell".to_string(), "cmd2".to_string(), "FAIL".to_string()],
    ];
    let rollback = vec![vec![
        "rport".to_string(),
        "rm".to_string(),
        "tcp:8080".to_string(),
        "tcp:8080".to_string(),
        "FAIL".to_string(),
    ]];
    let error = execute_ohos_open_commands_with_cleanup(&hdc, &commands, &rollback)
        .await
        .expect_err("mid-plan failure must propagate");
    let error = format!("{error:#}");
    assert!(error.contains("hdc shell cmd2 FAIL"), "{error}");
    assert!(error.contains("roll back"), "{error}");
    assert!(error.contains("tcp:8080"), "{error}");
    let calls = read_hdc_log(&log);
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(calls[2].contains("rport"), "{calls:?}");
}

/// UT: a fully successful plan never runs rollback commands.
#[tokio::test]
async fn execute_ohos_open_commands_success_runs_no_rollback() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (hdc, log) = logging_fake_hdc(&dir);
    let commands = vec![
        vec!["shell".to_string(), "cmd1".to_string()],
        vec!["shell".to_string(), "cmd2".to_string()],
    ];
    let rollback = vec![vec![
        "rport".to_string(),
        "rm".to_string(),
        "FAIL".to_string(),
    ]];
    execute_ohos_open_commands_with_cleanup(&hdc, &commands, &rollback)
        .await
        .expect("successful plan must pass without rollback");
    let calls = read_hdc_log(&log);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        !calls.iter().any(|call| call.contains("rport")),
        "{calls:?}"
    );
}

/// UT: soft_kill force-stop failures return an error naming the bundle.
#[tokio::test]
async fn soft_kill_returns_error_on_force_stop_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let failing = fake_hdc(&dir, true);
    let error = format!(
        "{:#}",
        force_stop_ohos_app(&failing, None, "com.example.app")
            .await
            .expect_err("failed force-stop must be an error")
    );
    assert!(error.contains("com.example.app"), "{error}");
    assert!(error.contains("[Fail] install failed"), "{error}");

    let ok = fake_hdc(&dir, false);
    force_stop_ohos_app(&ok, Some("SERIAL"), "com.example.app")
        .await
        .expect("successful force-stop must pass");
}

/// UT: hotreload asset push failures propagate instead of being dropped.
#[test]
fn hotreload_asset_push_failure_is_propagated() {
    let error = format!(
        "{:#}",
        ohos_asset_push_outcome(Path::new("a.js"), Err(anyhow::anyhow!("boom")))
            .expect_err("failed asset push must propagate")
    );
    assert!(error.contains("a.js"), "{error}");
    assert!(error.contains("boom"), "{error}");
    ohos_asset_push_outcome(Path::new("a.js"), Ok(PathBuf::from("t")))
        .expect("successful asset push must pass");

    let source = include_str!("../builder.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    assert!(
        production.contains("ohos_asset_push_outcome(&bundled_name, result)?;"),
        "hotreload_bundled_assets must propagate asset push failures"
    );
}

/// UT: open_debugger validates pidof status/stdout instead of parsing stderr.
#[test]
fn open_debugger_checks_pidof_status_and_stdout() {
    let error = ohos_debugger_pid_output("com.example.app", false, "", "pidof boom")
        .expect_err("failed pidof must be an error")
        .to_string();
    assert!(error.contains("pidof boom"), "{error}");
    assert!(error.contains("com.example.app"), "{error}");

    let error = ohos_debugger_pid_output("com.example.app", true, "", "")
        .expect_err("empty stdout must be an error")
        .to_string();
    assert!(error.contains("pidof output is empty"), "{error}");

    assert_eq!(
        ohos_debugger_pid_output("com.example.app", true, "4321\n", "").expect("valid pid output"),
        "4321\n"
    );
    assert!(
        ohos_debugger_pid_output("com.example.app", true, "4321 9999", "").is_ok(),
        "multiple PIDs take the first value"
    );

    let source = include_str!("../builder.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let debugger_start = production
        .find("fn open_debugger")
        .expect("open_debugger must exist");
    let debugger = &production[debugger_start..];
    assert!(debugger.contains("ohos_debugger_pid_output("), "{debugger}");
}

/// UT: open forwards owned args into open_ohos and the command plan.
#[test]
fn builder_open_wiring_forwards_args() {
    let source = include_str!("../builder.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    assert!(
        production.contains("self.open_ohos(devserver_ip, envs, args.to_vec())"),
        "open must forward args.to_vec()"
    );
    let open_start = production
        .find("async fn open_ohos")
        .expect("open_ohos must exist");
    let rest = &production[open_start..];
    let header_end = rest.find("-> Result<()>").expect("open_ohos return type");
    let header = &rest[..header_end];
    assert!(header.contains("args: Vec<String>"), "{header}");
    assert!(
        !rest.contains("tokio::task::spawn"),
        "open_ohos must be synchronous"
    );
    let plan_call = rest
        .find("ohos_open_command_plan(")
        .expect("command plan call");
    let plan_end = rest[plan_call..]
        .find(");")
        .map(|offset| plan_call + offset)
        .unwrap_or(rest.len());
    let plan_args = &rest[plan_call..plan_end];
    assert!(plan_args.contains("&args"), "{plan_args}");
}

/// UT: the pre-install force-stop command targets the bundle on the
/// implicit hdc device (no `-t`).
#[test]
fn ohos_force_stop_args_target_bundle() {
    let args = ohos_force_stop_command(None, "com.example.app");
    assert_eq!(args, vec!["shell", "aa", "force-stop", "com.example.app"]);
    assert!(!args.iter().any(|arg| arg == "-t"));
}

/// UT: OHOS launch success/failure log strings stay stable for scripts.
#[test]
fn ohos_launch_log_messages_are_stable() {
    assert_eq!(
        ohos_launched_log("com.example.app"),
        "OpenHarmony app launched: com.example.app"
    );
    let failed = ohos_launch_failed_log("com.example.app", "boom");
    assert_eq!(
        failed,
        "Failed to launch OpenHarmony app (com.example.app): boom"
    );
    assert!(failed.contains("Failed to launch OpenHarmony app"));
    assert!(failed.contains("boom"));
}

#[cfg(windows)]
fn process_exists(pid: u32) -> bool {
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains(&pid.to_string()))
        .unwrap_or(false)
}

#[cfg(unix)]
fn process_exists(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn spawn_long_running_lldb_child() -> (Child, u32) {
    let (shell, args): (&str, Vec<&str>) = if cfg!(windows) {
        ("cmd", vec!["/C", "ping -n 30 127.0.0.1 >nul"])
    } else {
        ("sh", vec!["-c", "sleep 30"])
    };
    let child = Command::new(shell)
        .args(args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn long-running child");
    let pid = child.id().expect("child pid");
    (child, pid)
}

/// UT: open_debugger resolves the device ABI lldb-server and kills the child on drop.
#[test]
fn open_debugger_uses_lldb_server_resolution_and_kills_child() {
    let source = include_str!("../builder.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    let debugger_start = production
        .find("pub(crate) async fn open_debugger(")
        .expect("open_debugger must exist");
    let ohos_arm_start = debugger_start
        + production[debugger_start..]
            .find("BundleFormat::Ohos => {")
            .expect("OHOS arm must exist");
    let ohos_arm_end = ohos_arm_start
        + production[ohos_arm_start..]
            .find("\n            }\n        };")
            .expect("OHOS arm must end");
    let arm = &production[ohos_arm_start..ohos_arm_end];
    assert!(
        arm.contains("tools.lldb_server(&self.build.triple)?"),
        "{arm}"
    );
    assert!(arm.contains(".kill_on_drop(true)"), "{arm}");
    assert!(!arm.contains(".kill_on_drop(false)"), "{arm}");
    assert!(arm.contains("spawn_ohos_lldb_server(child)"), "{arm}");
    assert!(
        arm.contains("self.ohos_lldb_server = Some(handle)"),
        "{arm}"
    );
    let stop_call = arm
        .find("self.stop_ohos_lldb_server().await;")
        .expect("OHOS arm must stop the previous lldb-server");
    let spawn_call = arm
        .find("spawn_ohos_lldb_server(child)")
        .expect("OHOS arm must spawn the lldb-server");
    assert!(
        stop_call < spawn_call,
        "the previous lldb-server must be stopped before spawning a new one"
    );
}

/// UT: soft_kill stops the OHOS lldb-server after aborting the monitor and before force-stop.
#[test]
fn soft_kill_stops_ohos_lldb_server_before_force_stop() {
    let source = include_str!("../builder.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    let soft_kill_start = production
        .find("pub(crate) async fn soft_kill(")
        .expect("soft_kill must exist");
    let soft_kill_end = production[soft_kill_start..]
        .find("\n    }\n")
        .map(|offset| soft_kill_start + offset)
        .expect("soft_kill must end");
    let body = &production[soft_kill_start..soft_kill_end];
    let abort = body.find("spawn_handle.abort()").expect("abort");
    let stop = body
        .find("self.stop_ohos_lldb_server().await;")
        .expect("stop lldb-server");
    let force_stop = body.find("force_stop_ohos_app(").expect("force stop");
    assert!(
        abort < stop && stop < force_stop,
        "abort={abort} stop={stop} force_stop={force_stop}"
    );
}

/// UT: stopping the handle terminates a long-running child without hanging.
#[tokio::test]
async fn ohos_lldb_server_handle_stops_long_running_child() {
    let (child, pid) = spawn_long_running_lldb_child();
    let handle = spawn_ohos_lldb_server(child);
    tokio::time::timeout(Duration::from_secs(5), handle.stop())
        .await
        .expect("stop must not hang on a long-running child");
    let mut gone = false;
    for _ in 0..50 {
        if !process_exists(pid) {
            gone = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(gone, "child {pid} must be killed after stop");
}

/// UT: stopping a handle whose child already exited completes immediately.
#[tokio::test]
async fn ohos_lldb_server_handle_stop_completes_after_natural_exit() {
    let (shell, args): (&str, Vec<&str>) = if cfg!(windows) {
        ("cmd", vec!["/C", "exit /b 0"])
    } else {
        ("sh", vec!["-c", "exit 0"])
    };
    let child = Command::new(shell)
        .args(args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn exiting child");
    let handle = spawn_ohos_lldb_server(child);
    tokio::time::sleep(Duration::from_millis(200)).await;
    tokio::time::timeout(Duration::from_secs(5), handle.stop())
        .await
        .expect("stop must complete after a natural exit");
}

/// UT: dropping the handle signals the monitor task to stop the child.
#[tokio::test]
async fn ohos_lldb_server_handle_drop_signals_stop() {
    let (child, pid) = spawn_long_running_lldb_child();
    let handle = spawn_ohos_lldb_server(child);
    drop(handle);
    let mut gone = false;
    for _ in 0..50 {
        tokio::task::yield_now().await;
        if !process_exists(pid) {
            gone = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(gone, "dropping the handle must stop the child {pid}");
}
