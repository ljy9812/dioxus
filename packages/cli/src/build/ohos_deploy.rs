//! Host-testable OpenHarmony device deployment helpers.
//!
//! The builder drives `hdc` for launching, hotreload asset pushes and debugger
//! attachment. Command construction and output validation live here so they can
//! be unit tested without a device.

use crate::Result;
use anyhow::{bail, Context};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;

use super::ohos::ohos_hdc_target_args;

/// Port used by the device-side `bftpd` process serving the staging directory.
pub(crate) const OHOS_BFTPD_PORT: u16 = 9021;
/// Want parameter key carrying CLI arguments to the OpenHarmony ability.
pub(crate) const OHOS_WANT_ARGS_KEY: &str = "dioxus.args";
/// Host and device port forwarded with `hdc fport` for the OpenHarmony debugger.
pub(crate) const OHOS_DEBUGGER_HOST_PORT: u16 = 10086;
/// Device directory holding the pushed `lldb-server` binary.
pub(crate) const OHOS_DEBUGGER_DEVICE_DIR: &str = "/data/local/tmp/dx";
/// Device path of the pushed `lldb-server` binary.
pub(crate) const OHOS_DEBUGGER_DEVICE_LLDB_SERVER: &str = "/data/local/tmp/dx/lldb-server";

/// Absolute sandbox path where a staged hot-patch artifact is stored on device.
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

/// Whether an `hdc` invocation failed by exit status or output error markers.
pub(crate) fn ohos_hdc_output_is_error(status_success: bool, stdout: &str, stderr: &str) -> bool {
    !status_success
        || stdout.contains("[Fail]")
        || stdout.contains("error:")
        || stderr.contains("[Fail]")
        || stderr.contains("error:")
}

/// Ensure an `hdc` invocation succeeded, including its output in the error.
pub(crate) fn ensure_hdc_success(
    tool_label: &str,
    status_success: bool,
    stdout: &str,
    stderr: &str,
) -> Result<()> {
    if ohos_hdc_output_is_error(status_success, stdout, stderr) {
        bail!("Failed to run {tool_label}: {stdout}{stderr}");
    }
    Ok(())
}

/// Check whether `ps -ef` output contains a `bftpd` process on `port`.
///
/// Matching is token-based: a process token whose basename is `bftpd` must be
/// followed by an exact `-p <port>` argument pair, so `-p 90210` does not match
/// port `9021`.
pub(crate) fn ohos_bftpd_process_running_for_port(ps_output: &str, port: u16) -> bool {
    let port = port.to_string();
    ps_output.split(['\n', '\r']).any(|line| {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let has_bftpd = tokens
            .iter()
            .any(|token| token.rsplit(['/', '\\']).next() == Some("bftpd"));
        let has_port = tokens
            .windows(2)
            .any(|pair| pair[0] == "-p" && pair[1] == port);
        has_bftpd && has_port
    })
}

/// Ordered `hdc` commands that remove the OpenHarmony port forwardings used by
/// `dx serve` and the debugger.
pub(crate) fn ohos_port_forward_cleanup_plan(
    device: Option<&str>,
    devserver_port: u16,
    debugger_host_port: u16,
) -> Vec<Vec<String>> {
    let prefix = ohos_hdc_target_args(device);
    let command = |parts: &[String]| {
        let mut args = prefix.clone();
        args.extend(parts.iter().cloned());
        args
    };
    let devserver_port = format!("tcp:{devserver_port}");
    let debugger_host_port = format!("tcp:{debugger_host_port}");
    vec![
        command(&[
            "rport".to_string(),
            "rm".to_string(),
            devserver_port.clone(),
            devserver_port,
        ]),
        command(&[
            "fport".to_string(),
            "rm".to_string(),
            debugger_host_port.clone(),
            debugger_host_port,
        ]),
    ]
}

/// Check whether `ps -ef` output contains a `bftpd` process on the default port.
pub(crate) fn ohos_bftpd_process_running(ps_output: &str) -> bool {
    ohos_bftpd_process_running_for_port(ps_output, OHOS_BFTPD_PORT)
}

/// `ps -ef` failed when the command failed or reported an error marker.
pub(crate) fn ohos_ps_output_is_error(status_success: bool, output: &str) -> bool {
    ohos_hdc_output_is_error(status_success, output, "")
}

/// Encode CLI arguments for the `dioxus.args` want parameter.
///
/// Returns `None` when `args` is empty. Otherwise each argument is encoded as
/// `decimal_byte_len ':' lowercase_hex_bytes`, where the length is the UTF-8
/// byte length and every byte is written as two lowercase hex digits. An empty
/// argument encodes as `0:`. Encodings are concatenated without separators.
pub(crate) fn encode_ohos_want_args(args: &[String]) -> Option<String> {
    if args.is_empty() {
        return None;
    }
    use std::fmt::Write as _;
    let mut encoded = String::new();
    for arg in args {
        let bytes = arg.as_bytes();
        let _ = write!(encoded, "{}:", bytes.len());
        for byte in bytes {
            let _ = write!(encoded, "{byte:02x}");
        }
    }
    Some(encoded)
}

/// Whether any post-start process sample confirmed `bftpd` is running.
pub(crate) fn ohos_bftpd_start_confirmed(samples: &[bool]) -> bool {
    samples.iter().any(|sample| *sample)
}

/// Escape a value for the line-oriented OHOS `.env` file.
///
/// Backslashes, line feeds and carriage returns are backslash-escaped; all
/// other characters are written verbatim. Consumers split on the first `=`.
pub(crate) fn escape_ohos_env_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            other => escaped.push(other),
        }
    }
    escaped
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
    let mut lines = Vec::with_capacity(envs.len());
    for (key, value) in envs {
        if key.is_empty() || key.contains('=') || key.contains(['\n', '\r']) {
            bail!(
                "invalid OpenHarmony env key {key:?}: keys must be non-empty and contain no '=', '\\r' or '\\n'"
            );
        }
        lines.push(format!("{key}={}", escape_ohos_env_value(value)));
    }
    let contents = lines.join("\n");
    std::fs::write(&env_path, contents).with_context(|| {
        format!(
            "failed to write OpenHarmony env file {}",
            env_path.display()
        )
    })?;
    Ok(env_path)
}

