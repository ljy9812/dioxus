//! Host-testable OpenHarmony device deployment helpers.
//!
//! The builder drives `hdc` for launching, hotreload asset pushes and debugger
//! attachment. Command construction and output validation live here so they can
//! be unit tested without a device.

use crate::Result;
use anyhow::{bail, Context};
use std::path::{Path, PathBuf};

use super::ohos::ohos_hdc_target_args;

/// Absolute sandbox path where a staged hot-patch artifact is stored on device.
// Consumed by the OHOS hot-patch staging path (builder/serve).
#[allow(dead_code)]
pub(crate) fn ohos_staged_patch_target(name: &str) -> String {
    format!("/data/storage/el2/base/files/dx/{name}")
}

/// Arguments for stopping an OpenHarmony application.
pub(crate) fn ohos_force_stop_args(application_id: &str) -> Vec<String> {
    vec![
        "shell".to_string(),
        "aa".to_string(),
        "force-stop".to_string(),
        application_id.to_string(),
    ]
}

/// Full `hdc` argument list for force-stopping an OpenHarmony application,
/// including the target device selector when `device` is set.
pub(crate) fn ohos_force_stop_command(device: Option<&str>, application_id: &str) -> Vec<String> {
    let mut args = ohos_hdc_target_args(device);
    args.extend(ohos_force_stop_args(application_id));
    args
}

/// Ensure an `hdc` invocation succeeded, including its output in the error.
pub(crate) fn ensure_hdc_success(
    tool_label: &str,
    status_success: bool,
    stdout: &str,
    stderr: &str,
) -> Result<()> {
    if !status_success {
        bail!("Failed to run {tool_label}: {stdout}{stderr}");
    }
    Ok(())
}

/// Check whether `ps -ef` output contains a `bftpd` process listening on port 9021.
pub(crate) fn ohos_bftpd_process_running(ps_output: &str) -> bool {
    ps_output
        .split(['\n', '\r'])
        .any(|line| line.contains("bftpd") && line.contains("-p 9021"))
}

/// `ps -ef` failed when the command failed or reported an error marker.
pub(crate) fn ohos_ps_output_is_error(status_success: bool, output: &str) -> bool {
    !status_success || output.contains("[Fail]") || output.contains("error:")
}

/// Whether any post-start process sample confirmed `bftpd` is running.
pub(crate) fn ohos_bftpd_start_confirmed(samples: &[bool]) -> bool {
    samples.iter().any(|sample| *sample)
}

/// Write the devserver environment file into the local session cache directory.
pub(crate) fn write_ohos_env_file(
    session_cache: &Path,
    envs: &[(String, String)],
) -> Result<PathBuf> {
    let env_path = session_cache.join(".env");
    std::fs::create_dir_all(session_cache).with_context(|| {
        format!(
            "failed to create OpenHarmony session cache for {}",
            env_path.display()
        )
    })?;
    let contents = envs
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&env_path, contents).with_context(|| {
        format!(
            "failed to write OpenHarmony env file {}",
            env_path.display()
        )
    })?;
    Ok(env_path)
}

/// Log a failed hotreload push and exclude the asset from the returned list.
pub(crate) fn ohos_asset_push_outcome(
    bundled_name: &Path,
    result: Result<PathBuf>,
) -> Option<PathBuf> {
    match result {
        Ok(path) => Some(path),
        Err(err) => {
            tracing::error!(
                asset = %bundled_name.display(),
                error = %err,
                "failed to push hotreload asset to OpenHarmony device"
            );
            None
        }
    }
}

/// Build the ordered list of `hdc` commands used to launch an OpenHarmony app.
pub(crate) fn ohos_open_command_plan(
    device: Option<&str>,
    application_id: &str,
    port: u16,
    hap_path: &Path,
    env_file: &Path,
    remote_cache: &Path,
) -> Vec<Vec<String>> {
    let prefix = ohos_hdc_target_args(device);
    let command = |parts: &[String]| {
        let mut args = prefix.clone();
        args.extend(parts.iter().cloned());
        args
    };

    vec![
        command(&[
            "rport".to_string(),
            format!("tcp:{port}"),
            format!("tcp:{port}"),
        ]),
        command(&[
            "shell".to_string(),
            "mkdir".to_string(),
            "-p".to_string(),
            remote_cache.display().to_string(),
        ]),
        command(&[
            "file".to_string(),
            "send".to_string(),
            env_file.display().to_string(),
            remote_cache.join(".env").display().to_string(),
        ]),
        command(&ohos_force_stop_args(application_id)),
        command(&[
            "install".to_string(),
            "-r".to_string(),
            hap_path.display().to_string(),
        ]),
        command(&[
            "shell".to_string(),
            "aa".to_string(),
            "start".to_string(),
            "-a".to_string(),
            "EntryAbility".to_string(),
            "-b".to_string(),
            application_id.to_string(),
        ]),
    ]
}

