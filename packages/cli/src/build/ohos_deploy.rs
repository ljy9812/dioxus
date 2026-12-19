//! Host-testable OpenHarmony device deployment helpers.
//!
//! The builder drives `hdc` for launching, hotreload asset pushes and debugger
//! attachment. Command construction and output validation live here so they can
//! be unit tested without a device.

use crate::Result;
use anyhow::{bail, Context};
use std::path::{Path, PathBuf};

use super::ohos::ohos_hdc_target_args;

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
        .split(|c| c == '\n' || c == '\r')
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
    std::fs::create_dir_all(session_cache)
        .with_context(|| format!("failed to create OpenHarmony session cache for {}", env_path.display()))?;
    let contents = envs
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&env_path, contents)
        .with_context(|| format!("failed to write OpenHarmony env file {}", env_path.display()))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// UT: force-stop injects the device serial when one is supplied.
    #[test]
    fn ohos_force_stop_command_uses_device_serial() {
        assert_eq!(
            ohos_force_stop_command(Some("SERIAL"), "com.example.app"),
            vec!["-t", "SERIAL", "shell", "aa", "force-stop", "com.example.app"]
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
            assert_eq!(command.get(0).map(String::as_str), Some("-t"));
            assert_eq!(command.get(1).map(String::as_str), Some("SERIAL"));
        }
        let strings = commands
            .iter()
            .map(|command| command.join(" ").replace('\\', "/"))
            .collect::<Vec<_>>();
        assert!(strings[0].contains("rport tcp:8080 tcp:8080"), "{strings:?}");
        assert!(strings[1].contains("shell mkdir -p /data/local/tmp/dx"), "{strings:?}");
        assert!(strings[2].contains("file send /tmp/.env /data/local/tmp/dx/.env"), "{strings:?}");
        assert!(strings[3].contains("force-stop com.example.app"), "{strings:?}");
        assert!(strings[4].contains("install -r /tmp/entry-default-signed.hap"), "{strings:?}");
        assert!(strings[5].contains("aa start -a EntryAbility -b com.example.app"), "{strings:?}");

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
}
