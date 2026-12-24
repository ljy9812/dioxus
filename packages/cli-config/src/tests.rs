use super::*;

fn unique_temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "dioxus_cli_config_{tag}_{}_{}",
        std::process::id(),
        id
    ))
}

fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("missing function `{signature}` in source"));
    let rest = &source[start..];
    let end = rest
        .find("\n}\n")
        .map(|index| index + 3)
        .unwrap_or(rest.len());
    &rest[..end]
}

/// UT: OpenHarmony directories return the documented device-side constants.
#[test]
fn ohos_dirs_return_documented_constants() {
    assert_eq!(OHOS_SESSION_CACHE_DIR, "/data/local/tmp/dx/");
    assert_eq!(
        OHOS_SESSION_CACHE_FALLBACK_DIR,
        "/data/storage/el2/base/files/dx/session/"
    );
    assert_eq!(OHOS_ASSET_OVERRIDE_DIR, "/data/storage/el2/base/files/dx/");
    assert_eq!(OHOS_SESSION_CACHE_DIR_ENV, "DIOXUS_OHOS_SESSION_CACHE_DIR");
    assert_eq!(
        OHOS_ASSET_OVERRIDE_DIR_ENV,
        "DIOXUS_OHOS_ASSET_OVERRIDE_DIR"
    );
    let session_env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
    let resolved = ohos_session_cache_dir();
    if cfg!(target_env = "ohos") {
        assert_eq!(
            resolved,
            resolve_ohos_session_cache_dir(session_env.as_deref(), probe_writable_dir),
            "unexpected session cache dir: {resolved:?}"
        );
    } else {
        assert_eq!(
            resolved,
            resolve_ohos_planned_session_cache_dir(session_env.as_deref()),
            "unexpected session cache dir: {resolved:?}"
        );
    }
    let asset_env = std::env::var(OHOS_ASSET_OVERRIDE_DIR_ENV).ok();
    let override_dir = ohos_asset_override_dir();
    assert_eq!(
        override_dir,
        resolve_ohos_asset_override_dir(asset_env.as_deref())
    );
}

/// UT for `resolve_ohos_session_cache_dir` with a custom environment value.
/// # Brief: non-blank env value wins regardless of the probe; blank values are ignored.
#[test]
fn ut_resolve_ohos_session_cache_dir_prefers_env() {
    assert_eq!(
        resolve_ohos_session_cache_dir(Some("/tmp/custom"), |_| false),
        PathBuf::from("/tmp/custom")
    );
    assert_eq!(
        resolve_ohos_session_cache_dir(Some("  /tmp/custom  "), |_| false),
        PathBuf::from("/tmp/custom")
    );
    assert_eq!(
        resolve_ohos_session_cache_dir(Some("   "), |_| true),
        PathBuf::from(OHOS_SESSION_CACHE_DIR)
    );
}

/// UT for `resolve_ohos_session_cache_dir` when the default path is writable.
/// # Brief: probe true selects the documented default path.
#[test]
fn ut_resolve_ohos_session_cache_dir_uses_default_when_probe_true() {
    assert_eq!(
        resolve_ohos_session_cache_dir(None, |dir| dir == Path::new(OHOS_SESSION_CACHE_DIR)),
        PathBuf::from(OHOS_SESSION_CACHE_DIR)
    );
}

/// UT for `resolve_ohos_session_cache_dir` when the default path is not writable.
/// # Brief: probe false falls back to the sandbox session directory, not the asset override
/// directory.
#[test]
fn ut_resolve_ohos_session_cache_dir_falls_back_to_session_dir() {
    let fallback = resolve_ohos_session_cache_dir(None, |_| false);
    assert_eq!(fallback, PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR));
    assert_ne!(fallback, PathBuf::from(OHOS_ASSET_OVERRIDE_DIR));
}

/// UT for `resolve_ohos_asset_override_dir`.
/// # Brief: env override wins, blank env is ignored and None returns the sandbox default.
#[test]
fn ut_resolve_ohos_asset_override_dir_env_override() {
    assert_eq!(
        resolve_ohos_asset_override_dir(Some("/tmp/assets")),
        PathBuf::from("/tmp/assets")
    );
    assert_eq!(
        resolve_ohos_asset_override_dir(Some("  ")),
        PathBuf::from(OHOS_ASSET_OVERRIDE_DIR)
    );
    assert_eq!(
        resolve_ohos_asset_override_dir(None),
        PathBuf::from(OHOS_ASSET_OVERRIDE_DIR)
    );
}