/// Parsed plan for attaching a host debugger to an OpenHarmony application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OhosDebuggerPlan {
    pub(crate) setup_commands: Vec<Vec<String>>,
    pub(crate) server_command: Vec<String>,
    pub(crate) attach_url: String,
}

/// Parse the output of `hdc shell pidof <bundle>`.
pub(crate) fn parse_ohos_pidof_output(output: &str) -> Result<u32> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        bail!("pidof output is empty; the application is not running");
    }
    let mut tokens = trimmed.split_whitespace();
    let first = tokens
        .next()
        .context("pidof output is empty; the application is not running")?;
    if tokens.next().is_some() {
        bail!("pidof output contains multiple values: {output:?}");
    }
    first
        .parse::<u32>()
        .with_context(|| format!("pidof output is not a decimal PID: {first:?}"))
}

/// Build the `hdc` commands and CodeLLDB URL for attaching to an OHOS app.
pub(crate) fn ohos_debugger_attach_plan(
    url_scheme: &str,
    device: Option<&str>,
    pid: u32,
    lldb_server: &Path,
    host_port: u16,
) -> OhosDebuggerPlan {
    let prefix = ohos_hdc_target_args(device);
    let command = |parts: &[String]| {
        let mut args = prefix.clone();
        args.extend(parts.iter().cloned());
        args
    };

    let setup_commands = vec![
        command(&[
            "file".to_string(),
            "send".to_string(),
            lldb_server.display().to_string(),
            "/data/local/tmp/dx/lldb-server".to_string(),
        ]),
        command(&[
            "shell".to_string(),
            "chmod".to_string(),
            "755".to_string(),
            "/data/local/tmp/dx/lldb-server".to_string(),
        ]),
        command(&[
            "fport".to_string(),
            format!("tcp:{host_port}"),
            format!("tcp:{host_port}"),
        ]),
    ];

    let server_command = command(&[
        "shell".to_string(),
        format!(
            "cd /data/local/tmp/dx && ./lldb-server platform --server --listen '*:{host_port}'"
        ),
    ]);

    let attach_url = format!(
        "{url_scheme}://vadimcn.vscode-lldb/launch/config?{{'name':'Attach to OpenHarmony','type':'lldb','request':'attach','pid':'{pid}','processCreateCommands':['platform select remote-linux','platform connect connect://localhost:{host_port}','settings set target.inherit-env false','settings set target.inline-breakpoint-strategy always','attach --pid {pid}','continue']}}"
    );

    OhosDebuggerPlan {
        setup_commands,
        server_command,
        attach_url,
    }
}

