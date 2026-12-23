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
            let high = hex_nibble(high_byte)
                .ok_or_else(|| anyhow::anyhow!("invalid OHOS want args encoding: bad hex digit"))?;
            let low = hex_nibble(low_byte)
                .ok_or_else(|| anyhow::anyhow!("invalid OHOS want args encoding: bad hex digit"))?;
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

/// UT: bftpd polling defaults and environment override parsing.
#[test]
fn ohos_bftpd_poll_config_defaults_and_env_parsing() {
    let defaults = OhosBftpdPollConfig::default();
    assert_eq!(defaults.total_timeout, OHOS_BFTPD_START_TIMEOUT);
    assert_eq!(defaults.initial_interval, OHOS_BFTPD_POLL_INTERVAL);
    assert_eq!(defaults.max_interval, OHOS_BFTPD_POLL_MAX_INTERVAL);
    assert_eq!(defaults.bftpd_port, OHOS_BFTPD_PORT);
    assert_eq!(OHOS_BFTPD_START_TIMEOUT, Duration::from_secs(5));
    assert_eq!(OHOS_BFTPD_POLL_INTERVAL, Duration::from_millis(200));
    assert_eq!(OHOS_BFTPD_POLL_MAX_INTERVAL, Duration::from_secs(1));
    assert_eq!(OHOS_BFTPD_TIMEOUT_ENV, "DIOXUS_OHOS_BFTPD_TIMEOUT_MS");

    let config = OhosBftpdPollConfig::from_env(|key| {
        (key == OHOS_BFTPD_TIMEOUT_ENV).then(|| "1500".to_string())
    });
    assert_eq!(config.total_timeout, Duration::from_millis(1500));
    assert_eq!(config.initial_interval, OHOS_BFTPD_POLL_INTERVAL);
    assert_eq!(config.max_interval, OHOS_BFTPD_POLL_MAX_INTERVAL);

    let config = OhosBftpdPollConfig::from_env(|_| Some(" 250 ".to_string()));
    assert_eq!(config.total_timeout, Duration::from_millis(250));

    for invalid in [
        "",
        "   ",
        "0",
        "-5",
        "abc",
        "999999999999999999999999999999",
    ] {
        let config = OhosBftpdPollConfig::from_env(|_| Some(invalid.to_string()));
        assert_eq!(
            config.total_timeout, OHOS_BFTPD_START_TIMEOUT,
            "{invalid:?}"
        );
    }
    assert_eq!(
        OhosBftpdPollConfig::from_env(|_| None).total_timeout,
        OHOS_BFTPD_START_TIMEOUT
    );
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
    let source = include_str!("../ohos_deploy.rs");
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

/// UT: command plan with a single env dir keeps six commands and no want parameters.
#[test]
fn open_plan_with_single_env_dir_keeps_six_commands() {
    let plan = ohos_open_command_plan(
        None,
        "com.example.app",
        8080,
        Path::new("/tmp/app.hap"),
        Path::new("/tmp/.env"),
        &[PathBuf::from("/data/local/tmp/dx")],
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

/// UT: the default host plan sends `.env` to both possible device session dirs.
#[test]
fn open_plan_sends_env_to_both_default_session_dirs() {
    let dirs = dioxus_cli_config::resolve_ohos_planned_env_dirs(None);
    assert_eq!(
        dirs,
        vec![
            PathBuf::from(dioxus_cli_config::OHOS_SESSION_CACHE_FALLBACK_DIR),
            PathBuf::from(dioxus_cli_config::OHOS_SESSION_CACHE_DIR),
        ]
    );
    let plan = ohos_open_command_plan(
        None,
        "com.example.app",
        8080,
        Path::new("/tmp/app.hap"),
        Path::new("/tmp/.env"),
        &dirs,
        &[],
    );
    assert_eq!(plan.len(), 8);
    assert_eq!(
        plan[1],
        vec![
            "shell",
            "mkdir",
            "-p",
            "/data/storage/el2/base/files/dx/session"
        ]
    );
    assert_eq!(
        plan[2],
        vec![
            "file",
            "send",
            "/tmp/.env",
            "/data/storage/el2/base/files/dx/session/.env"
        ]
    );
    assert_eq!(plan[3], vec!["shell", "mkdir", "-p", "/data/local/tmp/dx"]);
    assert_eq!(
        plan[4],
        vec!["file", "send", "/tmp/.env", "/data/local/tmp/dx/.env"]
    );
    assert_eq!(plan[5].join(" "), "shell aa force-stop com.example.app");
    assert_eq!(plan[6].join(" "), "install -r /tmp/app.hap");
    assert_eq!(
        plan[7].join(" "),
        "shell aa start -a EntryAbility -b com.example.app"
    );
    assert!(plan.iter().flatten().all(|arg| !arg.contains('\\')));
}

/// UT: remote paths in the open plan are normalized to `/` separators.
#[test]
fn ohos_open_command_plan_normalizes_remote_paths() {
    let plan = ohos_open_command_plan(
        None,
        "com.example.app",
        8080,
        Path::new("/tmp/app.hap"),
        Path::new("/tmp/.env"),
        &[PathBuf::from(r"\data\local\tmp\dx\")],
        &[],
    );
    assert_eq!(plan.len(), 6);
    assert_eq!(plan[1], vec!["shell", "mkdir", "-p", "/data/local/tmp/dx"]);
    assert_eq!(
        plan[2],
        vec!["file", "send", "/tmp/.env", "/data/local/tmp/dx/.env"]
    );
    assert!(plan.iter().flatten().all(|arg| !arg.contains('\\')));

    let boundary = ohos_open_command_plan(
        None,
        "com.example.app",
        8080,
        Path::new("/tmp/app.hap"),
        Path::new("/tmp/.env"),
        &[PathBuf::from("/"), PathBuf::from("")],
        &[],
    );
    assert_eq!(boundary.len(), 6);
    assert_eq!(boundary[1], vec!["shell", "mkdir", "-p", "/"]);
    assert_eq!(boundary[2], vec!["file", "send", "/tmp/.env", "/.env"]);
    assert!(boundary.iter().flatten().all(|arg| !arg.is_empty()));
    assert!(boundary.iter().flatten().all(|arg| !arg.contains("//")));
}

/// UT: device path normalization handles Windows separators and empty components.
#[test]
fn ohos_device_path_normalizes_windows_and_empty_components() {
    assert_eq!(
        ohos_device_path(Path::new(r"\data\storage\el2\base\files\dx\"), "lib.so"),
        "/data/storage/el2/base/files/dx/lib.so"
    );
    assert_eq!(
        ohos_device_path(Path::new("/a/b/"), "/c d.so"),
        "/a/b/c d.so"
    );
    assert_eq!(ohos_device_path(Path::new("/a//b"), "x"), "/a/b/x");
    assert_eq!(ohos_device_path(Path::new("/a/b/"), ""), "/a/b");
    assert_eq!(ohos_device_path(Path::new("/"), ""), "/");
    assert_eq!(ohos_device_path(Path::new("/a"), r"\b\c.so"), "/a/b/c.so");
    assert_eq!(ohos_device_path(Path::new(""), "x"), "x");
    assert_eq!(ohos_device_path(Path::new(""), ""), "");
}

/// UT: the rollback plan removes the devserver `rport`, honoring a device selector.
#[test]
fn ohos_open_rollback_plan_removes_devserver_port() {
    assert_eq!(
        ohos_open_rollback_plan(None, 8080),
        vec![vec![
            "rport".to_string(),
            "rm".to_string(),
            "tcp:8080".to_string(),
            "tcp:8080".to_string(),
        ]]
    );
    assert_eq!(
        ohos_open_rollback_plan(Some("SERIAL"), 10086),
        vec![vec![
            "-t".to_string(),
            "SERIAL".to_string(),
            "rport".to_string(),
            "rm".to_string(),
            "tcp:10086".to_string(),
            "tcp:10086".to_string(),
        ]]
    );
}

/// UT: asset override env injection adds only the missing key.
#[test]
fn ohos_env_with_override_dirs_injects_missing_keys_only() {
    let injected = ohos_env_with_override_dirs(&[], Path::new("/data/storage/el2/base/files/dx/"));
    assert_eq!(
        injected,
        vec![(
            dioxus_cli_config::OHOS_ASSET_OVERRIDE_DIR_ENV.to_string(),
            "/data/storage/el2/base/files/dx".to_string()
        )]
    );
    assert!(injected
        .iter()
        .all(|(key, _)| { key != dioxus_cli_config::OHOS_SESSION_CACHE_DIR_ENV }));

    let existing = vec![
        (
            dioxus_cli_config::OHOS_ASSET_OVERRIDE_DIR_ENV.to_string(),
            "/user".to_string(),
        ),
        ("OTHER".to_string(), "1".to_string()),
    ];
    let preserved = ohos_env_with_override_dirs(&existing, Path::new("/ignored"));
    assert_eq!(preserved, existing);
    assert_eq!(
        preserved
            .iter()
            .filter(|(key, _)| key == dioxus_cli_config::OHOS_ASSET_OVERRIDE_DIR_ENV)
            .count(),
        1
    );

    let windows = ohos_env_with_override_dirs(&[], Path::new(r"C:\x\dx\"));
    assert_eq!(
        windows,
        vec![(
            dioxus_cli_config::OHOS_ASSET_OVERRIDE_DIR_ENV.to_string(),
            "C:/x/dx".to_string()
        )]
    );
}

/// UT: staged patch targets derive from the asset override dir and device path rules.
#[test]
fn ohos_staged_patch_target_uses_asset_override_dir() {
    assert_eq!(
        ohos_staged_patch_target("libfoo-patch.so"),
        ohos_device_path(
            &dioxus_cli_config::ohos_asset_override_dir(),
            "libfoo-patch.so"
        )
    );
    assert_eq!(
        ohos_device_path(
            &dioxus_cli_config::resolve_ohos_asset_override_dir(None),
            "libfoo-patch.so"
        ),
        "/data/storage/el2/base/files/dx/libfoo-patch.so"
    );
    let source = include_str!("../ohos_deploy.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    assert!(production.contains("ohos_asset_override_dir()"));
    assert!(!production.contains("/data/storage/el2/base/files/dx/{"));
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
        &[PathBuf::from("/data/local/tmp/dx")],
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
        &[PathBuf::from("/data/local/tmp/dx")],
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
        &[PathBuf::from("/data/local/tmp/dx")],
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
        &[PathBuf::from("/data/local/tmp/dx")],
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

    let lldb = Path::new("/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server");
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
    let lldb = Path::new("/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server");
    let plan = ohos_debugger_attach_plan("vscode", None, 4321, lldb);
    assert!(plan.setup_commands[3].contains(&format!("tcp:{}", OHOS_DEBUGGER_HOST_PORT)));
    assert!(plan
        .attach_url
        .contains(&format!("localhost:{}", OHOS_DEBUGGER_HOST_PORT)));

    let builder = include_str!("../builder.rs").replace("\r\n", "\n");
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

    let runner = include_str!("../../serve/runner.rs").replace("\r\n", "\n");
    let start = runner
        .find("async fn cleanup_ohos_port_forwards(")
        .expect("cleanup_ohos_port_forwards must exist");
    let rest = &runner[start..];
    let end = rest
        .find("\n    }\n")
        .map(|index| index + 7)
        .unwrap_or(rest.len());
    let body = &rest[..end];
    assert!(body.contains("ohos_debugger_host_port("), "{body}");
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
    let error = ohos_debugger_attach_plan_or_err("vscode", None, "com.example.app", "", server)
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
if /I "%mode%"=="ps_poll_fail" if /I "%cmd%"=="aa" goto ps_started
if /I "%mode%"=="ps_poll_fail" if /I "%cmd%"=="ps" goto ps_poll_fail_ps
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

:ps_poll_fail_ps
if exist "%~dp0started" exit /b 1
echo init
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
  ps_poll_fail)
    if [ "$cmd" = "aa" ]; then : > "$(dirname "$0")/started"; exit 0; fi
    if [ "$cmd" = "ps" ]; then
      if [ -f "$(dirname "$0")/started" ]; then exit 1; else echo init; exit 0; fi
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
    let error =
        stage_ohos_file_to_session_cache(&hdc, Some("send_fail"), &source, Path::new("asset.txt"))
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

    let staged =
        stage_ohos_file_to_session_cache(&hdc, Some("ok"), &source, Path::new("libfoo-patch.so"))
            .await
            .expect("session cache staging should succeed");
    let expected_staged = PathBuf::from(ohos_device_path(
        &dioxus_cli_config::ohos_remote_staging_dir(),
        "libfoo-patch.so",
    ));
    assert_eq!(staged, expected_staged);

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
    assert_eq!(sandbox, ohos_staged_patch_target("libfoo-patch.so"));
    assert_eq!(
        sandbox,
        ohos_device_path(
            &dioxus_cli_config::ohos_asset_override_dir(),
            "libfoo-patch.so"
        )
    );

    let no_name =
        stage_ohos_file_to_sandbox(&hdc, Some("ok"), "com.example.app", &source, Path::new("/"))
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
    let config = OhosBftpdPollConfig {
        total_timeout: Duration::from_millis(300),
        initial_interval: Duration::from_millis(10),
        max_interval: Duration::from_millis(20),
        bftpd_port: OHOS_BFTPD_PORT,
    };

    ensure_ohos_bftpd(&hdc, Some("ok"), "com.example.app")
        .await
        .expect("already running bftpd should return Ok");
    ensure_ohos_bftpd_with(&hdc, Some("ps_start"), "com.example.app", config)
        .await
        .expect("bftpd should start and be confirmed");

    let ps_error = ensure_ohos_bftpd_with(&hdc, Some("ps_fail"), "com.example.app", config)
        .await
        .expect_err("ps failure should surface")
        .to_string();
    assert!(
        ps_error.contains("Failed to inspect OpenHarmony processes"),
        "{ps_error}"
    );

    let start_error = ensure_ohos_bftpd_with(&hdc, Some("aa_fail"), "com.example.app", config)
        .await
        .expect_err("aa process failure should surface")
        .to_string();
    assert!(
        start_error.contains("hdc shell aa process -p bftpd"),
        "{start_error}"
    );

    let not_started = ensure_ohos_bftpd_with(&hdc, Some("ps_missing"), "com.example.app", config)
        .await
        .expect_err("missing bftpd should time out")
        .to_string();
    assert!(
        not_started.contains("bftpd did not start in time"),
        "{not_started}"
    );
}

/// UT: custom poll config retries until bftpd is confirmed.
#[tokio::test]
async fn ensure_ohos_bftpd_retries_until_confirmed_with_custom_config() {
    let dir = TempDir::new().expect("tempdir");
    let hdc = fake_hdc(&dir);
    let config = OhosBftpdPollConfig {
        total_timeout: Duration::from_millis(500),
        initial_interval: Duration::from_millis(10),
        max_interval: Duration::from_millis(20),
        bftpd_port: OHOS_BFTPD_PORT,
    };
    ensure_ohos_bftpd_with(&hdc, Some("ps_start"), "com.example.app", config)
        .await
        .expect("ps_start must be confirmed by polling");
    ensure_ohos_bftpd_with(&hdc, Some("ok"), "com.example.app", config)
        .await
        .expect("already running bftpd must return Ok");
}

/// UT: timeout errors include the last ps output.
#[tokio::test]
async fn ensure_ohos_bftpd_times_out_with_ps_output() {
    let dir = TempDir::new().expect("tempdir");
    let hdc = fake_hdc(&dir);
    let config = OhosBftpdPollConfig {
        total_timeout: Duration::from_millis(100),
        initial_interval: Duration::from_millis(10),
        max_interval: Duration::from_millis(20),
        bftpd_port: OHOS_BFTPD_PORT,
    };
    let error = ensure_ohos_bftpd_with(&hdc, Some("ps_missing"), "com.example.app", config)
        .await
        .expect_err("missing bftpd must time out")
        .to_string();
    assert!(error.contains("bftpd did not start in time"), "{error}");
    assert!(error.contains("init"), "{error}");
}

/// UT: zero total timeout bails immediately after the start attempt.
#[tokio::test]
async fn ohos_bftpd_poll_config_total_timeout_zero_bails_with_last_output() {
    let dir = TempDir::new().expect("tempdir");
    let hdc = fake_hdc(&dir);
    let config = OhosBftpdPollConfig {
        total_timeout: Duration::ZERO,
        initial_interval: Duration::from_millis(10),
        max_interval: Duration::from_millis(20),
        bftpd_port: OHOS_BFTPD_PORT,
    };
    let started = std::time::Instant::now();
    let error = ensure_ohos_bftpd_with(&hdc, Some("ps_missing"), "com.example.app", config)
        .await
        .expect_err("zero timeout must fail")
        .to_string();
    assert!(error.contains("bftpd did not start in time"), "{error}");
    assert!(error.contains("init"), "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "zero timeout must not sleep: {:?}",
        started.elapsed()
    );
}

/// UT: polling ps failures are treated as not-ready until timeout.
#[tokio::test]
async fn ensure_ohos_bftpd_polling_ps_failure_times_out() {
    let dir = TempDir::new().expect("tempdir");
    let hdc = fake_hdc(&dir);
    let config = OhosBftpdPollConfig {
        total_timeout: Duration::from_millis(200),
        initial_interval: Duration::from_millis(10),
        max_interval: Duration::from_millis(20),
        bftpd_port: OHOS_BFTPD_PORT,
    };
    let error = ensure_ohos_bftpd_with(&hdc, Some("ps_poll_fail"), "com.example.app", config)
        .await
        .expect_err("polling ps failure must time out")
        .to_string();
    assert!(error.contains("bftpd did not start in time"), "{error}");
    assert!(
        !error.contains("Failed to inspect OpenHarmony processes"),
        "{error}"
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

/// UT: unset or blank port environment values fall back to the default.
#[test]
fn resolve_ohos_port_with_defaults_on_none_and_empty() {
    let mut warnings = Vec::new();
    let mut warn = |message: &str| warnings.push(message.to_string());

    assert_eq!(
        resolve_ohos_port_with(9021, DIOXUS_OHOS_BFTPD_PORT, &|_| None, &mut warn),
        9021
    );
    assert_eq!(
        resolve_ohos_port_with(
            9021,
            DIOXUS_OHOS_BFTPD_PORT,
            &|_| Some(String::new()),
            &mut warn
        ),
        9021
    );
    assert_eq!(
        resolve_ohos_port_with(
            9021,
            DIOXUS_OHOS_BFTPD_PORT,
            &|_| Some("   ".into()),
            &mut warn
        ),
        9021
    );
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// UT: valid port environment values override the default without warnings.
#[test]
fn resolve_ohos_port_with_accepts_valid_port() {
    let mut warnings = Vec::new();
    let mut warn = |message: &str| warnings.push(message.to_string());
    for (raw, expected) in [("1", 1), ("9022", 9022), (" 65535 ", 65535)] {
        assert_eq!(
            resolve_ohos_port_with(
                9021,
                DIOXUS_OHOS_BFTPD_PORT,
                &|_| Some(raw.to_string()),
                &mut warn
            ),
            expected,
            "{raw:?}"
        );
    }
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// UT: zero and non-numeric port values warn and fall back to the default.
#[test]
fn resolve_ohos_port_with_rejects_zero_and_non_numeric_with_warning() {
    for raw in ["0", "abc", "-1", "65536"] {
        let mut warnings = Vec::new();
        let mut warn = |message: &str| warnings.push(message.to_string());
        assert_eq!(
            resolve_ohos_port_with(
                10086,
                DIOXUS_OHOS_DEBUGGER_HOST_PORT,
                &|_| Some(raw.to_string()),
                &mut warn
            ),
            10086,
            "{raw:?}"
        );
        assert_eq!(warnings.len(), 1, "{raw:?}");
        assert!(
            warnings[0].contains(&format!("invalid {DIOXUS_OHOS_DEBUGGER_HOST_PORT}={raw}"))
                && warnings[0].contains("using default 10086"),
            "{warnings:?}"
        );
    }
}

/// UT: the bftpd poll config reads the port environment variable.
#[test]
fn ohos_bftpd_poll_config_reads_port_env() {
    let mut warnings = Vec::new();
    let config = OhosBftpdPollConfig::from_env_with(
        |key| match key {
            DIOXUS_OHOS_BFTPD_PORT => Some("9022".to_string()),
            OHOS_BFTPD_TIMEOUT_ENV => Some("1500".to_string()),
            _ => None,
        },
        &mut |message| warnings.push(message.to_string()),
    );
    assert_eq!(config.bftpd_port, 9022);
    assert_eq!(config.total_timeout, Duration::from_millis(1500));
    assert_eq!(config.initial_interval, OHOS_BFTPD_POLL_INTERVAL);
    assert_eq!(config.max_interval, OHOS_BFTPD_POLL_MAX_INTERVAL);
    assert!(warnings.is_empty(), "{warnings:?}");

    let mut warnings = Vec::new();
    let config = OhosBftpdPollConfig::from_env_with(
        |key| (key == DIOXUS_OHOS_BFTPD_PORT).then(|| "not-a-port".to_string()),
        &mut |message| warnings.push(message.to_string()),
    );
    assert_eq!(config.bftpd_port, OHOS_BFTPD_PORT);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains(DIOXUS_OHOS_BFTPD_PORT), "{warnings:?}");
    assert_eq!(
        OhosBftpdPollConfig::from_env(|_| None).bftpd_port,
        OHOS_BFTPD_PORT
    );
}

/// UT: explicit-port config still reads timeout but ignores the port env.
#[test]
fn ohos_bftpd_poll_config_timeout_with_port_ignores_port_env() {
    let config = OhosBftpdPollConfig::from_env_timeout_with_port(
        |key| match key {
            OHOS_BFTPD_TIMEOUT_ENV => Some("1500".to_string()),
            DIOXUS_OHOS_BFTPD_PORT => Some("not-a-port".to_string()),
            _ => None,
        },
        9022,
    );
    assert_eq!(config.bftpd_port, 9022);
    assert_eq!(config.total_timeout, Duration::from_millis(1500));
    assert_eq!(config.initial_interval, OHOS_BFTPD_POLL_INTERVAL);
    assert_eq!(config.max_interval, OHOS_BFTPD_POLL_MAX_INTERVAL);
}

/// UT: bftpd process matching uses the requested port token.
#[test]
fn ohos_bftpd_process_running_for_port_matrix() {
    assert!(ohos_bftpd_process_running_for_port("bftpd -p 9022", 9022));
    assert!(!ohos_bftpd_process_running_for_port("bftpd -p 9022", 9021));
    assert!(!ohos_bftpd_process_running_for_port("bftpd -p 90210", 9022));
    assert!(ohos_bftpd_process_running_for_port(
        "root 1 /system/bin/bftpd -D -p 9022 -S\n",
        9022
    ));
}

/// UT: the debugger attach plan uses the resolved host port everywhere.
#[test]
fn ohos_debugger_attach_plan_uses_resolved_host_port() {
    let mut warnings = Vec::new();
    let port = ohos_debugger_host_port_with(
        &|key| (key == DIOXUS_OHOS_DEBUGGER_HOST_PORT).then(|| "10087".to_string()),
        &mut |message| warnings.push(message.to_string()),
    );
    assert_eq!(port, 10087);
    assert!(warnings.is_empty(), "{warnings:?}");

    let lldb = Path::new("/sdk/native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server");
    let plan = ohos_debugger_attach_plan_with_port("vscode", Some("SERIAL"), 4321, lldb, port);
    assert_eq!(
        plan.setup_commands[3],
        vec!["-t", "SERIAL", "fport", "tcp:10087", "tcp:10087"]
    );
    assert!(
        plan.server_command
            .last()
            .is_some_and(|arg| arg.contains("'*:10087'")),
        "{:?}",
        plan.server_command
    );
    assert!(
        plan.attach_url.contains("localhost:10087"),
        "{}",
        plan.attach_url
    );
    assert!(!plan.attach_url.contains("10086"), "{}", plan.attach_url);
}

/// UT: the port forward cleanup plan uses the resolved debugger port.
#[test]
fn cleanup_plan_uses_resolved_debugger_port() {
    let mut warnings = Vec::new();
    let port = ohos_debugger_host_port_with(
        &|key| (key == DIOXUS_OHOS_DEBUGGER_HOST_PORT).then(|| "10087".to_string()),
        &mut |message| warnings.push(message.to_string()),
    );
    assert_eq!(port, 10087);
    assert!(warnings.is_empty(), "{warnings:?}");
    let plan = ohos_port_forward_cleanup_plan(Some("SERIAL"), 8080, port);
    assert!(
        plan.iter().flatten().any(|arg| arg == "tcp:10087"),
        "{plan:?}"
    );
    assert!(
        !plan.iter().flatten().any(|arg| arg == "tcp:10086"),
        "{plan:?}"
    );
}

/// UT (source): ftpget helpers consume the `bftpd_port` parameter rather
/// than the default constant.
#[test]
fn ohos_deploy_ftpget_uses_port_param() {
    let source = include_str!("../ohos_deploy.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    for signature in [
        "async fn copy_ohos_staged_file_to_sandbox_with_port(",
        "async fn ensure_ohos_sandbox_dir_with_port(",
    ] {
        let start = production
            .find(signature)
            .unwrap_or_else(|| panic!("missing {signature}"));
        let rest = &production[start..];
        let end = rest
            .find("\n}\n")
            .map(|index| index + 3)
            .unwrap_or(rest.len());
        let body = &rest[..end];
        assert!(body.contains("bftpd_port"), "{body}");
        assert!(!body.contains("OHOS_BFTPD_PORT"), "{body}");
    }
}

/// UT (source): the want-args decoder helpers stay inside the test module.
#[test]
fn decode_ohos_want_args_stays_test_only() {
    let source = include_str!("../ohos_deploy.rs").replace("\r\n", "\n");
    let production = source.split("#[cfg(test)]").next().unwrap_or(&source);
    assert!(!production.contains("decode_ohos_want_args"));
    assert!(!production.contains("hex_nibble"));
    let tests = include_str!("tests.rs");
    assert!(tests.contains("fn decode_ohos_want_args("));
    assert!(tests.contains("fn hex_nibble("));
}
