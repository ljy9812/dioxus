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
/// Environment variable overriding the device-side `bftpd` port.
pub(crate) const DIOXUS_OHOS_BFTPD_PORT: &str = "DIOXUS_OHOS_BFTPD_PORT";
/// Default total timeout waiting for `bftpd` to appear in `ps -ef`.
pub(crate) const OHOS_BFTPD_START_TIMEOUT: Duration = Duration::from_secs(5);
/// Default initial polling interval for bftpd startup confirmation.
pub(crate) const OHOS_BFTPD_POLL_INTERVAL: Duration = Duration::from_millis(200);
/// Upper bound for the bftpd polling backoff interval.
pub(crate) const OHOS_BFTPD_POLL_MAX_INTERVAL: Duration = Duration::from_secs(1);
/// Environment variable overriding the bftpd startup timeout in milliseconds.
pub(crate) const OHOS_BFTPD_TIMEOUT_ENV: &str = "DIOXUS_OHOS_BFTPD_TIMEOUT_MS";
/// Want parameter key carrying CLI arguments to the OpenHarmony ability.
pub(crate) const OHOS_WANT_ARGS_KEY: &str = "dioxus.args";
/// Host and device port forwarded with `hdc fport` for the OpenHarmony debugger.
pub(crate) const OHOS_DEBUGGER_HOST_PORT: u16 = 10086;
/// Environment variable overriding the debugger host/device port.
pub(crate) const DIOXUS_OHOS_DEBUGGER_HOST_PORT: &str = "DIOXUS_OHOS_DEBUGGER_HOST_PORT";
/// Device directory holding the pushed `lldb-server` binary.
pub(crate) const OHOS_DEBUGGER_DEVICE_DIR: &str = "/data/local/tmp/dx";
/// Device path of the pushed `lldb-server` binary.
pub(crate) const OHOS_DEBUGGER_DEVICE_LLDB_SERVER: &str = "/data/local/tmp/dx/lldb-server";

/// Resolve a port from an environment variable with a default fallback.
///
/// `None` or a blank value returns `default` silently. A trimmed value in
/// `1..=65535` is used as the port. Anything else (zero, negative, overflow
/// or non-numeric) emits `invalid {env_name}={raw}; using default {default}`
/// through `warn` and returns `default`.
pub(crate) fn resolve_ohos_port_with(
    default: u16,
    env_name: &str,
    get: &dyn Fn(&str) -> Option<String>,
    warn: &mut dyn FnMut(&str),
) -> u16 {
    let Some(raw) = get(env_name) else {
        return default;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return default;
    }
    match trimmed.parse::<u16>() {
        Ok(port) if port != 0 => port,
        _ => {
            warn(&format!(
                "invalid {env_name}={raw}; using default {default}"
            ));
            default
        }
    }
}

/// Resolve the device-side `bftpd` port using the provided environment lookup.
pub(crate) fn ohos_bftpd_port_with(
    get: &dyn Fn(&str) -> Option<String>,
    warn: &mut dyn FnMut(&str),
) -> u16 {
    resolve_ohos_port_with(OHOS_BFTPD_PORT, DIOXUS_OHOS_BFTPD_PORT, get, warn)
}

/// Resolve the OpenHarmony debugger host/device port from the environment.
pub(crate) fn ohos_debugger_host_port_with(
    get: &dyn Fn(&str) -> Option<String>,
    warn: &mut dyn FnMut(&str),
) -> u16 {
    resolve_ohos_port_with(
        OHOS_DEBUGGER_HOST_PORT,
        DIOXUS_OHOS_DEBUGGER_HOST_PORT,
        get,
        warn,
    )
}

/// Resolve the device-side `bftpd` port from the process environment.
pub(crate) fn ohos_bftpd_port() -> u16 {
    let mut warn = |message: &str| tracing::warn!("{message}");
    ohos_bftpd_port_with(&|key| std::env::var(key).ok(), &mut warn)
}

/// Resolve the debugger host/device port from the process environment.
pub(crate) fn ohos_debugger_host_port() -> u16 {
    let mut warn = |message: &str| tracing::warn!("{message}");
    ohos_debugger_host_port_with(&|key| std::env::var(key).ok(), &mut warn)
}