/// Validate the running app PID and `lldb-server` availability, then build the
/// debugger attach plan or return a directive error.
pub(crate) fn ohos_debugger_attach_plan_or_err(
    url_scheme: &str,
    device: Option<&str>,
    bundle_id: &str,
    pid_output: &str,
    lldb_server: Option<&Path>,
    lldb_server_expected: &Path,
    host_port: u16,
) -> Result<OhosDebuggerPlan> {
    let pid = parse_ohos_pidof_output(pid_output).with_context(|| {
        format!(
            "cannot attach OpenHarmony debugger: application {bundle_id} is not running (pidof output: {pid_output:?})"
        )
    })?;
    let lldb_server = lldb_server.ok_or_else(|| {
        anyhow::anyhow!(
            "OpenHarmony debugger attach requires lldb-server at {}; install the OpenHarmony SDK native toolchain or set OHOS_SDK_HOME",
            lldb_server_expected.display()
        )
    })?;
    Ok(ohos_debugger_attach_plan(
        url_scheme,
        device,
        pid,
        lldb_server,
        host_port,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// UT: force-stop injects the device serial when one is supplied.
    #[test]
    fn ohos_force_stop_command_uses_device_serial() {
        assert_eq!(
            ohos_force_stop_command(Some("SERIAL"), "com.example.app"),
            vec![
                "-t",
                "SERIAL",
                "shell",
                "aa",
                "force-stop",
                "com.example.app"
            ]
        );
        assert_eq!(
            ohos_force_stop_args("com.example.app"),
            vec!["shell", "aa", "force-stop", "com.example.app"]
        );
    }

    /// UT: force-stop omits the target selector without a device.
    #[test]
    fn ohos_force_stop_command_without_device_omits_t() {
        assert_eq!(
            ohos_force_stop_command(None, "com.example.app"),
            vec!["shell", "aa", "force-stop", "com.example.app"]
        );
    }

    /// UT: bftpd is detected only when one line has both markers.
    #[test]
    fn bftpd_process_detected_in_ps_output() {
        assert!(ohos_bftpd_process_running(
            "root 1 ... /system/bin/bftpd -D -p 9021 -S\n"
        ));
        assert!(!ohos_bftpd_process_running(
            "root 2 ... /system/bin/bftpd -D\n"
        ));
        assert!(!ohos_bftpd_process_running("bftpd\n9021\n"));
    }

    /// UT: ps failures and error markers are reported as errors.
    #[test]
    fn ohos_ps_failure_reported_as_error() {
        assert!(ohos_ps_output_is_error(false, ""));
        assert!(ohos_ps_output_is_error(true, "[Fail] error"));
        assert!(ohos_ps_output_is_error(true, "error: x"));
        assert!(!ohos_ps_output_is_error(true, "ok"));

        let error = ensure_hdc_success("hdc shell ps -ef", false, "out", "err")
            .expect_err("failed command must be an error")
            .to_string();
        assert!(error.contains("hdc shell ps -ef"), "{error}");
        assert!(error.contains("out"), "{error}");
        assert!(error.contains("err"), "{error}");
        ensure_hdc_success("hdc shell ps -ef", true, "out", "").expect("success is ok");
    }

    /// UT: bftpd start needs at least one positive process sample.
    #[test]
    fn ohos_bftpd_start_requires_confirmation() {
        assert!(!ohos_bftpd_start_confirmed(&[false, false, false]));
        assert!(ohos_bftpd_start_confirmed(&[false, true]));
        assert!(!ohos_bftpd_start_confirmed(&[]));
    }

    /// UT: rport failures include the command label and output.
    #[test]
    fn ensure_hdc_success_reports_rport_failure() {
        let error = ensure_hdc_success("hdc rport tcp:8080 tcp:8080", false, "o", "e")
            .expect_err("failed rport must be an error")
            .to_string();
        assert!(error.contains("8080"), "{error}");
        assert!(error.contains("e"), "{error}");
        ensure_hdc_success("hdc rport tcp:8080 tcp:8080", true, "o", "").expect("success is ok");
    }

    /// UT: env file failures mention the `.env` path; success writes KEY=VALUE lines.
    #[test]
    fn write_ohos_env_file_reports_error() {
        let dir = TempDir::new().expect("tempdir");
        let blocker = dir.path().join("file");
        std::fs::write(&blocker, b"x").expect("write blocker");
        let error = write_ohos_env_file(&blocker, &[("KEY".to_string(), "VALUE".to_string())])
            .expect_err("existing file as session cache must fail")
            .to_string();
        let expected_path = blocker.join(".env").display().to_string();
        assert!(error.contains(&expected_path), "{error}");
        assert!(error.contains(".env"), "{error}");

        let cache = dir.path().join("cache");
        let env_file = write_ohos_env_file(
            &cache,
            &[
                ("KEY".to_string(), "VALUE".to_string()),
                ("B".to_string(), "2".to_string()),
            ],
        )
        .expect("write env");
        assert_eq!(env_file, cache.join(".env"));
        assert_eq!(
            std::fs::read_to_string(&env_file).expect("read env"),
            "KEY=VALUE\nB=2"
        );
    }

    /// UT: failed pushes are logged and excluded from hotreload results.
    #[test]
    fn ohos_asset_push_outcome_excludes_failed_asset() {
        assert_eq!(
            ohos_asset_push_outcome(Path::new("a.js"), Err(anyhow::anyhow!("x"))),
            None
        );
        assert_eq!(
            ohos_asset_push_outcome(Path::new("a.js"), Ok(PathBuf::from("t"))),
            Some(PathBuf::from("t"))
        );
    }

    /// UT: every planned launch command carries the device selector in order.
    #[test]
    fn ohos_open_plan_uses_device_serial_for_all_hdc_calls() {
        let commands = ohos_open_command_plan(
            Some("SERIAL"),
            "com.example.app",
            8080,
            Path::new("/tmp/entry-default-signed.hap"),
            Path::new("/tmp/.env"),
            Path::new("/data/local/tmp/dx"),
        );
        assert_eq!(commands.len(), 6);
        for command in &commands {
            assert_eq!(command.first().map(String::as_str), Some("-t"));
            assert_eq!(command.get(1).map(String::as_str), Some("SERIAL"));
        }
        let strings = commands
            .iter()
            .map(|command| command.join(" ").replace('\\', "/"))
            .collect::<Vec<_>>();
        assert!(
            strings[0].contains("rport tcp:8080 tcp:8080"),
            "{strings:?}"
        );
        assert!(
            strings[1].contains("shell mkdir -p /data/local/tmp/dx"),
            "{strings:?}"
        );
        assert!(
            strings[2].contains("file send /tmp/.env /data/local/tmp/dx/.env"),
            "{strings:?}"
        );
        assert!(
            strings[3].contains("force-stop com.example.app"),
            "{strings:?}"
        );
        assert!(
            strings[4].contains("install -r /tmp/entry-default-signed.hap"),
            "{strings:?}"
        );
        assert!(
            strings[5].contains("aa start -a EntryAbility -b com.example.app"),
            "{strings:?}"
        );

        let implicit = ohos_open_command_plan(
            None,
            "com.example.app",
            8080,
            Path::new("/tmp/app.hap"),
            Path::new("/tmp/.env"),
            Path::new("/data/local/tmp/dx"),
        );
        assert!(implicit
            .iter()
            .all(|command| command.first().map(String::as_str) != Some("-t")));
    }

    /// UT: missing lldb-server produces an explicit error naming the expected path.
    #[test]
    fn ohos_debugger_plan_errors_without_lldb_server() {
        let expected = Path::new("/sdk/native/llvm/bin/lldb-server");
        let error = ohos_debugger_attach_plan_or_err(
            "vscode",
            None,
            "com.example.app",
            "4321",
            None,
            expected,
            10086,
        )
        .expect_err("missing lldb-server must fail")
        .to_string();
        assert!(error.contains("lldb-server"), "{error}");
        assert!(
            error.contains("/sdk/native/llvm/bin/lldb-server"),
            "{error}"
        );
    }

    /// UT: a valid pid and lldb-server produce the attach plan without errors.
    #[test]
    fn ohos_debugger_attach_plan_or_err_returns_plan_on_success() {
        let server = Path::new("/sdk/native/llvm/bin/lldb-server");
        let plan = ohos_debugger_attach_plan_or_err(
            "vscode",
            Some("SERIAL"),
            "com.example.app",
            "4321\n",
            Some(server),
            server,
            10086,
        )
        .expect("valid debugger inputs must produce a plan");
        assert!(plan.attach_url.contains("'pid':'4321'"));
        assert!(plan
            .attach_url
            .contains("platform connect connect://localhost:10086"));
        for command in &plan.setup_commands {
            assert_eq!(&command[..2], ["-t", "SERIAL"]);
        }
    }

    /// UT: pidof output must be a single decimal PID; errors name the bundle.
    #[test]
    fn ohos_debugger_plan_rejects_missing_pid() {
        assert!(parse_ohos_pidof_output("").is_err());
        assert!(parse_ohos_pidof_output("1 2").is_err());
        assert!(parse_ohos_pidof_output("abc").is_err());
        assert_eq!(parse_ohos_pidof_output("4321").expect("valid pid"), 4321);

        let server = Path::new("/sdk/native/llvm/bin/lldb-server");
        let error = ohos_debugger_attach_plan_or_err(
            "vscode",
            None,
            "com.example.app",
            "",
            Some(server),
            server,
            10086,
        )
        .expect_err("empty pid output must fail")
        .to_string();
        assert!(error.contains("com.example.app"), "{error}");
    }

    /// UT: the full debugger plan includes fport and the exact CodeLLDB URL.
    #[test]
    fn ohos_debugger_plan_contains_fport_and_attach_url() {
        let plan = ohos_debugger_attach_plan(
            "vscode",
            Some("SERIAL"),
            4321,
            Path::new("/sdk/native/llvm/bin/lldb-server"),
            10086,
        );
        assert_eq!(plan.setup_commands.len(), 3);
        for command in &plan.setup_commands {
            assert_eq!(&command[..2], ["-t", "SERIAL"]);
        }
        assert!(plan.setup_commands[0].ends_with(&[
            "file".to_string(),
            "send".to_string(),
            "/sdk/native/llvm/bin/lldb-server".to_string(),
            "/data/local/tmp/dx/lldb-server".to_string(),
        ]));
        assert!(plan.setup_commands[2].ends_with(&[
            "fport".to_string(),
            "tcp:10086".to_string(),
            "tcp:10086".to_string(),
        ]));
        assert_eq!(&plan.server_command[..2], ["-t", "SERIAL"]);
        assert!(plan
            .server_command
            .iter()
            .any(|arg| arg.contains("lldb-server platform --server --listen '*:10086'")));
        assert!(plan
            .attach_url
            .starts_with("vscode://vadimcn.vscode-lldb/launch/config?{"));
        assert!(plan.attach_url.contains("'pid':'4321'"));
        assert!(plan
            .attach_url
            .contains("platform connect connect://localhost:10086"));
        assert!(plan.attach_url.contains("attach --pid 4321"));
        assert!(!plan.attach_url.contains('\n'));
        assert!(!plan.attach_url.contains('\r'));
    }
}