/// UT for the planned session cache directory resolver.
/// # Brief: non-blank trimmed env wins; blank/None return the sandbox session fallback.
#[test]
fn ut_resolve_ohos_planned_session_cache_dir_env_and_fallback() {
    assert_eq!(
        resolve_ohos_planned_session_cache_dir(Some("  /tmp/custom  ")),
        PathBuf::from("/tmp/custom")
    );
    assert_eq!(
        resolve_ohos_planned_session_cache_dir(Some("   ")),
        PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR)
    );
    assert_eq!(
        resolve_ohos_planned_session_cache_dir(None),
        PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR)
    );
    let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
    assert_eq!(
        ohos_planned_session_cache_dir(),
        resolve_ohos_planned_session_cache_dir(env.as_deref())
    );
}

/// UT for the multi-target `.env` planning directories.
/// # Brief: without an override both device probe outcomes (temp and fallback) are covered.
#[test]
fn ut_resolve_ohos_planned_env_dirs_cover_both_device_probe_outcomes() {
    let dirs = resolve_ohos_planned_env_dirs(None);
    assert_eq!(
        dirs,
        vec![
            PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR),
            PathBuf::from(OHOS_SESSION_CACHE_DIR)
        ]
    );
    let probe_true = resolve_ohos_session_cache_dir(None, |_| true);
    let probe_false = resolve_ohos_session_cache_dir(None, |_| false);
    assert_eq!(probe_true, PathBuf::from(OHOS_SESSION_CACHE_DIR));
    assert_eq!(probe_false, PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR));
    assert!(dirs.contains(&probe_true));
    assert!(dirs.contains(&probe_false));
    assert_eq!(resolve_ohos_planned_env_dirs(Some("   ")), dirs);
    let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
    assert_eq!(
        ohos_planned_env_dirs(),
        resolve_ohos_planned_env_dirs(env.as_deref())
    );
}

/// UT for the multi-target `.env` planning directories with an explicit override.
/// # Brief: an override yields a single target that both device probe outcomes resolve to.
#[test]
fn ut_resolve_ohos_planned_env_dirs_env_override_single_target() {
    let dirs = resolve_ohos_planned_env_dirs(Some("  /tmp/custom  "));
    assert_eq!(dirs, vec![PathBuf::from("/tmp/custom")]);
    let probe_true = resolve_ohos_session_cache_dir(Some("  /tmp/custom  "), |_| true);
    let probe_false = resolve_ohos_session_cache_dir(Some("  /tmp/custom  "), |_| false);
    assert_eq!(probe_true, PathBuf::from("/tmp/custom"));
    assert_eq!(probe_false, PathBuf::from("/tmp/custom"));
    assert!(dirs.contains(&probe_true));
    assert!(dirs.contains(&probe_false));
}

/// UT for the remote staging directory resolver.
/// # Brief: non-blank env wins; blank/None return the shell-writable temporary directory.
#[test]
fn ut_resolve_ohos_remote_staging_dir_env_and_default() {
    assert_eq!(
        resolve_ohos_remote_staging_dir(Some("/custom")),
        PathBuf::from("/custom")
    );
    assert_eq!(
        resolve_ohos_remote_staging_dir(Some("  /custom  ")),
        PathBuf::from("/custom")
    );
    assert_eq!(
        resolve_ohos_remote_staging_dir(None),
        PathBuf::from("/data/local/tmp/dx/")
    );
    assert_eq!(
        resolve_ohos_remote_staging_dir(Some("   ")),
        PathBuf::from("/data/local/tmp/dx/")
    );
    let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
    assert_eq!(
        ohos_remote_staging_dir(),
        resolve_ohos_remote_staging_dir(env.as_deref())
    );
}

/// UT for the pure platform-precedence helper backing `session_cache_dir`.
/// # Brief: android -> ohos -> DIOXUS_SESSION_CACHE_DIR; mobile platforms ignore the desktop
/// variable.
#[test]
fn ut_session_cache_dir_from_platform_precedence() {
    let android = PathBuf::from("/android");
    let ohos = PathBuf::from("/ohos");
    assert_eq!(
        session_cache_dir_from(true, false, Some("/x"), android.clone(), ohos.clone()),
        Some(android.clone())
    );
    assert_eq!(
        session_cache_dir_from(true, true, Some("/x"), android.clone(), ohos.clone()),
        Some(android)
    );
    assert_eq!(
        session_cache_dir_from(false, true, Some("/x"), PathBuf::from("/a"), ohos.clone()),
        Some(ohos.clone())
    );
    assert_eq!(
        session_cache_dir_from(false, true, None, PathBuf::from("/a"), ohos.clone()),
        Some(ohos)
    );
    assert_eq!(
        session_cache_dir_from(
            false,
            false,
            Some("/x"),
            PathBuf::from("/a"),
            PathBuf::from("/b")
        ),
        Some(PathBuf::from("/x"))
    );
    assert_eq!(
        session_cache_dir_from(false, false, None, PathBuf::from("/a"), PathBuf::from("/b")),
        None
    );
}