/// Normalize a host-style directory and a device-relative name into a device
/// path using `/` separators.
///
/// Backslashes in both `dir` and `name` are replaced with `/`, repeated `/`
/// collapse, trailing `/` on `dir` (except the root `/`) and leading `/` on
/// `name` are stripped. An empty `name` returns the normalized `dir`.
pub(crate) fn ohos_device_path(dir: &Path, name: &str) -> String {
    let normalize = |value: &str| -> String {
        let mut normalized = String::with_capacity(value.len());
        let mut previous_slash = false;
        for ch in value.chars() {
            let ch = if ch == '\\' { '/' } else { ch };
            if ch == '/' {
                if previous_slash {
                    continue;
                }
                previous_slash = true;
            } else {
                previous_slash = false;
            }
            normalized.push(ch);
        }
        normalized
    };

    let raw_dir = normalize(&dir.to_string_lossy());
    let trimmed_dir = raw_dir.trim_end_matches('/');
    let base = if trimmed_dir.is_empty() {
        if raw_dir.starts_with('/') {
            "/"
        } else {
            ""
        }
    } else {
        trimmed_dir
    };
    let name = normalize(name);
    let name = name.trim_start_matches('/');
    if name.is_empty() {
        return base.to_string();
    }
    match base {
        "" => name.to_string(),
        "/" => format!("/{name}"),
        _ => format!("{base}/{name}"),
    }
}

/// Device path where a staged hot-patch artifact is stored on device.
///
/// Derived from `dioxus_cli_config::ohos_asset_override_dir()` and normalized
/// with [`ohos_device_path`].
pub(crate) fn ohos_staged_patch_target(name: &str) -> String {
    ohos_device_path(&dioxus_cli_config::ohos_asset_override_dir(), name)
}

/// Copy `envs` and append the asset override directory env when it is missing.
///
/// The value is the normalized `asset_override_dir` (`\`→`/`, no trailing `/`
/// except root). An existing entry with the same key is preserved untouched and
/// `DIOXUS_OHOS_SESSION_CACHE_DIR` is never injected.
pub(crate) fn ohos_env_with_override_dirs(
    envs: &[(String, String)],
    asset_override_dir: &Path,
) -> Vec<(String, String)> {
    let mut result = envs.to_vec();
    let key = dioxus_cli_config::OHOS_ASSET_OVERRIDE_DIR_ENV;
    if !result.iter().any(|(name, _)| name == key) {
        result.push((key.to_string(), ohos_device_path(asset_override_dir, "")));
    }
    result
}