/// Convert a hotreload asset push result into a propagated error.
pub(crate) fn ohos_asset_push_outcome(bundled_name: &Path, result: Result<PathBuf>) -> Result<()> {
    match result {
        Ok(_) => Ok(()),
        Err(err) => Err(err).with_context(|| {
            format!(
                "failed to push hotreload asset {} to OpenHarmony device",
                bundled_name.display()
            )
        }),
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
    args: &[String],
) -> Vec<Vec<String>> {
    let prefix = ohos_hdc_target_args(device);
    let command = |parts: &[String]| {
        let mut args = prefix.clone();
        args.extend(parts.iter().cloned());
        args
    };

    let mut start_parts = vec![
        "shell".to_string(),
        "aa".to_string(),
        "start".to_string(),
        "-a".to_string(),
        "EntryAbility".to_string(),
        "-b".to_string(),
        application_id.to_string(),
    ];
    if let Some(encoded) = encode_ohos_want_args(args) {
        start_parts.push("--ps".to_string());
        start_parts.push(OHOS_WANT_ARGS_KEY.to_string());
        start_parts.push(encoded);
    }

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
        command(&start_parts),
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
///
/// Every whitespace-separated token must be a decimal PID; the first PID is
/// returned when an app has multiple processes.
pub(crate) fn parse_ohos_pidof_output(output: &str) -> Result<u32> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        bail!("pidof output is empty; the application is not running");
    }
    let mut first = None;
    for token in trimmed.split_whitespace() {
        let pid = token
            .parse::<u32>()
            .with_context(|| format!("pidof output contains a non-numeric value: {token:?}"))?;
        first.get_or_insert(pid);
    }
    first.context("pidof output is empty; the application is not running")
}

/// Build the `hdc` commands and CodeLLDB URL for attaching to an OHOS app.
///
/// The setup commands first create [`OHOS_DEBUGGER_DEVICE_DIR`] (`mkdir -p`),
/// then push the device-ABI `lldb_server` binary to
/// [`OHOS_DEBUGGER_DEVICE_LLDB_SERVER`], `chmod 755` it and forward
/// [`OHOS_DEBUGGER_HOST_PORT`] with `fport`.
pub(crate) fn ohos_debugger_attach_plan(
    url_scheme: &str,
    device: Option<&str>,
    pid: u32,
    lldb_server: &Path,
) -> OhosDebuggerPlan {
    let prefix = ohos_hdc_target_args(device);
    let command = |parts: &[String]| {
        let mut args = prefix.clone();
        args.extend(parts.iter().cloned());
        args
    };
    let port = OHOS_DEBUGGER_HOST_PORT;

    let setup_commands = vec![
        command(&[
            "shell".to_string(),
            "mkdir".to_string(),
            "-p".to_string(),
            OHOS_DEBUGGER_DEVICE_DIR.to_string(),
        ]),
        command(&[
            "file".to_string(),
            "send".to_string(),
            lldb_server.display().to_string(),
            OHOS_DEBUGGER_DEVICE_LLDB_SERVER.to_string(),
        ]),
        command(&[
            "shell".to_string(),
            "chmod".to_string(),
            "755".to_string(),
            OHOS_DEBUGGER_DEVICE_LLDB_SERVER.to_string(),
        ]),
        command(&[
            "fport".to_string(),
            format!("tcp:{port}"),
            format!("tcp:{port}"),
        ]),
    ];

    let server_command = command(&[
        "shell".to_string(),
        format!(
            "cd {OHOS_DEBUGGER_DEVICE_DIR} && ./lldb-server platform --server --listen '*:{port}'"
        ),
    ]);

    let attach_url = format!(
        "{url_scheme}://vadimcn.vscode-lldb/launch/config?{{'name':'Attach to OpenHarmony','type':'lldb','request':'attach','pid':'{pid}','processCreateCommands':['platform select remote-linux','platform connect connect://localhost:{port}','settings set target.inherit-env false','settings set target.inline-breakpoint-strategy always','attach --pid {pid}','continue']}}"
    );

    OhosDebuggerPlan {
        setup_commands,
        server_command,
        attach_url,
    }
}

/// Validate the running app PID and build the debugger attach plan.
///
/// Missing or unsupported device `lldb-server` binaries are reported earlier
/// by `OhosTools::lldb_server`; this function only validates the PID and
/// builds the plan with [`ohos_debugger_attach_plan`].
pub(crate) fn ohos_debugger_attach_plan_or_err(
    url_scheme: &str,
    device: Option<&str>,
    bundle_id: &str,
    pid_output: &str,
    lldb_server: &Path,
) -> Result<OhosDebuggerPlan> {
    let pid = parse_ohos_pidof_output(pid_output).with_context(|| {
        format!(
            "cannot attach OpenHarmony debugger: application {bundle_id} is not running (pidof output: {pid_output:?})"
        )
    })?;
    Ok(ohos_debugger_attach_plan(
        url_scheme,
        device,
        pid,
        lldb_server,
    ))
}

/// Push `source` to the session cache on the device, returning the staged path.
pub(crate) async fn stage_ohos_file_to_session_cache(
    hdc: &Path,
    device: Option<&str>,
    source: &Path,
    bundled_name: &Path,
) -> Result<PathBuf> {
    let staged_target = dioxus_cli_config::ohos_session_cache_dir().join(bundled_name);
    let target_args = ohos_hdc_target_args(device);

    if let Some(parent) = staged_target.parent() {
        let mkdir = Command::new(hdc)
            .args(&target_args)
            .arg("shell")
            .arg("mkdir")
            .arg("-p")
            .arg(parent)
            .output()
            .await
            .context("Failed to create OHOS staging directory")?;
        let mkdir_stdout = String::from_utf8_lossy(&mkdir.stdout);
        let mkdir_stderr = String::from_utf8_lossy(&mkdir.stderr);
        if ohos_hdc_output_is_error(mkdir.status.success(), &mkdir_stdout, &mkdir_stderr) {
            bail!("Failed to create OHOS staging directory: {mkdir_stdout}{mkdir_stderr}");
        }
    }

    let send = Command::new(hdc)
        .args(&target_args)
        .arg("file")
        .arg("send")
        .arg(source)
        .arg(&staged_target)
        .output()
        .await
        .context("Failed to stage OHOS file")?;
    let send_stdout = String::from_utf8_lossy(&send.stdout);
    let send_stderr = String::from_utf8_lossy(&send.stderr);
    if ohos_hdc_output_is_error(send.status.success(), &send_stdout, &send_stderr) {
        bail!("Failed to stage OHOS file: {send_stdout}{send_stderr}");
    }

    Ok(staged_target)
}

