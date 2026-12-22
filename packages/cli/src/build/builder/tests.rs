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

    let source = include_str!("../builder.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let debugger_start = production
        .find("fn open_debugger")
        .expect("open_debugger must exist");
    let debugger = &production[debugger_start..];
    assert!(
        debugger.contains("monitor_ohos_lldb_server(") && debugger.contains("Stdio::null()"),
        "open_debugger must spawn the monitor with null stdio"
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
    let error = execute_ohos_open_commands(&failing, &commands)
        .await
        .expect_err("failing hdc command must propagate")
        .to_string();
    assert!(error.contains("hdc shell aa start"), "{error}");
    assert!(error.contains("[Fail] install failed"), "{error}");

    let ok = fake_hdc(&dir, false);
    execute_ohos_open_commands(&ok, &commands)
        .await
        .expect("successful hdc command must pass");

    let source = include_str!("../builder.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let open_start = production
        .find("async fn open_ohos")
        .expect("open_ohos must exist");
    let open_end = production[open_start..]
        .find("\n    }\n")
        .map(|offset| open_start + offset)
        .unwrap_or(production.len());
    let open_body = &production[open_start..open_end];
    assert!(
        open_body.contains("execute_ohos_open_commands("),
        "{open_body}"
    );
    assert!(open_body.contains("&args"), "{open_body}");
    assert!(!open_body.contains("tokio::task::spawn"), "{open_body}");
    assert!(!open_body.contains("self.spawn_handle"), "{open_body}");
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