/// Commands that remove the devserver `rport` when a launch plan fails midway.
pub(crate) fn ohos_open_rollback_plan(device: Option<&str>, port: u16) -> Vec<Vec<String>> {
    let mut args = ohos_hdc_target_args(device);
    args.extend([
        "rport".to_string(),
        "rm".to_string(),
        format!("tcp:{port}"),
        format!("tcp:{port}"),
    ]);
    vec![args]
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
///
/// The plan establishes the devserver `rport`, then for every non-empty directory in
/// `remote_env_dirs` creates it with `mkdir -p` and sends `env_file` to its
/// `.env`; device paths are normalized with [`ohos_device_path`] and empty
/// directory entries are skipped. Finally it force-stops the app, installs the
/// HAP and starts the ability with any encoded want args.
pub(crate) fn ohos_open_command_plan(
    device: Option<&str>,
    application_id: &str,
    port: u16,
    hap_path: &Path,
    env_file: &Path,
    remote_env_dirs: &[PathBuf],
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

    let mut commands = vec![command(&[
        "rport".to_string(),
        format!("tcp:{port}"),
        format!("tcp:{port}"),
    ])];
    let env_source = env_file.display().to_string();
    for dir in remote_env_dirs {
        let dir = ohos_device_path(dir, "");
        if dir.is_empty() {
            continue;
        }
        let env_target = ohos_device_path(Path::new(&dir), ".env");
        commands.push(command(&[
            "shell".to_string(),
            "mkdir".to_string(),
            "-p".to_string(),
            dir,
        ]));
        commands.push(command(&[
            "file".to_string(),
            "send".to_string(),
            env_source.clone(),
            env_target,
        ]));
    }
    commands.push(command(&ohos_force_stop_args(application_id)));
    commands.push(command(&[
        "install".to_string(),
        "-r".to_string(),
        hap_path.display().to_string(),
    ]));
    commands.push(command(&start_parts));
    commands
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
/// [`OHOS_DEBUGGER_DEVICE_LLDB_SERVER`], `chmod 755` it and forward the
/// resolved debugger host port with `fport`.
pub(crate) fn ohos_debugger_attach_plan(
    url_scheme: &str,
    device: Option<&str>,
    pid: u32,
    lldb_server: &Path,
) -> OhosDebuggerPlan {
    ohos_debugger_attach_plan_with_port(
        url_scheme,
        device,
        pid,
        lldb_server,
        ohos_debugger_host_port(),
    )
}

/// Build the debugger attach plan using an explicit host port.
pub(crate) fn ohos_debugger_attach_plan_with_port(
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
    let port = host_port;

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

/// Push `source` to the device staging directory, returning the staged path.
///
/// The staging directory comes from `dioxus_cli_config::ohos_remote_staging_dir()`
/// and the target path is normalized with [`ohos_device_path`]; its parent is
/// created with `mkdir -p` before the `file send`.
pub(crate) async fn stage_ohos_file_to_session_cache(
    hdc: &Path,
    device: Option<&str>,
    source: &Path,
    bundled_name: &Path,
) -> Result<PathBuf> {
    let staging_dir = dioxus_cli_config::ohos_remote_staging_dir();
    let staged_path = ohos_device_path(&staging_dir, &bundled_name.to_string_lossy());
    let staged_target = PathBuf::from(&staged_path);
    let target_args = ohos_hdc_target_args(device);

    if let Some((parent, _)) = staged_path.rsplit_once('/') {
        if !parent.is_empty() {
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
    }

    let send = Command::new(hdc)
        .args(&target_args)
        .arg("file")
        .arg("send")
        .arg(source)
        .arg(&staged_path)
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
    copy_ohos_staged_file_to_sandbox_with_port(
        hdc,
        device,
        application_id,
        staged_source,
        sandbox_target,
        ohos_bftpd_port(),
    )
    .await
}

/// Copy a staged file into the app sandbox using an explicit bftpd port.
pub(crate) async fn copy_ohos_staged_file_to_sandbox_with_port(
    hdc: &Path,
    device: Option<&str>,
    application_id: &str,
    staged_source: &Path,
    sandbox_target: &Path,
    bftpd_port: u16,
) -> Result<()> {
    let config =
        OhosBftpdPollConfig::from_env_timeout_with_port(|key| std::env::var(key).ok(), bftpd_port);
    ensure_ohos_bftpd_with(hdc, device, application_id, config).await?;
    let target_args = ohos_hdc_target_args(device);

    let parent = sandbox_target
        .parent()
        .context("Missing OHOS sandbox asset parent directory")?;
    ensure_ohos_sandbox_dir_with_port(hdc, device, parent, bftpd_port).await?;

    let copy = Command::new(hdc)
        .args(&target_args)
        .arg("shell")
        .arg("ftpget")
        .arg("-p")
        .arg(bftpd_port.to_string())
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

/// Polling configuration for confirming that `bftpd` has started.
///
/// Defaults to a 5 second total timeout with exponential backoff from 200ms up
/// to 1 second; [`OhosBftpdPollConfig::from_env_timeout_with_port`] can
/// override the timeout via [`OHOS_BFTPD_TIMEOUT_ENV`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OhosBftpdPollConfig {
    /// Total time to wait for `bftpd` to appear in `ps -ef`.
    pub(crate) total_timeout: Duration,
    /// Initial delay between `ps -ef` polls; doubles after each retry.
    pub(crate) initial_interval: Duration,
    /// Upper bound for the backoff interval.
    pub(crate) max_interval: Duration,
    /// Device-side port `bftpd` listens on and `ftpget` connects to.
    pub(crate) bftpd_port: u16,
}

impl Default for OhosBftpdPollConfig {
    fn default() -> Self {
        Self {
            total_timeout: OHOS_BFTPD_START_TIMEOUT,
            initial_interval: OHOS_BFTPD_POLL_INTERVAL,
            max_interval: OHOS_BFTPD_POLL_MAX_INTERVAL,
            bftpd_port: OHOS_BFTPD_PORT,
        }
    }
}

impl OhosBftpdPollConfig {
    /// Read only the bftpd startup timeout from the environment and use `bftpd_port`.
    ///
    /// The port environment variable is not read, so an invalid
    /// [`DIOXUS_OHOS_BFTPD_PORT`] cannot emit a duplicate warning when the
    /// caller already resolved an explicit port.
    pub(crate) fn from_env_timeout_with_port(
        get: impl Fn(&str) -> Option<String>,
        bftpd_port: u16,
    ) -> Self {
        let mut config = Self::default();
        config.apply_timeout_env(&get);
        config.bftpd_port = bftpd_port;
        config
    }

    /// Apply the trimmed positive millisecond timeout override, if any.
    fn apply_timeout_env(&mut self, get: &impl Fn(&str) -> Option<String>) {
        if let Some(value) = get(OHOS_BFTPD_TIMEOUT_ENV) {
            if let Ok(millis) = value.trim().parse::<u64>() {
                if millis > 0 {
                    self.total_timeout = Duration::from_millis(millis);
                }
            }
        }
    }
}

/// Start `bftpd` in the OpenHarmony app and poll until it is visible in `ps -ef`.
///
/// The initial `ps -ef` check is strict: command failures or error markers bail
/// immediately. After `aa process` starts `bftpd`, the loop polls with
/// exponential backoff until `config.total_timeout`; polling `ps` command spawn
/// errors still bail immediately, while non-zero exits or error markers during
/// polling are treated as not-yet-ready until the timeout. Timeout errors
/// include the last `ps` output.
pub(crate) async fn ensure_ohos_bftpd_with(
    hdc: &Path,
    device: Option<&str>,
    application_id: &str,
    config: OhosBftpdPollConfig,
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
    let mut last_output = format!("{stdout}{stderr}");
    if ohos_ps_output_is_error(success, &last_output) {
        bail!("Failed to inspect OpenHarmony processes: {stdout}{stderr}");
    }
    if ohos_bftpd_process_running_for_port(&last_output, config.bftpd_port) {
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
        .arg(format!("/system/bin/bftpd -D -p {}", config.bftpd_port))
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

    let started = tokio::time::Instant::now();
    let mut interval = config.initial_interval;
    let max_interval = config.max_interval.max(config.initial_interval);
    loop {
        let remaining = config.total_timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            break;
        }
        tokio::time::sleep(interval.min(remaining)).await;
        let (success, stdout, stderr) = check_ps().await?;
        last_output = format!("{stdout}{stderr}");
        if !ohos_ps_output_is_error(success, &last_output)
            && ohos_bftpd_process_running_for_port(&last_output, config.bftpd_port)
        {
            return Ok(());
        }
        interval = interval.saturating_mul(2).min(max_interval);
    }
    bail!("bftpd did not start in time; ps output: {last_output}");
}

pub(crate) async fn ensure_ohos_sandbox_dir_with_port(
    hdc: &Path,
    device: Option<&str>,
    dir: &Path,
    bftpd_port: u16,
) -> Result<()> {
    let target_args = ohos_hdc_target_args(device);
    let create = Command::new(hdc)
        .args(&target_args)
        .arg("shell")
        .arg("ftpget")
        .arg("-p")
        .arg(bftpd_port.to_string())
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

/// Test-only configuration constructors reading the port environment too.
#[cfg(test)]
impl OhosBftpdPollConfig {
    /// Read the bftpd startup timeout and port from the environment using `get`.
    ///
    /// A trimmed positive millisecond value for [`OHOS_BFTPD_TIMEOUT_ENV`]
    /// overrides `total_timeout`; empty, whitespace, zero, negative, overflow
    /// or unparseable values fall back to the defaults. The port is resolved
    /// through [`ohos_bftpd_port_with`] (invalid values warn through `warn`).
    /// Intervals stay at their defaults.
    pub(crate) fn from_env_with(
        get: impl Fn(&str) -> Option<String>,
        warn: &mut dyn FnMut(&str),
    ) -> Self {
        let mut config = Self::default();
        config.apply_timeout_env(&get);
        config.bftpd_port = ohos_bftpd_port_with(&get, warn);
        config
    }

    /// Read the bftpd startup timeout and port from the environment.
    pub(crate) fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut warn = |message: &str| tracing::warn!("{message}");
        Self::from_env_with(get, &mut warn)
    }
}

/// Test-only wrappers that resolve the configured ports from the environment.
#[cfg(test)]
pub(crate) fn ohos_bftpd_process_running(ps_output: &str) -> bool {
    ohos_bftpd_process_running_for_port(ps_output, ohos_bftpd_port())
}

/// Test-only wrapper that starts `bftpd` with the environment timeout/port.
#[cfg(test)]
pub(crate) async fn ensure_ohos_bftpd(
    hdc: &Path,
    device: Option<&str>,
    application_id: &str,
) -> Result<()> {
    ensure_ohos_bftpd_with(
        hdc,
        device,
        application_id,
        OhosBftpdPollConfig::from_env(|key| std::env::var(key).ok()),
    )
    .await
}

/// Test-only wrapper that creates a sandbox directory on the configured port.
#[cfg(test)]
pub(crate) async fn ensure_ohos_sandbox_dir(
    hdc: &Path,
    device: Option<&str>,
    dir: &Path,
) -> Result<()> {
    ensure_ohos_sandbox_dir_with_port(hdc, device, dir, ohos_bftpd_port()).await
}

#[cfg(test)]
mod tests;