/// Copy a staged file from the device staging cache into the app sandbox.
pub(crate) async fn copy_ohos_staged_file_to_sandbox(
    hdc: &Path,
    device: Option<&str>,
    application_id: &str,
    staged_source: &Path,
    sandbox_target: &Path,
) -> Result<()> {
    ensure_ohos_bftpd(hdc, device, application_id).await?;
    let target_args = ohos_hdc_target_args(device);

    let parent = sandbox_target
        .parent()
        .context("Missing OHOS sandbox asset parent directory")?;
    ensure_ohos_sandbox_dir(hdc, device, parent).await?;

    let copy = Command::new(hdc)
        .args(&target_args)
        .arg("shell")
        .arg("ftpget")
        .arg("-p")
        .arg(OHOS_BFTPD_PORT.to_string())
        .arg("-P")
        .arg("guest")
        .arg("-u")
        .arg("anonymous")
        .arg("localhost")
        .arg("-s")
        .arg(staged_source)
        .arg(sandbox_target)
        .output()
        .await
        .context("Failed to copy staged OHOS asset into sandbox")?;

    let copy_stdout = String::from_utf8_lossy(&copy.stdout);
    let copy_stderr = String::from_utf8_lossy(&copy.stderr);
    if ohos_hdc_output_is_error(copy.status.success(), &copy_stdout, &copy_stderr) {
        bail!(
            "Failed to copy OHOS staged asset {} -> {}: {}{}",
            staged_source.display(),
            sandbox_target.display(),
            copy_stdout,
            copy_stderr
        );
    }

    Ok(())
}

/// Stage a hot-patch asset or `.so` in the device sandbox, returning its absolute path.
pub(crate) async fn stage_ohos_file_to_sandbox(
    hdc: &Path,
    device: Option<&str>,
    application_id: &str,
    source: &Path,
    bundled_name: &Path,
) -> Result<String> {
    let file_name = bundled_name.file_name().ok_or_else(|| {
        anyhow::anyhow!(
            "Failed to determine OHOS staged file name from {}",
            bundled_name.display()
        )
    })?;
    let staged_target =
        stage_ohos_file_to_session_cache(hdc, device, source, Path::new(file_name)).await?;
    let sandbox_target = PathBuf::from(ohos_staged_patch_target(&file_name.to_string_lossy()));
    copy_ohos_staged_file_to_sandbox(hdc, device, application_id, &staged_target, &sandbox_target)
        .await?;
    Ok(sandbox_target.to_string_lossy().into_owned())
}

pub(crate) async fn ensure_ohos_bftpd(
    hdc: &Path,
    device: Option<&str>,
    application_id: &str,
) -> Result<()> {
    let target_args = ohos_hdc_target_args(device);
    let check_ps = || async {
        let output = Command::new(hdc)
            .args(&target_args)
            .arg("shell")
            .arg("ps")
            .arg("-ef")
            .output()
            .await
            .context("Failed to inspect OpenHarmony processes")?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        Ok::<_, anyhow::Error>((output.status.success(), stdout, stderr))
    };

    let (success, stdout, stderr) = check_ps().await?;
    let combined = format!("{stdout}{stderr}");
    if ohos_ps_output_is_error(success, &combined) {
        bail!("Failed to inspect OpenHarmony processes: {stdout}{stderr}");
    }
    if ohos_bftpd_process_running(&combined) {
        return Ok(());
    }

    let start = Command::new(hdc)
        .args(&target_args)
        .arg("shell")
        .arg("aa")
        .arg("process")
        .arg("-b")
        .arg(application_id)
        .arg("-a")
        .arg("EntryAbility")
        .arg("-p")
        .arg(format!("/system/bin/bftpd -D -p {OHOS_BFTPD_PORT}"))
        .arg("-S")
        .output()
        .await
        .context("Failed to start OpenHarmony bftpd process")?;
    ensure_hdc_success(
        &format!("hdc shell aa process -p bftpd ({application_id})"),
        start.status.success(),
        &String::from_utf8_lossy(&start.stdout),
        &String::from_utf8_lossy(&start.stderr),
    )?;

    let mut samples = Vec::new();
    let mut last_output = String::new();
    for _ in 0..3 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let (success, stdout, stderr) = check_ps().await?;
        last_output = format!("{stdout}{stderr}");
        let errored = ohos_ps_output_is_error(success, &last_output);
        samples.push(!errored && ohos_bftpd_process_running(&last_output));
    }
    if !ohos_bftpd_start_confirmed(&samples) {
        bail!("bftpd did not start in time; ps output: {last_output}");
    }

    Ok(())
}