/// UT: on host targets `ohos_session_cache_dir` returns the planned device path
/// without probing or creating host filesystem paths.
#[test]
fn ut_ohos_session_cache_dir_host_uses_planned_value() {
    #[cfg(not(target_env = "ohos"))]
    {
        let env = std::env::var(OHOS_SESSION_CACHE_DIR_ENV).ok();
        let expected = resolve_ohos_planned_session_cache_dir(env.as_deref());
        let default_path = Path::new(OHOS_SESSION_CACHE_DIR);
        let existed_before = default_path.exists();
        let resolved = ohos_session_cache_dir();
        assert_eq!(resolved, expected);
        assert_eq!(resolved, ohos_planned_session_cache_dir());
        if env
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_none()
        {
            assert_eq!(resolved, PathBuf::from(OHOS_SESSION_CACHE_FALLBACK_DIR));
        }
        if !existed_before {
            assert!(
                !default_path.exists(),
                "ohos_session_cache_dir must not create host paths"
            );
        }
    }
}

/// UT (source): host planning helpers never touch the host filesystem and the
/// host branch of `ohos_session_cache_dir` uses the planned resolver.
#[test]
fn ohos_planned_helpers_do_not_touch_host_fs() {
    const SOURCE: &str = include_str!("lib.rs");
    let source = SOURCE.replace("\r\n", "\n");
    let prod = source.split("#[cfg(test)]").next().unwrap();

    for signature in [
        "pub fn resolve_ohos_planned_session_cache_dir(",
        "pub fn ohos_planned_session_cache_dir(",
        "pub fn resolve_ohos_planned_env_dirs(",
        "pub fn ohos_planned_env_dirs(",
        "pub fn resolve_ohos_remote_staging_dir(",
        "pub fn ohos_remote_staging_dir(",
        "pub fn session_cache_dir_from(",
    ] {
        let body = function_body(prod, signature);
        for forbidden in [
            "std::fs",
            "probe_writable_dir",
            "create_dir_all",
            "remove_file",
            "remove_dir",
        ] {
            assert!(
                !body.contains(forbidden),
                "{signature} must not reference `{forbidden}`: {body}"
            );
        }
    }

    let ohos_session = function_body(prod, "pub fn ohos_session_cache_dir(");
    assert!(ohos_session.contains("#[cfg(target_env = \"ohos\")]"));
    assert!(ohos_session.contains("resolve_ohos_session_cache_dir("));
    assert!(ohos_session.contains("#[cfg(not(target_env = \"ohos\"))]"));
    assert!(ohos_session.contains("resolve_ohos_planned_session_cache_dir("));
    assert!(!ohos_session.contains("std::fs"));
}

/// UT for `probe_writable_dir`.
/// # Brief: a fresh temp directory is writable and leaves no probe file behind.
#[test]
fn ut_probe_writable_dir_temp_dir() {
    let dir = unique_temp_dir("probe_temp");
    assert!(probe_writable_dir(&dir));
    let probe_leftovers: Vec<_> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(".dioxus_write_probe_")
                })
                .collect()
        })
        .unwrap_or_default();
    assert!(probe_leftovers.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// UT for `probe_writable_dir`.
/// # Brief: stale probe files from other processes or with unparseable names are removed,
/// unrelated files are preserved and no current-process probe remains.
#[test]
fn ut_probe_writable_dir_cleans_stale_probe_files() {
    let dir = unique_temp_dir("probe_clean_stale");
    std::fs::create_dir_all(&dir).unwrap();
    let stale_pid = std::process::id() + 1;
    let stale_pid_probe = dir.join(format!("{PROBE_FILE_PREFIX}{stale_pid}_0"));
    let stale_garbage = dir.join(format!("{PROBE_FILE_PREFIX}garbage"));
    let keep = dir.join("keep.txt");
    std::fs::write(&stale_pid_probe, b"stale").unwrap();
    std::fs::write(&stale_garbage, b"stale").unwrap();
    std::fs::write(&keep, b"keep").unwrap();

    assert!(probe_writable_dir(&dir));

    assert!(
        !stale_pid_probe.exists(),
        "stale pid probe should be removed"
    );
    assert!(
        !stale_garbage.exists(),
        "unparseable probe should be removed"
    );
    assert!(keep.exists(), "unrelated file must be preserved");
    let current_prefix = format!("{PROBE_FILE_PREFIX}{}_", std::process::id());
    let current_leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(&current_prefix)
        })
        .collect();
    assert!(current_leftovers.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// UT for `probe_writable_dir_with`.
/// # Brief: a successful write is still considered writable when removing the probe fails.
#[test]
fn ut_probe_writable_dir_removal_failure_is_still_writable() {
    let dir = unique_temp_dir("probe_removal_failure");
    assert!(probe_writable_dir_with(&dir, |_| true, |_| false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// UT for `probe_writable_dir_with`.
/// # Brief: a failed write is not writable.
#[test]
fn ut_probe_writable_dir_write_failure_is_not_writable() {
    let dir = unique_temp_dir("probe_write_failure");
    let remove_called = std::sync::atomic::AtomicBool::new(false);
    assert!(!probe_writable_dir_with(
        &dir,
        |_| false,
        |_| {
            remove_called.store(true, Ordering::Relaxed);
            true
        }
    ));
    assert!(
        remove_called.load(Ordering::Relaxed),
        "a failed write must still attempt to remove the probe file"
    );
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(PROBE_FILE_PREFIX)
                })
                .collect()
        })
        .unwrap_or_default();
    assert!(leftovers.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// UT for `probe_writable_dir`.
/// # Brief: when the directory cannot be created (parent path is a file), probing returns
/// false.
#[test]
fn ut_probe_writable_dir_create_dir_failure_is_not_writable() {
    let file_path = unique_temp_dir("probe_parent_file");
    std::fs::write(&file_path, b"not a dir").unwrap();
    assert!(!probe_writable_dir(&file_path));
    assert!(file_path.is_file());
    let _ = std::fs::remove_file(&file_path);
}

/// UT for `next_probe_file_name`.
/// # Brief: consecutive probe names differ and encode the current process id after the
/// prefix.
#[test]
fn ut_probe_file_name_is_unique_and_pid_parseable() {
    let first = next_probe_file_name();
    let second = next_probe_file_name();
    assert_ne!(first, second);
    for name in [&first, &second] {
        assert!(name.starts_with(PROBE_FILE_PREFIX));
        let pid = name
            .strip_prefix(PROBE_FILE_PREFIX)
            .unwrap()
            .split('_')
            .next()
            .unwrap()
            .parse::<u32>()
            .unwrap();
        assert_eq!(pid, std::process::id());
    }
}

/// UT: Android keeps its own session cache path after the doc fix.
#[test]
fn android_session_cache_dir_keeps_its_path() {
    assert_eq!(
        android_session_cache_dir(),
        PathBuf::from("/data/local/tmp/dx/")
    );
}

/// UT: the mobile devserver address always uses the reverse-forwarded localhost.
#[test]
fn devserver_raw_addr_parses_port_without_panicking() {
    let addr = devserver_raw_addr();
    if cfg!(target_os = "android") || cfg!(target_env = "ohos") {
        assert!(addr.is_some());
    }
    let source = include_str!("lib.rs");
    assert!(
        source.contains("Some(format!(\"127.0.0.1:{}\", port).parse().unwrap())"),
        "Android devserver_raw_addr must restore upstream parse().unwrap()"
    );
    assert!(
        source.contains("raw.parse().ok()"),
        "OHOS devserver_raw_addr keeps non-panicking parse"
    );
}

/// UT: `session_cache_dir` delegates to the pure precedence helper on the current target.
#[test]
fn ut_session_cache_dir_matches_platform_precedence() {
    let env = std::env::var(SESSION_CACHE_DIR).ok();
    let expected = session_cache_dir_from(
        cfg!(target_os = "android"),
        cfg!(target_env = "ohos"),
        env.as_deref(),
        android_session_cache_dir(),
        ohos_session_cache_dir(),
    );
    assert_eq!(session_cache_dir(), expected);
}

/// UT: stale probe cleanup is a no-op when the directory cannot be read.
#[test]
fn ut_cleanup_stale_probe_files_ignores_unreadable_dir() {
    let missing = unique_temp_dir("cleanup_missing");
    cleanup_stale_probe_files(&missing, std::process::id());
    assert!(!missing.exists());
}