pub(crate) async fn ensure_ohos_sandbox_dir(
    hdc: &Path,
    device: Option<&str>,
    dir: &Path,
) -> Result<()> {
    let target_args = ohos_hdc_target_args(device);
    let create = Command::new(hdc)
        .args(&target_args)
        .arg("shell")
        .arg("ftpget")
        .arg("-p")
        .arg(OHOS_BFTPD_PORT.to_string())
        .arg("-P")
        .arg("guest")
        .arg("-u")
        .arg("anonymous")
        .arg("localhost")
        .arg("-M")
        .arg(dir)
        .output()
        .await
        .context("Failed creating OpenHarmony sandbox directory")?;

    let stdout = String::from_utf8_lossy(&create.stdout);
    let stderr = String::from_utf8_lossy(&create.stderr);
    let already_exists = stdout.contains("File exists") || stderr.contains("File exists");
    if ohos_hdc_output_is_error(create.status.success(), &stdout, &stderr) && !already_exists {
        bail!(
            "Failed to create OpenHarmony sandbox directory {}: {}{}",
            dir.display(),
            stdout,
            stderr
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Test-only decoder mirroring the p2 device-side wire format.
    fn hex_nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }

    /// Decode CLI arguments previously encoded by [`encode_ohos_want_args`].
    fn decode_ohos_want_args(encoded: &str) -> anyhow::Result<Vec<String>> {
        if encoded.is_empty() {
            return Ok(Vec::new());
        }
        let bytes = encoded.as_bytes();
        let mut index = 0usize;
        let mut args = Vec::new();
        while index < bytes.len() {
            let rest = encoded.get(index..).unwrap_or("");
            let colon = rest.find(':').ok_or_else(|| {
                anyhow::anyhow!("invalid OHOS want args encoding: missing length separator")
            })?;
            let length_text = rest.get(..colon).unwrap_or("");
            if length_text.is_empty() || !length_text.bytes().all(|byte| byte.is_ascii_digit()) {
                anyhow::bail!("invalid OHOS want args encoding: bad argument length");
            }
            let length = length_text.parse::<usize>().map_err(|_| {
                anyhow::anyhow!("invalid OHOS want args encoding: argument length overflow")
            })?;
            let hex_start = index
                .checked_add(colon)
                .and_then(|value| value.checked_add(1))
                .ok_or_else(|| {
                    anyhow::anyhow!("invalid OHOS want args encoding: argument length overflow")
                })?;
            let hex_len = length.checked_mul(2).ok_or_else(|| {
                anyhow::anyhow!("invalid OHOS want args encoding: argument length overflow")
            })?;
            let hex_end = hex_start.checked_add(hex_len).ok_or_else(|| {
                anyhow::anyhow!("invalid OHOS want args encoding: argument length overflow")
            })?;
            if hex_end > bytes.len() {
                anyhow::bail!("invalid OHOS want args encoding: truncated argument");
            }
            let mut decoded = Vec::with_capacity(length);
            let mut cursor = hex_start;
            while cursor < hex_end {
                let high_byte = *bytes.get(cursor).ok_or_else(|| {
                    anyhow::anyhow!("invalid OHOS want args encoding: truncated argument")
                })?;
                let low_byte = *bytes.get(cursor + 1).ok_or_else(|| {
                    anyhow::anyhow!("invalid OHOS want args encoding: truncated argument")
                })?;
                let high = hex_nibble(high_byte).ok_or_else(|| {
                    anyhow::anyhow!("invalid OHOS want args encoding: bad hex digit")
                })?;
                let low = hex_nibble(low_byte).ok_or_else(|| {
                    anyhow::anyhow!("invalid OHOS want args encoding: bad hex digit")
                })?;
                decoded.push((high << 4) | low);
                cursor += 2;
            }
            let decoded = String::from_utf8(decoded)
                .map_err(|_| anyhow::anyhow!("invalid OHOS want args encoding: invalid UTF-8"))?;
            args.push(decoded);
            index = hex_end;
        }
        Ok(args)
    }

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

    /// UT: zero exit with hdc error markers is treated as a failure.
    #[test]
    fn hdc_success_rejects_zero_exit_error_markers() {
        assert!(ohos_hdc_output_is_error(true, "[Fail] bad", ""));
        assert!(ohos_hdc_output_is_error(true, "", "error: y"));
        assert!(ohos_hdc_output_is_error(false, "", ""));
        assert!(!ohos_hdc_output_is_error(true, "ok", ""));

        let stdout_error = ensure_hdc_success("x", true, "[Fail] bad", "")
            .expect_err("zero exit with [Fail] must fail")
            .to_string();
        assert!(stdout_error.contains("Failed to run x:"), "{stdout_error}");
        assert!(stdout_error.contains("[Fail] bad"), "{stdout_error}");
        let stderr_error = ensure_hdc_success("x", true, "", "error: y")
            .expect_err("zero exit with error: must fail")
            .to_string();
        assert!(stderr_error.contains("Failed to run x:"), "{stderr_error}");
        assert!(stderr_error.contains("error: y"), "{stderr_error}");
        ensure_hdc_success("x", true, "", "").expect("clean success must pass");
    }

    /// UT: bftpd matching honors a parameterized port with exact token matching.
    #[test]
    fn bftpd_process_matches_parameterized_port() {
        assert!(ohos_bftpd_process_running_for_port(
            "/system/bin/bftpd -D -p 9021 -S",
            9021
        ));
        assert!(!ohos_bftpd_process_running_for_port(
            "/system/bin/bftpd -D -p 9021 -S",
            902
        ));
        assert!(!ohos_bftpd_process_running_for_port("bftpd -p 90210", 9021));
        assert!(ohos_bftpd_process_running_for_port(
            "root 1 /system/bin/bftpd -D -p 90210 -S\nroot 2 /system/bin/bftpd -D -p 9021 -S",
            9021
        ));
        assert!(!ohos_bftpd_process_running_for_port(
            "x bftpd -D -p 9022 -S",
            9021
        ));
        assert!(!ohos_bftpd_process_running_for_port("bftpd -D", 9021));
        assert!(!ohos_bftpd_process_running_for_port(
            "x other -D -p 9021 -S",
            9021
        ));
        assert!(ohos_bftpd_process_running("bftpd -p 9021"));
        assert!(!ohos_bftpd_process_running("bftpd -p 9022"));
        assert_eq!(OHOS_BFTPD_PORT, 9021);
        let source = include_str!("ohos_deploy.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(!production.contains("\"-p 9021\""));
    }

    /// UT: port forward cleanup removes rport and fport for the selected device.
    #[test]
    fn ohos_port_forward_cleanup_plan_removes_rport_and_fport() {
        assert_eq!(OHOS_DEBUGGER_HOST_PORT, 10086);
        let debugger_port = OHOS_DEBUGGER_HOST_PORT;
        let plan = ohos_port_forward_cleanup_plan(Some("SERIAL"), 8080, debugger_port);
        assert_eq!(
            plan,
            vec![
                vec!["-t", "SERIAL", "rport", "rm", "tcp:8080", "tcp:8080"],
                vec![
                    "-t",
                    "SERIAL",
                    "fport",
                    "rm",
                    &format!("tcp:{debugger_port}"),
                    &format!("tcp:{debugger_port}")
                ],
            ]
        );
        let implicit = ohos_port_forward_cleanup_plan(None, 8080, debugger_port);
        assert_eq!(
            implicit,
            vec![
                vec!["rport", "rm", "tcp:8080", "tcp:8080"],
                vec![
                    "fport",
                    "rm",
                    &format!("tcp:{debugger_port}"),
                    &format!("tcp:{debugger_port}")
                ],
            ]
        );
    }

    /// UT: command plan without args keeps six commands and no want parameters.
    #[test]
    fn open_plan_without_args_keeps_six_commands() {
        let plan = ohos_open_command_plan(
            None,
            "com.example.app",
            8080,
            Path::new("/tmp/app.hap"),
            Path::new("/tmp/.env"),
            Path::new("/data/local/tmp/dx"),
            &[],
        );
        assert_eq!(plan.len(), 6);
        assert_eq!(
            plan[5].join(" "),
            "shell aa start -a EntryAbility -b com.example.app"
        );
        assert!(plan
            .iter()
            .all(|command| !command.iter().any(|arg| arg == "--ps")));
    }

    /// UT: non-empty args append want parameters to the aa start command.
    #[test]
    fn open_plan_appends_want_args_to_aa_start() {
        let args = vec!["a".to_string(), "b c".to_string()];
        let plan = ohos_open_command_plan(
            None,
            "com.example.app",
            8080,
            Path::new("/tmp/app.hap"),
            Path::new("/tmp/.env"),
            Path::new("/data/local/tmp/dx"),
            &args,
        );
        assert_eq!(plan.len(), 6);
        let last = &plan[5];
        assert_eq!(
            last[last.len() - 3..].join(" "),
            "--ps dioxus.args 1:613:622063"
        );

        let single = ohos_open_command_plan(
            None,
            "com.example.app",
            8080,
            Path::new("/tmp/app.hap"),
            Path::new("/tmp/.env"),
            Path::new("/data/local/tmp/dx"),
            &["--flag".to_string()],
        );
        assert_eq!(single.len(), 6);
        let single_last = &single[5];
        assert_eq!(
            single_last[single_last.len() - 3..].join(" "),
            "--ps dioxus.args 6:2d2d666c6167"
        );
    }

    /// UT: want args encoding round-trips and rejects malformed input.
    #[test]
    fn want_args_encoding_roundtrip_and_rejections() {
        assert_eq!(OHOS_WANT_ARGS_KEY, "dioxus.args");
        assert_eq!(encode_ohos_want_args(&[]), None);
        assert_eq!(
            encode_ohos_want_args(&["".to_string()]),
            Some("0:".to_string())
        );
        assert_eq!(
            encode_ohos_want_args(&["a".to_string()]),
            Some("1:61".to_string())
        );
        let args = vec!["--flag".to_string(), "hello world".to_string()];
        assert_eq!(
            encode_ohos_want_args(&args).as_deref(),
            Some("6:2d2d666c616711:68656c6c6f20776f726c64")
        );
        assert_eq!(
            encode_ohos_want_args(&["a:b".to_string()]).as_deref(),
            Some("3:613a62")
        );
        assert_eq!(
            encode_ohos_want_args(&["你好".to_string()]).as_deref(),
            Some("6:e4bda0e5a5bd")
        );
        assert_eq!(
            decode_ohos_want_args("").expect("empty encoding"),
            Vec::<String>::new()
        );
        assert_eq!(
            decode_ohos_want_args("0:").expect("empty argument"),
            vec!["".to_string()]
        );
        assert_eq!(
            decode_ohos_want_args("3:613a62").expect("colon argument"),
            vec!["a:b".to_string()]
        );

        let roundtrip = vec!["--flag".to_string(), "你好".to_string()];
        let encoded = encode_ohos_want_args(&roundtrip).expect("encoded args");
        assert_eq!(
            decode_ohos_want_args(&encoded).expect("decoded args"),
            roundtrip
        );

        for invalid in [
            "abc", "1", "1:", "1:6", "1:6g", "2:61", "1:61x", "1:ff", ":61", "-1:61",
        ] {
            let error = decode_ohos_want_args(invalid)
                .expect_err("malformed encoding must fail")
                .to_string();
            assert!(
                error.contains("invalid OHOS want args encoding"),
                "{invalid}: {error}"
            );
        }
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

    /// UT: env values are escaped and invalid keys are rejected.
    #[test]
    fn write_ohos_env_file_escapes_special_values() {
        assert_eq!(escape_ohos_env_value("VALUE"), "VALUE");
        assert_eq!(escape_ohos_env_value("a\nb"), "a\\nb");
        assert_eq!(escape_ohos_env_value("c\\d"), "c\\\\d");
        assert_eq!(escape_ohos_env_value("e\rf"), "e\\rf");
        assert_eq!(escape_ohos_env_value("x=y"), "x=y");

        let dir = TempDir::new().expect("tempdir");
        let cache = dir.path().join("cache");
        let env_file = write_ohos_env_file(
            &cache,
            &[
                ("KEY".to_string(), "VALUE".to_string()),
                ("B".to_string(), "2".to_string()),
                ("MULTI".to_string(), "a\nb".to_string()),
                ("SLASH".to_string(), "c\\d".to_string()),
                ("CR".to_string(), "e\rf".to_string()),
                ("EQ".to_string(), "x=y".to_string()),
            ],
        )
        .expect("write env");
        assert_eq!(
            std::fs::read_to_string(&env_file).expect("read env"),
            "KEY=VALUE\nB=2\nMULTI=a\\nb\nSLASH=c\\\\d\nCR=e\\rf\nEQ=x=y"
        );

        for (key, expected) in [
            ("", "invalid OpenHarmony env key"),
            ("A=B", "invalid OpenHarmony env key"),
            ("A\nB", "invalid OpenHarmony env key"),
            ("A\rB", "invalid OpenHarmony env key"),
        ] {
            let error = write_ohos_env_file(
                &dir.path().join("invalid"),
                &[(key.to_string(), "v".to_string())],
            )
            .expect_err("invalid env key must fail")
            .to_string();
            assert!(error.contains(expected), "{key:?}: {error}");
        }
    }

    /// UT: failed pushes are propagated with the asset name.
    #[test]
    fn ohos_asset_push_outcome_propagates_failures() {
        let error = format!(
            "{:#}",
            ohos_asset_push_outcome(Path::new("a.js"), Err(anyhow::anyhow!("x")))
                .expect_err("failed push must propagate")
        );
        assert!(error.contains("a.js"), "{error}");
        assert!(error.contains("x"), "{error}");
        ohos_asset_push_outcome(Path::new("a.js"), Ok(PathBuf::from("t")))
            .expect("successful push must pass");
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
            &[],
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
            &[],
        );
        assert!(implicit
            .iter()
            .all(|command| command.first().map(String::as_str) != Some("-t")));
    }

    /// UT: a valid pid and lldb-server produce the attach plan without errors.
    #[test]
    fn ohos_debugger_attach_plan_or_err_returns_plan_on_success() {
        let server = Path::new("/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server");
        let plan = ohos_debugger_attach_plan_or_err(
            "vscode",
            Some("SERIAL"),
            "com.example.app",
            "4321\n",
            server,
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

    /// UT: debugger setup starts with mkdir -p and sends the device-ABI lldb-server.
    #[test]
    fn ohos_debugger_attach_plan_starts_with_mkdir_and_uses_device_abi() {
        assert_eq!(OHOS_DEBUGGER_HOST_PORT, 10086);
        assert_eq!(OHOS_DEBUGGER_DEVICE_DIR, "/data/local/tmp/dx");
        assert_eq!(
            OHOS_DEBUGGER_DEVICE_LLDB_SERVER,
            "/data/local/tmp/dx/lldb-server"
        );

        let lldb = Path::new(
            "/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server",
        );
        let plan = ohos_debugger_attach_plan("vscode", Some("SERIAL"), 4321, lldb);
        assert_eq!(plan.setup_commands.len(), 4);
        assert_eq!(
            plan.setup_commands[0],
            vec![
                "-t",
                "SERIAL",
                "shell",
                "mkdir",
                "-p",
                OHOS_DEBUGGER_DEVICE_DIR
            ]
        );
        assert!(plan.setup_commands[1].ends_with(&[
            "file".to_string(),
            "send".to_string(),
            lldb.display().to_string(),
            OHOS_DEBUGGER_DEVICE_LLDB_SERVER.to_string(),
        ]));
        assert_eq!(
            plan.setup_commands[2],
            vec![
                "-t",
                "SERIAL",
                "shell",
                "chmod",
                "755",
                OHOS_DEBUGGER_DEVICE_LLDB_SERVER
            ]
        );
        assert_eq!(
            plan.setup_commands[3],
            vec!["-t", "SERIAL", "fport", "tcp:10086", "tcp:10086"]
        );
        assert_eq!(
            plan.server_command,
            vec![
                "-t",
                "SERIAL",
                "shell",
                "cd /data/local/tmp/dx && ./lldb-server platform --server --listen '*:10086'"
            ]
        );

        let implicit = ohos_debugger_attach_plan("vscode", None, 4321, lldb);
        assert_eq!(
            implicit.setup_commands[0],
            vec!["shell", "mkdir", "-p", OHOS_DEBUGGER_DEVICE_DIR]
        );
        assert_eq!(
            implicit.server_command,
            vec![
                "shell",
                "cd /data/local/tmp/dx && ./lldb-server platform --server --listen '*:10086'"
            ]
        );
    }

    /// UT (source): the OHOS debugger plan and runner cleanup use the single
    /// debugger port constant instead of a `10086` literal.
    #[test]
    fn ohos_debugger_plan_uses_single_host_port_constant() {
        assert_eq!(OHOS_DEBUGGER_HOST_PORT, 10086);
        let lldb = Path::new(
            "/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server",
        );
        let plan = ohos_debugger_attach_plan("vscode", None, 4321, lldb);
        assert!(plan.setup_commands[3]
            .contains(&format!("tcp:{}", OHOS_DEBUGGER_HOST_PORT)));
        assert!(plan
            .attach_url
            .contains(&format!("localhost:{}", OHOS_DEBUGGER_HOST_PORT)));

        let builder = include_str!("builder.rs").replace("\r\n", "\n");
        let open_debugger = builder
            .find("pub(crate) async fn open_debugger(")
            .expect("open_debugger must exist");
        let start = builder[open_debugger..]
            .find("BundleFormat::Ohos => {")
            .map(|index| open_debugger + index)
            .expect("OHOS debugger arm must exist");
        let rest = &builder[start..];
        let end = rest
            .find("\n            }\n        };")
            .map(|index| index + "\n            }\n        };".len())
            .unwrap_or(rest.len());
        let arm = &rest[..end];
        assert!(arm.contains("lldb_server("), "{arm}");
        assert!(!arm.contains("10086"), "{arm}");

        let runner = include_str!("../serve/runner.rs").replace("\r\n", "\n");
        let start = runner
            .find("async fn cleanup_ohos_port_forwards(")
            .expect("cleanup_ohos_port_forwards must exist");
        let rest = &runner[start..];
        let end = rest.find("\n    }\n").map(|index| index + 7).unwrap_or(rest.len());
        let body = &rest[..end];
        assert!(body.contains("OHOS_DEBUGGER_HOST_PORT"), "{body}");
        assert!(!body.contains("10086"), "{body}");
    }

    /// UT: pidof output takes the first PID and rejects non-numeric values.
    #[test]
    fn pidof_multiple_values_takes_first() {
        assert_eq!(parse_ohos_pidof_output("1 2").expect("first pid"), 1);
        assert_eq!(parse_ohos_pidof_output("4321").expect("valid pid"), 4321);
        for invalid in ["", "abc", "12 abc"] {
            assert!(
                parse_ohos_pidof_output(invalid).is_err(),
                "{invalid:?} must be rejected"
            );
        }
    }

    /// UT: debugger attach plan rejects a missing PID.
    #[test]
    fn ohos_debugger_plan_rejects_missing_pid() {
        assert_eq!(parse_ohos_pidof_output("1 2").expect("first pid"), 1);
        assert_eq!(parse_ohos_pidof_output("4321").expect("valid pid"), 4321);
        for invalid in ["", "abc", "12 abc"] {
            assert!(
                parse_ohos_pidof_output(invalid).is_err(),
                "{invalid:?} must be rejected"
            );
        }

        let server = Path::new("/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server");
        let error = ohos_debugger_attach_plan_or_err(
            "vscode",
            None,
            "com.example.app",
            "",
            server,
        )
        .expect_err("empty pid output must fail")
        .to_string();
        assert!(error.contains("com.example.app"), "{error}");
    }

    /// UT: the full debugger plan includes mkdir, fport and the exact CodeLLDB URL.
    #[test]
    fn ohos_debugger_plan_contains_fport_and_attach_url() {
        let plan = ohos_debugger_attach_plan(
            "vscode",
            Some("SERIAL"),
            4321,
            Path::new("/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server"),
        );
        assert_eq!(plan.setup_commands.len(), 4);
        for command in &plan.setup_commands {
            assert_eq!(&command[..2], ["-t", "SERIAL"]);
        }
        assert!(plan.setup_commands[1].ends_with(&[
            "file".to_string(),
            "send".to_string(),
            "/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server".to_string(),
            "/data/local/tmp/dx/lldb-server".to_string(),
        ]));
        assert!(plan.setup_commands[3].ends_with(&[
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

    #[cfg(windows)]
    const FAKE_HDC_SCRIPT: &str = r#"@echo off
set "mode=%~2"
set "cmd=%~4"
if /I "%mode%"=="fail" exit /b 1
if /I "%mode%"=="mkdir_fail_marker" if /I "%cmd%"=="mkdir" goto marker_fail
if /I "%mode%"=="send_fail_marker" if /I "%cmd%"=="send" goto marker_fail
if /I "%mode%"=="ftpget_fail_marker" goto check_s_marker
if /I "%mode%"=="sandbox_fail_marker" goto check_m_marker
if /I "%mode%"=="sandbox_exists_marker" goto check_m_exists_marker
if /I "%mode%"=="mkdir_fail" if /I "%cmd%"=="mkdir" exit /b 1
if /I "%mode%"=="send_fail" if /I "%cmd%"=="send" exit /b 1
if /I "%mode%"=="ps_fail" if /I "%cmd%"=="ps" exit /b 1
if /I "%mode%"=="ps_missing" if /I "%cmd%"=="ps" goto ps_init
if /I "%mode%"=="ps_start" if /I "%cmd%"=="aa" goto ps_started
if /I "%mode%"=="ps_start" if /I "%cmd%"=="ps" goto ps_start_ps
if /I "%mode%"=="aa_fail" if /I "%cmd%"=="aa" exit /b 1
if /I "%mode%"=="aa_fail" if /I "%cmd%"=="ps" goto ps_init
if /I "%mode%"=="sandbox_exists" goto check_m_exists
if /I "%mode%"=="sandbox_error" goto check_m_error
if /I "%mode%"=="copy_fail" goto check_s_fail
goto tail

:ps_init
echo init
exit /b 0

:ps_started
echo started>"%~dp0started"
exit /b 0

:ps_start_ps
if exist "%~dp0started" echo /system/bin/bftpd -D -p 9021 -S
if not exist "%~dp0started" echo init
exit /b 0

:check_m_exists
echo %* | findstr /C:" -M " >nul
if errorlevel 1 goto tail
echo File exists 1>&2
exit /b 1

:check_m_error
echo %* | findstr /C:" -M " >nul
if errorlevel 1 goto tail
echo permission denied 1>&2
exit /b 1

:check_s_fail
echo %* | findstr /C:" -s " >nul
if errorlevel 1 goto tail
echo copy failed 1>&2
exit /b 1

:marker_fail
echo [Fail] marker failure
exit /b 0

:check_s_marker
echo %* | findstr /C:" -s " >nul
if errorlevel 1 goto tail
echo [Fail] copy marker
exit /b 0

:check_m_marker
echo %* | findstr /C:" -M " >nul
if errorlevel 1 goto tail
echo [Fail] sandbox marker 1>&2
exit /b 0

:check_m_exists_marker
echo %* | findstr /C:" -M " >nul
if errorlevel 1 goto tail
echo [Fail] File exists
exit /b 1

:tail
if /I "%cmd%"=="ps" echo /system/bin/bftpd -D -p 9021 -S
exit /b 0
"#;

    #[cfg(unix)]
    const FAKE_HDC_SCRIPT: &str = r#"#!/bin/sh
mode="$2"
cmd="$4"
case "$mode" in
  fail) exit 1 ;;
  mkdir_fail_marker) if [ "$cmd" = "mkdir" ]; then echo "[Fail] marker failure"; exit 0; fi ;;
  send_fail_marker) if [ "$cmd" = "send" ]; then echo "[Fail] marker failure"; exit 0; fi ;;
  ftpget_fail_marker) case " $* " in *" -s "*) echo "[Fail] copy marker"; exit 0 ;; esac ;;
  sandbox_fail_marker) case " $* " in *" -M "*) echo "[Fail] sandbox marker" >&2; exit 0 ;; esac ;;
  sandbox_exists_marker) case " $* " in *" -M "*) echo "[Fail] File exists"; exit 1 ;; esac ;;
  mkdir_fail) [ "$cmd" = "mkdir" ] && exit 1 ;;
  send_fail) [ "$cmd" = "send" ] && exit 1 ;;
  ps_fail) [ "$cmd" = "ps" ] && exit 1 ;;
  ps_missing) if [ "$cmd" = "ps" ]; then echo init; exit 0; fi ;;
  ps_start)
    if [ "$cmd" = "aa" ]; then : > "$(dirname "$0")/started"; exit 0; fi
    if [ "$cmd" = "ps" ]; then
      if [ -f "$(dirname "$0")/started" ]; then echo "/system/bin/bftpd -D -p 9021 -S"; else echo init; fi
      exit 0
    fi ;;
  aa_fail)
    if [ "$cmd" = "aa" ]; then exit 1; fi
    if [ "$cmd" = "ps" ]; then echo init; exit 0; fi ;;
  sandbox_exists)
    case " $* " in *" -M "*) echo "File exists" >&2; exit 1 ;; esac ;;
  sandbox_error)
    case " $* " in *" -M "*) echo "permission denied" >&2; exit 1 ;; esac ;;
  copy_fail)
    case " $* " in *" -s "*) echo "copy failed" >&2; exit 1 ;; esac ;;
esac
if [ "$cmd" = "ps" ]; then echo "/system/bin/bftpd -D -p 9021 -S"; fi
exit 0
"#;

    #[cfg(unix)]
    fn fake_hdc(dir: &TempDir) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.path().join("fake-hdc");
        std::fs::write(&path, FAKE_HDC_SCRIPT).expect("write fake hdc");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("chmod fake hdc");
        path
    }

    #[cfg(windows)]
    fn fake_hdc(dir: &TempDir) -> PathBuf {
        let path = dir.path().join("fake-hdc.cmd");
        std::fs::write(&path, FAKE_HDC_SCRIPT.replace('\n', "\r\n")).expect("write fake hdc");
        path
    }

    /// UT: staging helpers reject error markers even when hdc exits zero.
    #[tokio::test]
    async fn stage_helpers_reject_error_markers_on_zero_exit() {
        let dir = TempDir::new().expect("tempdir");
        let hdc = fake_hdc(&dir);
        let source = dir.path().join("asset.txt");
        std::fs::write(&source, b"x").expect("write source");

        let mkdir = stage_ohos_file_to_session_cache(
            &hdc,
            Some("mkdir_fail_marker"),
            &source,
            Path::new("asset.txt"),
        )
        .await
        .expect_err("mkdir marker must fail")
        .to_string();
        assert!(
            mkdir.contains("Failed to create OHOS staging directory"),
            "{mkdir}"
        );
        assert!(mkdir.contains("[Fail]"), "{mkdir}");

        let send = stage_ohos_file_to_session_cache(
            &hdc,
            Some("send_fail_marker"),
            &source,
            Path::new("asset.txt"),
        )
        .await
        .expect_err("send marker must fail")
        .to_string();
        assert!(send.contains("Failed to stage OHOS file"), "{send}");
        assert!(send.contains("[Fail]"), "{send}");

        let staged = dir.path().join("staged.txt");
        let sandbox = Path::new("/data/storage/el2/base/files/dx/asset.txt");
        let copy = copy_ohos_staged_file_to_sandbox(
            &hdc,
            Some("ftpget_fail_marker"),
            "com.example.app",
            &staged,
            sandbox,
        )
        .await
        .expect_err("ftpget marker must fail")
        .to_string();
        assert!(copy.contains("Failed to copy OHOS staged asset"), "{copy}");
        assert!(copy.contains("[Fail]"), "{copy}");

        let sandbox_dir = ensure_ohos_sandbox_dir(&hdc, Some("sandbox_fail_marker"), sandbox)
            .await
            .expect_err("sandbox marker must fail")
            .to_string();
        assert!(
            sandbox_dir.contains("Failed to create OpenHarmony sandbox directory"),
            "{sandbox_dir}"
        );
        assert!(sandbox_dir.contains("[Fail]"), "{sandbox_dir}");
    }

    /// UT: sandbox mkdir accepts File exists markers even on non-zero exit.
    #[tokio::test]
    async fn sandbox_dir_accepts_file_exists_marker() {
        let dir = TempDir::new().expect("tempdir");
        let hdc = fake_hdc(&dir);
        let sandbox = Path::new("/data/storage/el2/base/files/dx/asset.txt");
        ensure_ohos_sandbox_dir(&hdc, Some("sandbox_exists_marker"), sandbox)
            .await
            .expect("[Fail] File exists must be accepted");
        let error = ensure_ohos_sandbox_dir(&hdc, Some("sandbox_fail_marker"), sandbox)
            .await
            .expect_err("plain [Fail] marker must fail")
            .to_string();
        assert!(
            error.contains("Failed to create OpenHarmony sandbox directory"),
            "{error}"
        );
    }

    /// UT: send failures use the generic staging wording.
    #[tokio::test]
    async fn staging_error_wording_is_generic() {
        let dir = TempDir::new().expect("tempdir");
        let hdc = fake_hdc(&dir);
        let source = dir.path().join("asset.txt");
        std::fs::write(&source, b"x").expect("write source");
        let error = stage_ohos_file_to_session_cache(
            &hdc,
            Some("send_fail"),
            &source,
            Path::new("asset.txt"),
        )
        .await
        .expect_err("send failure must surface")
        .to_string();
        assert!(error.contains("Failed to stage OHOS file"), "{error}");
        assert!(!error.contains("hotreloaded"), "{error}");
    }

    #[tokio::test]
    async fn ohos_stage_helpers_with_fake_hdc() {
        let dir = TempDir::new().expect("tempdir");
        let hdc = fake_hdc(&dir);
        let source = dir.path().join("libfoo-patch.so");
        std::fs::write(&source, b"patch").expect("write source");

        let staged = stage_ohos_file_to_session_cache(
            &hdc,
            Some("ok"),
            &source,
            Path::new("libfoo-patch.so"),
        )
        .await
        .expect("session cache staging should succeed");
        assert!(staged.ends_with("libfoo-patch.so"), "{staged:?}");

        let mkdir_error = stage_ohos_file_to_session_cache(
            &hdc,
            Some("mkdir_fail"),
            &source,
            Path::new("libfoo-patch.so"),
        )
        .await
        .expect_err("mkdir failure should surface")
        .to_string();
        assert!(
            mkdir_error.contains("Failed to create OHOS staging directory"),
            "{mkdir_error}"
        );

        let send_error = stage_ohos_file_to_session_cache(
            &hdc,
            Some("send_fail"),
            &source,
            Path::new("libfoo-patch.so"),
        )
        .await
        .expect_err("send failure should surface")
        .to_string();
        assert!(
            send_error.contains("Failed to stage OHOS file"),
            "{send_error}"
        );

        let sandbox = stage_ohos_file_to_sandbox(
            &hdc,
            Some("ok"),
            "com.example.app",
            &source,
            Path::new("libfoo-patch.so"),
        )
        .await
        .expect("sandbox staging should succeed");
        assert_eq!(sandbox, "/data/storage/el2/base/files/dx/libfoo-patch.so");

        let no_name = stage_ohos_file_to_sandbox(
            &hdc,
            Some("ok"),
            "com.example.app",
            &source,
            Path::new("/"),
        )
        .await
        .expect_err("missing bundled file name should fail")
        .to_string();
        assert!(
            no_name.contains("Failed to determine OHOS staged file name"),
            "{no_name}"
        );
    }

    #[tokio::test]
    async fn ohos_bftpd_helper_with_fake_hdc() {
        let dir = TempDir::new().expect("tempdir");
        let hdc = fake_hdc(&dir);

        ensure_ohos_bftpd(&hdc, Some("ok"), "com.example.app")
            .await
            .expect("already running bftpd should return Ok");
        ensure_ohos_bftpd(&hdc, Some("ps_start"), "com.example.app")
            .await
            .expect("bftpd should start and be confirmed");

        let ps_error = ensure_ohos_bftpd(&hdc, Some("ps_fail"), "com.example.app")
            .await
            .expect_err("ps failure should surface")
            .to_string();
        assert!(
            ps_error.contains("Failed to inspect OpenHarmony processes"),
            "{ps_error}"
        );

        let start_error = ensure_ohos_bftpd(&hdc, Some("aa_fail"), "com.example.app")
            .await
            .expect_err("aa process failure should surface")
            .to_string();
        assert!(
            start_error.contains("hdc shell aa process -p bftpd"),
            "{start_error}"
        );

        let not_started = ensure_ohos_bftpd(&hdc, Some("ps_missing"), "com.example.app")
            .await
            .expect_err("missing bftpd should time out")
            .to_string();
        assert!(
            not_started.contains("bftpd did not start in time"),
            "{not_started}"
        );
    }

    #[tokio::test]
    async fn ohos_sandbox_dir_and_copy_with_fake_hdc() {
        let dir = TempDir::new().expect("tempdir");
        let hdc = fake_hdc(&dir);
        let staged = dir.path().join("staged.so");
        let sandbox = Path::new("/data/storage/el2/base/files/dx/libfoo.so");

        ensure_ohos_sandbox_dir(&hdc, Some("ok"), sandbox)
            .await
            .expect("sandbox mkdir should succeed");
        ensure_ohos_sandbox_dir(&hdc, Some("sandbox_exists"), sandbox)
            .await
            .expect("File exists should be accepted");

        let dir_error = ensure_ohos_sandbox_dir(&hdc, Some("sandbox_error"), sandbox)
            .await
            .expect_err("sandbox mkdir failure should surface")
            .to_string();
        assert!(
            dir_error.contains("Failed to create OpenHarmony sandbox directory"),
            "{dir_error}"
        );

        copy_ohos_staged_file_to_sandbox(&hdc, Some("ok"), "com.example.app", &staged, sandbox)
            .await
            .expect("copy to sandbox should succeed");

        let copy_error = copy_ohos_staged_file_to_sandbox(
            &hdc,
            Some("copy_fail"),
            "com.example.app",
            &staged,
            sandbox,
        )
        .await
        .expect_err("ftpget failure should surface")
        .to_string();
        assert!(
            copy_error.contains("Failed to copy OHOS staged asset"),
            "{copy_error}"
        );
    }
}
