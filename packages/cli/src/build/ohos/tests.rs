use super::*;

fn target_dependency_block(manifest: &str, cfg: &str) -> String {
    let header = format!("[target.'cfg({cfg})'.dependencies]");
    let start = manifest
        .find(&header)
        .unwrap_or_else(|| panic!("missing target dependency block: {header}"))
        + header.len();
    let rest = &manifest[start..];
    let end = rest.find("\n[").unwrap_or(rest.len());
    rest[..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn tungstenite_line(block: &str) -> &str {
    block
        .lines()
        .find(|line| line.trim_start().starts_with("tungstenite"))
        .expect("target dependency block must declare tungstenite")
}

/// UT for OHOS desktop TLS dependency contract.
#[test]
fn ohos_cargo_target_uses_rustls_without_native_tls() {
    let desktop = include_str!("../../../../desktop/Cargo.toml");

    let ohos = target_dependency_block(desktop, r#"target_env = "ohos""#);
    assert!(ohos.contains("rustls-tls-webpki-roots"));
    assert!(ohos.contains("rustls = { workspace = true }"));
    assert!(!ohos.contains("native-tls"));

    let host_cfg = r#"all(not(target_os = "android"), not(target_env = "ohos"))"#;
    let host = target_dependency_block(desktop, host_cfg);
    let host_tungstenite = tungstenite_line(&host);
    assert!(host_tungstenite.contains("native-tls"));

    let android = target_dependency_block(desktop, r#"target_os = "android""#);
    let android_tungstenite = tungstenite_line(&android);
    assert!(android_tungstenite.contains("features = [\"rustls\"]"));
    assert!(android.contains("rustls"));
    assert!(!android.contains("native-tls"));
}

/// UT for OHOS devtools TLS dependency contract.
#[test]
fn devtools_cargo_target_uses_rustls() {
    let devtools = include_str!("../../../../devtools/Cargo.toml");

    let ohos = target_dependency_block(devtools, r#"target_env = "ohos""#);
    assert!(ohos.contains("rustls-tls-webpki-roots"));
    assert!(ohos.contains("rustls = { workspace = true }"));
    assert!(!ohos.contains("native-tls"));

    let host_cfg = r#"all(not(target_arch = "wasm32"), not(target_env = "ohos"))"#;
    let host = target_dependency_block(devtools, host_cfg);
    let host_tungstenite = tungstenite_line(&host);
    assert!(!host_tungstenite.contains("features"));
    assert!(!host.contains("native-tls"));
}

/// UT for removed OHOS OpenSSL prebuilt archive.
#[test]
fn ohos_openssl_prebuilt_asset_removed() {
    let prebuilt_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("ohos")
        .join("prebuilt");
    let archive = prebuilt_dir.join("openssl-3.4.0-dev-ohos-1.tar.gz");
    assert!(
        !archive.exists(),
        "prebuilt OpenSSL archive must be removed: {}",
        archive.display()
    );
    assert!(
        !prebuilt_dir.exists(),
        "prebuilt OpenSSL directory must be removed: {}",
        prebuilt_dir.display()
    );
}

struct HarnessFixture {
    _temp: tempfile::TempDir,
    native: PathBuf,
    deveco: PathBuf,
    rustlib: PathBuf,
}

impl HarnessFixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let sdk = temp.path().join("sdk");
        let native = sdk.join("native");
        std::fs::create_dir_all(native.join("llvm/bin")).unwrap();
        std::fs::create_dir_all(native.join("sysroot")).unwrap();
        std::fs::create_dir_all(sdk.join("toolchains")).unwrap();
        std::fs::write(sdk.join("toolchains/hdc"), b"").unwrap();
        let deveco = temp.path().join("deveco");
        std::fs::create_dir_all(deveco.join("tools/hvigor/bin")).unwrap();
        std::fs::write(deveco.join("tools/hvigor/bin/hvigorw"), b"").unwrap();
        std::fs::create_dir_all(deveco.join("tools/ohpm/bin")).unwrap();
        std::fs::write(deveco.join("tools/ohpm/bin/ohpm"), b"").unwrap();
        let rustlib = temp.path().join("rustlib");
        std::fs::create_dir_all(rustlib.join("aarch64-unknown-linux-ohos")).unwrap();
        Self {
            _temp: temp,
            native,
            deveco,
            rustlib,
        }
    }

    fn skip_reason(&self, target: Option<&str>) -> Option<String> {
        self.skip_reason_with(target, |path| path.is_dir())
    }

    fn skip_reason_with(
        &self,
        target: Option<&str>,
        is_dir: impl Fn(&Path) -> bool,
    ) -> Option<String> {
        let native = self.native.clone();
        let env = move |name: &str| -> Option<PathBuf> {
            (name == "OHOS_SDK_NATIVE").then(|| native.clone())
        };
        let is_file = |path: &Path| path.is_file();
        let which = |_: &str| -> Option<PathBuf> { None };
        let probe = OhosHarnessProbe {
            env: &env,
            autodetect: None,
            deveco_home: Some(&self.deveco),
            is_dir: &is_dir,
            is_file: &is_file,
            which: &which,
            rustlib: Some(&self.rustlib),
            target,
        };
        ohos_harness_skip_reason_with(&probe)
    }
}

const HOST_OHOS_TARGET: &str = "aarch64-unknown-linux-ohos";

/// UT for OHOS harness skip reason formatting.
#[test]
fn ohos_harness_skip_reason_missing_sdk() {
    let env = |_: &str| -> Option<PathBuf> { None };
    let is_dir = |_: &Path| true;
    let is_file = |_: &Path| true;
    let which = |_: &str| -> Option<PathBuf> { None };
    let probe = OhosHarnessProbe {
        env: &env,
        autodetect: None,
        deveco_home: None,
        is_dir: &is_dir,
        is_file: &is_file,
        which: &which,
        rustlib: None,
        target: None,
    };
    let reason = ohos_harness_skip_reason_with(&probe).expect("missing SDK must skip");
    assert!(reason.contains("OHOS SDK native root"), "{reason}");
    assert!(reason.contains("OHOS_SDK_NATIVE"), "{reason}");
}

/// UT for OHOS harness skip detection through the SDK env var.
#[test]
fn ohos_harness_skip_reason_detects_ohos_sdk_env() {
    let fixture = HarnessFixture::new();
    assert_eq!(fixture.skip_reason(Some(HOST_OHOS_TARGET)), None);
}

/// UT for OHOS harness skip detection through autodetection.
#[test]
fn ohos_harness_skip_reason_autodetect_path() {
    let fixture = HarnessFixture::new();
    let native = fixture.native.clone();
    let env = |_: &str| -> Option<PathBuf> { None };
    let is_dir = |path: &Path| path.is_dir();
    let is_file = |path: &Path| path.is_file();
    let which = |_: &str| -> Option<PathBuf> { None };
    let probe = OhosHarnessProbe {
        env: &env,
        autodetect: Some(native),
        deveco_home: Some(&fixture.deveco),
        is_dir: &is_dir,
        is_file: &is_file,
        which: &which,
        rustlib: Some(&fixture.rustlib),
        target: Some(HOST_OHOS_TARGET),
    };
    assert_eq!(ohos_harness_skip_reason_with(&probe), None);
}

/// UT for incomplete SDK detection: a missing sysroot is reported.
#[test]
fn ohos_harness_skip_reason_ignores_incomplete_sdk() {
    let fixture = HarnessFixture::new();
    std::fs::remove_dir_all(fixture.native.join("sysroot")).unwrap();
    let reason = fixture
        .skip_reason(Some(HOST_OHOS_TARGET))
        .expect("missing sysroot must skip");
    assert!(reason.contains("sysroot"), "{reason}");
}

/// UT: a missing `llvm/bin` directory is reported.
#[test]
fn ohos_harness_skip_reason_missing_llvm_bin() {
    let fixture = HarnessFixture::new();
    let llvm_bin = fixture.native.join("llvm").join("bin");
    let reason = fixture
        .skip_reason_with(Some(HOST_OHOS_TARGET), move |path| {
            path != llvm_bin && path.is_dir()
        })
        .expect("missing llvm/bin must skip");
    assert!(reason.contains("llvm/bin"), "{reason}");
}

/// UT: a missing `sysroot` directory is reported.
#[test]
fn ohos_harness_skip_reason_missing_sysroot() {
    let fixture = HarnessFixture::new();
    std::fs::remove_dir_all(fixture.native.join("sysroot")).unwrap();
    let reason = fixture
        .skip_reason(Some(HOST_OHOS_TARGET))
        .expect("missing sysroot must skip");
    assert!(reason.contains("sysroot"), "{reason}");
}

/// UT: a missing hvigorw is reported.
#[test]
fn ohos_harness_skip_reason_missing_hvigorw() {
    let fixture = HarnessFixture::new();
    std::fs::remove_file(fixture.deveco.join("tools/hvigor/bin/hvigorw")).unwrap();
    let reason = fixture
        .skip_reason(Some(HOST_OHOS_TARGET))
        .expect("missing hvigorw must skip");
    assert!(reason.contains("hvigorw"), "{reason}");
}

/// UT: a missing ohpm is reported.
#[test]
fn ohos_harness_skip_reason_missing_ohpm() {
    let fixture = HarnessFixture::new();
    std::fs::remove_file(fixture.deveco.join("tools/ohpm/bin/ohpm")).unwrap();
    let reason = fixture
        .skip_reason(Some(HOST_OHOS_TARGET))
        .expect("missing ohpm must skip");
    assert!(reason.contains("ohpm"), "{reason}");
}

/// UT: a missing hdc is reported.
#[test]
fn ohos_harness_skip_reason_missing_hdc() {
    let fixture = HarnessFixture::new();
    std::fs::remove_file(fixture.native.parent().unwrap().join("toolchains/hdc")).unwrap();
    let reason = fixture
        .skip_reason(Some(HOST_OHOS_TARGET))
        .expect("missing hdc must skip");
    assert!(reason.contains("hdc"), "{reason}");
}

/// UT: a missing OHOS Rust target is reported with the rustup hint.
#[test]
fn ohos_harness_skip_reason_missing_rust_target() {
    let fixture = HarnessFixture::new();
    std::fs::remove_dir_all(fixture.rustlib.join(HOST_OHOS_TARGET)).unwrap();
    let reason = fixture
        .skip_reason(Some(HOST_OHOS_TARGET))
        .expect("missing rust target must skip");
    assert!(reason.contains("OHOS Rust target"), "{reason}");
    assert!(reason.contains("rustup target add"), "{reason}");
}

/// UT: an unsupported host architecture is reported.
#[test]
fn ohos_harness_skip_reason_missing_host_target() {
    let fixture = HarnessFixture::new();
    let reason = fixture
        .skip_reason(None)
        .expect("unsupported host must skip");
    assert!(reason.contains("unsupported host architecture"), "{reason}");
}

/// UT: a complete toolchain returns `None` (harness runs).
#[test]
fn ohos_harness_skip_reason_complete_toolchain_returns_none() {
    let fixture = HarnessFixture::new();
    assert_eq!(fixture.skip_reason(Some(HOST_OHOS_TARGET)), None);
}

/// UT: tools resolved through PATH are not treated as missing.
#[test]
fn ohos_harness_skip_reason_tool_fallback_to_path() {
    let fixture = HarnessFixture::new();
    std::fs::remove_file(fixture.deveco.join("tools/hvigor/bin/hvigorw")).unwrap();
    std::fs::remove_file(fixture.deveco.join("tools/ohpm/bin/ohpm")).unwrap();
    std::fs::remove_file(fixture.native.parent().unwrap().join("toolchains/hdc")).unwrap();

    let native = fixture.native.clone();
    let env = move |name: &str| -> Option<PathBuf> {
        (name == "OHOS_SDK_NATIVE").then(|| native.clone())
    };
    let is_dir = |path: &Path| path.is_dir();
    let is_file = |path: &Path| path.is_file();
    let which = |name: &str| -> Option<PathBuf> {
        matches!(name, "hvigorw" | "ohpm" | "hdc").then(|| PathBuf::from("/usr/bin").join(name))
    };
    let probe = OhosHarnessProbe {
        env: &env,
        autodetect: None,
        deveco_home: Some(&fixture.deveco),
        is_dir: &is_dir,
        is_file: &is_file,
        which: &which,
        rustlib: Some(&fixture.rustlib),
        target: Some(HOST_OHOS_TARGET),
    };
    assert_eq!(ohos_harness_skip_reason_with(&probe), None);
}

/// UT: `deveco_tool_in` prefers the DevEco directory over PATH.
#[test]
fn deveco_tool_in_prefers_deveco_dir() {
    let temp = tempfile::tempdir().unwrap();
    let deveco = temp.path().join("deveco");
    let bin = deveco.join("tools").join("hvigor").join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let expected = bin.join("hvigorw");
    std::fs::write(&expected, b"").unwrap();

    let is_file = |path: &Path| path.is_file();
    let which = |_: &str| -> Option<PathBuf> { Some(PathBuf::from("/path/hvigorw")) };
    let found = deveco_tool_in(
        Some(&deveco),
        &["tools", "hvigor", "bin"],
        &["hvigorw.bat", "hvigorw"],
        &is_file,
        &which,
    );
    assert_eq!(found, Some(expected));
}

/// UT: `deveco_tool_in` falls back to `which` when DevEco has no tool.
#[test]
fn deveco_tool_in_falls_back_to_which() {
    let temp = tempfile::tempdir().unwrap();
    let deveco = temp.path().join("deveco");
    let is_file = |_: &Path| false;
    let which_path = PathBuf::from("/path/ohpm");
    let which_path_for_closure = which_path.clone();
    let which = move |name: &str| -> Option<PathBuf> {
        (name == "ohpm").then(|| which_path_for_closure.clone())
    };
    let found = deveco_tool_in(
        Some(&deveco),
        &["tools", "ohpm", "bin"],
        &["ohpm.bat", "ohpm"],
        &is_file,
        &which,
    );
    assert_eq!(found, Some(which_path));

    let none_which = |_: &str| -> Option<PathBuf> { None };
    assert_eq!(
        deveco_tool_in(
            Some(&deveco),
            &["tools", "ohpm", "bin"],
            &["ohpm.bat", "ohpm"],
            &is_file,
            &none_which,
        ),
        None
    );
}

/// UT for env over autodetect precedence.
#[test]
fn resolve_ohos_native_root_prefers_env_over_autodetect() {
    let temp = tempfile::tempdir().unwrap();
    let env_root = temp.path().join("env-native");
    std::fs::create_dir_all(env_root.join("llvm/bin")).unwrap();
    let detected_root = temp.path().join("autodetect-native");
    let resolved = resolve_ohos_native_root_with(
        |name| {
            if name == "OHOS_SDK_NATIVE" {
                Some(env_root.clone())
            } else {
                None
            }
        },
        || Some(detected_root),
    );
    assert_eq!(resolved, Some(env_root));
}

fn create_native(root: &std::path::Path) -> PathBuf {
    std::fs::create_dir_all(root.join("llvm").join("bin")).unwrap();
    root.to_path_buf()
}

/// UT: each env var is validated in order and normalized to its native dir.
#[test]
fn resolve_native_root_accepts_each_env_var_in_order() {
    let temp = tempfile::tempdir().unwrap();
    let a = create_native(&temp.path().join("a"));
    let b = create_native(&temp.path().join("b"));
    let c_root = temp.path().join("c");
    let c_native = create_native(&c_root.join("native"));
    let d_root = temp.path().join("d");
    let d_native = create_native(&d_root.join("default/openharmony/native"));

    let env_with = |pairs: Vec<(&'static str, PathBuf)>| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, path)| path.clone())
        }
    };

    assert_eq!(
        resolve_ohos_native_root_with(
            env_with(vec![
                ("OHOS_SDK_NATIVE", a.clone()),
                ("OHOS_NDK_HOME", b.clone())
            ]),
            || None,
        ),
        Some(a.clone())
    );
    assert_eq!(
        resolve_ohos_native_root_with(env_with(vec![("OHOS_NDK_HOME", b.clone())]), || None),
        Some(b)
    );
    assert_eq!(
        resolve_ohos_native_root_with(env_with(vec![("OHOS_SDK_HOME", c_root.clone())]), || None),
        Some(c_native)
    );
    assert_eq!(
        resolve_ohos_native_root_with(env_with(vec![("DEVECO_SDK_HOME", d_root.clone())]), || None),
        Some(d_native)
    );
}

/// UT: invalid env vars fall back to the next candidate.
#[test]
fn resolve_native_root_falls_back_when_ndk_home_invalid() {
    let temp = tempfile::tempdir().unwrap();
    let invalid_a = temp.path().join("invalid-a");
    let invalid_b = temp.path().join("invalid-b");
    let sdk_root = temp.path().join("sdk");
    let sdk_native = create_native(&sdk_root.join("native"));
    let deveco_root = temp.path().join("deveco");
    let deveco_native = create_native(&deveco_root.join("default/openharmony/native"));

    let resolved = resolve_ohos_native_root_with(
        |name| match name {
            "OHOS_SDK_NATIVE" => Some(invalid_a.clone()),
            "OHOS_NDK_HOME" => Some(invalid_b.clone()),
            "OHOS_SDK_HOME" => Some(sdk_root.clone()),
            "DEVECO_SDK_HOME" => Some(deveco_root.clone()),
            _ => None,
        },
        || None,
    );
    assert_eq!(resolved, Some(sdk_native));

    let resolved = resolve_ohos_native_root_with(
        |name| match name {
            "OHOS_SDK_NATIVE" => Some(invalid_a.clone()),
            "OHOS_NDK_HOME" => Some(invalid_b.clone()),
            "OHOS_SDK_HOME" => Some(invalid_b.clone()),
            "DEVECO_SDK_HOME" => Some(deveco_root.clone()),
            _ => None,
        },
        || None,
    );
    assert_eq!(resolved, Some(deveco_native));
}

/// UT: all invalid env vars fall back to autodetection.
#[test]
fn resolve_native_root_uses_autodetect_when_env_invalid() {
    let temp = tempfile::tempdir().unwrap();
    let invalid = temp.path().join("invalid");
    let detected = create_native(&temp.path().join("detected"));
    let resolved =
        resolve_ohos_native_root_with(|_| Some(invalid.clone()), || Some(detected.clone()));
    assert_eq!(resolved, Some(detected));
}

/// UT: Linux SDK candidates are generated from the standard install paths.
#[test]
fn autodetect_candidates_include_linux_sdk_roots() {
    let home = PathBuf::from("/home/ohos-user");
    let list_versions = |dir: &Path| -> Vec<String> {
        if dir == home.join("OpenHarmony").join("Sdk")
            || dir == Path::new("/opt/OpenHarmony/Sdk")
            || dir == Path::new("/opt/Huawei/Sdk")
        {
            vec!["12".to_string()]
        } else {
            Vec::new()
        }
    };

    let candidates =
        ohos_autodetect_candidate_roots(Some(&home), None, None, None, list_versions, |_| {
            Vec::new()
        });
    let expected = [
        home.join("OpenHarmony/Sdk/12/native"),
        PathBuf::from("/opt/OpenHarmony/Sdk/12/native"),
        PathBuf::from("/opt/Huawei/Sdk/12/native"),
    ];
    let positions: Vec<usize> = expected
        .iter()
        .map(|path| {
            candidates
                .iter()
                .position(|candidate| candidate == path)
                .unwrap_or_else(|| panic!("missing candidate {}", path.display()))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "candidate order must follow Linux paths: {positions:?}"
    );
}

/// UT: Windows SDK versions under `%LOCALAPPDATA%` are listed as candidates.
#[test]
fn autodetect_candidates_include_windows_sdk_versions() {
    let local_appdata = PathBuf::from("C:/Users/ohos/AppData/Local");
    let sdk_dir = local_appdata.join("OpenHarmony").join("Sdk");
    let list_versions = |dir: &Path| -> Vec<String> {
        if dir == sdk_dir {
            vec!["12".to_string(), "26.0.0".to_string()]
        } else {
            Vec::new()
        }
    };

    let candidates = ohos_autodetect_candidate_roots(
        None,
        Some(&local_appdata),
        None,
        None,
        list_versions,
        |_| Vec::new(),
    );
    assert!(
        candidates.contains(&sdk_dir.join("12").join("native")),
        "missing Windows candidate: {candidates:?}"
    );
    assert!(
        candidates.contains(&sdk_dir.join("26.0.0").join("native")),
        "missing Windows candidate: {candidates:?}"
    );
}

/// UT: every candidate kind is selectable when it is the first existing one.
#[test]
fn autodetect_finds_each_candidate_kind() {
    let home = PathBuf::from("/home/ohos-user");
    let list_versions = |dir: &Path| -> Vec<String> {
        if dir == home.join("OpenHarmony").join("Sdk")
            || dir == Path::new("/opt/OpenHarmony/Sdk")
            || dir == Path::new("/opt/Huawei/Sdk")
        {
            vec!["12".to_string()]
        } else {
            Vec::new()
        }
    };
    let candidates =
        ohos_autodetect_candidate_roots(Some(&home), None, None, None, list_versions, |_| {
            Vec::new()
        });
    for candidate in &candidates {
        let selected = first_existing_native_root(&candidates, |path| path == candidate);
        assert_eq!(selected.as_ref(), Some(candidate));
    }

    let opt_oh = PathBuf::from("/opt/OpenHarmony/Sdk/12/native");
    let selected = first_existing_native_root(&candidates, |path| path == opt_oh.as_path());
    assert_eq!(selected, Some(opt_oh));
}

/// UT: DevEco Studio's bundled SDK is the first autodetect candidate.
#[test]
fn autodetect_candidates_include_deveco_builtin_sdk() {
    let deveco = PathBuf::from("/deveco/studio");
    let expected = deveco
        .join("sdk")
        .join("default")
        .join("openharmony")
        .join("native");
    let candidates = ohos_autodetect_candidate_roots(
        None,
        None,
        Some(&deveco),
        None,
        |_| Vec::new(),
        |_| Vec::new(),
    );
    assert_eq!(candidates.first(), Some(&expected), "{candidates:?}");
}

/// UT: the `.meat` layout is only probed when explicitly opted in.
#[test]
fn meat_sdk_candidates_only_when_env_set() {
    let meat = PathBuf::from("/home/ohos-user/.meat/sdk");
    let list_entries = |dir: &Path| -> Vec<String> {
        if dir == meat {
            vec!["s1".to_string()]
        } else {
            Vec::new()
        }
    };

    let without = ohos_autodetect_candidate_roots(
        Some(Path::new("/home/ohos-user")),
        None,
        None,
        None,
        |_| Vec::new(),
        list_entries,
    );
    assert!(
        without
            .iter()
            .all(|candidate| !candidate.to_string_lossy().contains(".meat")),
        "unexpected implicit .meat candidate: {without:?}"
    );

    let with = ohos_autodetect_candidate_roots(
        Some(Path::new("/home/ohos-user")),
        None,
        None,
        Some(&meat),
        |_| Vec::new(),
        list_entries,
    );
    assert!(
        with.contains(&meat.join("s1").join("default/openharmony/native")),
        "missing explicit meat candidate: {with:?}"
    );
}

/// UT: `$HOME` prefers HOME, falls back to USERPROFILE, and ignores blanks.
#[test]
fn ohos_home_dir_prefers_home_then_userprofile() {
    use std::ffi::OsString;
    let env_with = |pairs: Vec<(&'static str, &'static str)>| {
        move |name: &str| -> Option<OsString> {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(*value))
        }
    };

    assert_eq!(
        ohos_home_dir_with(&env_with(vec![
            ("HOME", "/home/a"),
            ("USERPROFILE", "/profile/b")
        ])),
        Some(PathBuf::from("/home/a"))
    );
    assert_eq!(
        ohos_home_dir_with(&env_with(vec![
            ("HOME", "  "),
            ("USERPROFILE", "/profile/b")
        ])),
        Some(PathBuf::from("/profile/b"))
    );
    assert_eq!(
        ohos_home_dir_with(&env_with(vec![
            ("HOME", ""),
            ("USERPROFILE", "  /profile/b  ")
        ])),
        Some(PathBuf::from("/profile/b"))
    );
    assert_eq!(
        ohos_home_dir_with(&env_with(vec![("HOME", "   "), ("USERPROFILE", "")])),
        None
    );
    assert_eq!(ohos_home_dir_with(&env_with(Vec::new())), None);
}

/// UT: a Windows layout resolves `$HOME` from USERPROFILE and finds the SDK.
#[test]
fn autodetect_ohos_native_root_uses_userprofile_on_windows_layout() {
    use std::ffi::OsString;
    let profile = PathBuf::from("C:/Users/ohos");
    let env = |name: &str| -> Option<OsString> {
        (name == "USERPROFILE").then(|| profile.clone().into_os_string())
    };
    let home = ohos_home_dir_with(&env).expect("USERPROFILE fallback");
    assert_eq!(home, profile);

    let sdk_dir = home.join("OpenHarmony").join("Sdk");
    let list_versions = |dir: &Path| -> Vec<String> {
        if dir == sdk_dir {
            vec!["12".to_string()]
        } else {
            Vec::new()
        }
    };
    let candidates =
        ohos_autodetect_candidate_roots(Some(&home), None, None, None, list_versions, |_| {
            Vec::new()
        });
    let expected = sdk_dir.join("12").join("native");
    assert!(candidates.contains(&expected), "{candidates:?}");
    let detected = first_existing_native_root(&candidates, |path| path == expected);
    assert_eq!(detected, Some(expected));
}

/// UT: explicit SDK env vars win over any autodetected candidate.
#[test]
fn autodetect_prefers_env_over_candidates() {
    let temp = tempfile::tempdir().unwrap();
    let env_root = create_native(&temp.path().join("env-native"));
    let candidate = create_native(&temp.path().join("candidate-native"));

    let resolved = resolve_ohos_native_root_with(
        |name| (name == "OHOS_SDK_NATIVE").then(|| env_root.clone()),
        || Some(candidate.clone()),
    );
    assert_eq!(resolved, Some(env_root));
}

/// UT: known OHOS architectures keep their sysroot target and ABI dir mapping.
#[test]
fn sysroot_target_and_lib_dir_map_known_architectures() {
    let cases = [
        (
            "aarch64-unknown-linux-ohos",
            "aarch64-linux-ohos",
            "arm64-v8a",
        ),
        ("armv7-unknown-linux-ohos", "arm-linux-ohos", "armeabi-v7a"),
        ("x86_64-unknown-linux-ohos", "x86_64-linux-ohos", "x86_64"),
        ("i686-unknown-linux-ohos", "i686-linux-ohos", "x86"),
    ];
    for (triple, target, lib_dir) in cases {
        let parsed: Triple = triple.parse().unwrap();
        assert_eq!(
            OhosTools::sysroot_target(&parsed).unwrap(),
            target,
            "{triple}"
        );
        assert_eq!(ohos_lib_dir(&parsed).unwrap(), lib_dir, "{triple}");
    }
}

/// UT: unknown OHOS architectures return errors instead of silent fallback.
#[test]
fn unknown_architecture_returns_error() {
    let triple: Triple = "riscv64-unknown-linux-ohos".parse().unwrap();
    let target_err = OhosTools::sysroot_target(&triple).unwrap_err().to_string();
    assert!(target_err.contains("riscv64"), "{target_err}");
    let lib_err = ohos_lib_dir(&triple).unwrap_err().to_string();
    assert!(lib_err.contains("riscv64"), "{lib_err}");
}

/// UT: device probing passes the target serial and maps the abilist output.
#[test]
fn ohos_device_probe_uses_target_serial_and_returns_abilist_triple() {
    let tools = OhosTools {
        sdk_root: PathBuf::from("/sdk"),
        native_root: PathBuf::from("/sdk/native"),
    };
    let seen = std::cell::RefCell::new(Vec::new());
    let probed = tools
        .autodetect_device_triple_for_with(Some("SERIAL"), |args| {
            *seen.borrow_mut() = args.to_vec();
            Some("armeabi-v7a".to_string())
        })
        .unwrap();
    assert_eq!(probed, "armv7-unknown-linux-ohos".parse().unwrap());
    assert_eq!(
        seen.into_inner(),
        vec![
            "-t".to_string(),
            "SERIAL".to_string(),
            "shell".to_string(),
            "param".to_string(),
            "get".to_string(),
            "const.product.cpu.abilist".to_string(),
        ]
    );

    let cases = [
        ("arm64-v8a", "aarch64-unknown-linux-ohos"),
        ("x86_64", "x86_64-unknown-linux-ohos"),
        ("x86", "i686-unknown-linux-ohos"),
    ];
    for (abilist, expected) in cases {
        let probed = tools
            .autodetect_device_triple_for_with(Some("SERIAL"), |_| Some(abilist.to_string()))
            .unwrap();
        assert_eq!(probed, expected.parse().unwrap(), "{abilist}");
    }
    assert!(tools
        .autodetect_device_triple_for_with(Some("SERIAL"), |_| Some("unknown".to_string()))
        .is_none());
}

/// UT: device probing without a device warns about falling back to host.
#[test]
fn autodetect_device_triple_warns_when_no_device() {
    let tools = OhosTools {
        sdk_root: PathBuf::from("/sdk"),
        native_root: PathBuf::from("/sdk/native"),
    };
    let mut warnings = Vec::new();
    let probed = tools.autodetect_device_triple_for_with_warn(
        None,
        &|serial, args| {
            assert_eq!(serial, "");
            assert_eq!(args, &["list", "targets"]);
            Ok(String::new())
        },
        &mut |message| warnings.push(message.to_string()),
    );
    assert!(probed.is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("no OHOS device detected"),
        "{warnings:?}"
    );
    assert!(
        warnings[0].contains("falling back to host architecture"),
        "{warnings:?}"
    );
}

/// UT: hdc probe failure warns with the device serial and error.
#[test]
fn autodetect_device_triple_warns_on_hdc_failure() {
    let tools = OhosTools {
        sdk_root: PathBuf::from("/sdk"),
        native_root: PathBuf::from("/sdk/native"),
    };
    let mut warnings = Vec::new();
    let probed = tools.autodetect_device_triple_for_with_warn(
        Some("SERIAL"),
        &|serial, args| {
            assert_eq!(serial, "SERIAL");
            assert_eq!(
                args,
                &["shell", "param", "get", "const.product.cpu.abilist"]
            );
            Err("device offline".to_string())
        },
        &mut |message| warnings.push(message.to_string()),
    );
    assert!(probed.is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("hdc probe failed for device SERIAL: device offline"),
        "{warnings:?}"
    );
    assert!(
        warnings[0].contains("falling back to host architecture"),
        "{warnings:?}"
    );
}

/// UT: unparseable abilist output warns about falling back to host.
#[test]
fn autodetect_device_triple_warns_on_unparseable_output() {
    let tools = OhosTools {
        sdk_root: PathBuf::from("/sdk"),
        native_root: PathBuf::from("/sdk/native"),
    };
    let mut warnings = Vec::new();
    let probed = tools.autodetect_device_triple_for_with_warn(
        Some("SERIAL"),
        &|_, _| Ok("not-an-abi".to_string()),
        &mut |message| warnings.push(message.to_string()),
    );
    assert!(probed.is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("unable to parse device ABI from hdc output"),
        "{warnings:?}"
    );
    assert!(
        warnings[0].contains("falling back to host architecture"),
        "{warnings:?}"
    );
}

/// UT: successful device probing does not warn.
#[test]
fn autodetect_device_triple_does_not_warn_on_success() {
    let tools = OhosTools {
        sdk_root: PathBuf::from("/sdk"),
        native_root: PathBuf::from("/sdk/native"),
    };
    let mut warnings = Vec::new();
    let probed = tools.autodetect_device_triple_for_with_warn(
        Some("SERIAL"),
        &|_, _| Ok("arm64-v8a\n".to_string()),
        &mut |message| warnings.push(message.to_string()),
    );
    assert_eq!(probed, Some("aarch64-unknown-linux-ohos".parse().unwrap()));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// UT: production device probing routes warnings through `tracing::warn!`.
#[test]
fn autodetect_device_triple_for_uses_tracing_warn() {
    let source = include_str!("../ohos.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let start = production
        .find("pub(crate) fn autodetect_device_triple_for(")
        .expect("autodetect_device_triple_for must exist");
    let rest = &production[start..];
    let end = rest.find("\n    }\n").unwrap_or(rest.len());
    let body = &rest[..end];
    assert!(
        body.contains("tracing::warn!"),
        "autodetect_device_triple_for must log warnings via tracing::warn!"
    );
    assert!(
        body.contains("autodetect_device_triple_for_with_warn"),
        "autodetect_device_triple_for must delegate to autodetect_device_triple_for_with_warn"
    );
}

/// UT: Unix cc/cxx/linker resolve full-triple clang wrapper scripts.
#[cfg(not(windows))]
#[test]
fn ohos_cc_cxx_linker_use_full_triple_wrappers() {
    let sdk = tempfile::tempdir().expect("tempdir");
    let tools = ohos_tools_for_test(sdk.path());
    for triple_text in [
        "aarch64-unknown-linux-ohos",
        "armv7-unknown-linux-ohos",
        "x86_64-unknown-linux-ohos",
        "i686-unknown-linux-ohos",
    ] {
        let target = triple(triple_text);
        let clang = format!("{triple_text}-clang");
        let clangxx = format!("{triple_text}-clang++");
        let cc = tools.ohos_cc(&target);
        assert_eq!(
            cc.file_name().and_then(|name| name.to_str()),
            Some(clang.as_str()),
            "{triple_text}"
        );
        assert_eq!(cc.parent(), Some(tools.llvm_bin().as_path()));
        let cxx = tools.ohos_cxx(&target);
        assert_eq!(
            cxx.file_name().and_then(|name| name.to_str()),
            Some(clangxx.as_str()),
            "{triple_text}"
        );
        let linker = tools.ohos_linker(&target).expect("linker");
        assert_eq!(
            linker.file_name().and_then(|name| name.to_str()),
            Some(clang.as_str()),
            "{triple_text}"
        );
    }
}

/// UT: Windows cc/cxx use clang.exe/clang++.exe and the linker is a `.cmd`
/// shim forwarding `--target` and `--sysroot`.
#[cfg(windows)]
#[test]
fn ohos_windows_tool_uses_clang_exe_and_shim() {
    let sdk = tempfile::tempdir().expect("tempdir");
    let tools = ohos_tools_for_test(sdk.path());
    let target = triple("aarch64-unknown-linux-ohos");
    assert_eq!(
        tools
            .ohos_cc(&target)
            .file_name()
            .and_then(|name| name.to_str()),
        Some("clang.exe")
    );
    assert_eq!(
        tools
            .ohos_cxx(&target)
            .file_name()
            .and_then(|name| name.to_str()),
        Some("clang++.exe")
    );
    let linker = tools.ohos_linker(&target).expect("linker shim");
    assert_eq!(linker.extension().and_then(|ext| ext.to_str()), Some("cmd"));
    let contents = std::fs::read_to_string(&linker).expect("read shim");
    assert!(contents.contains("clang.exe"), "{contents}");
    assert!(
        contents.contains("--target=aarch64-linux-ohos"),
        "{contents}"
    );
    assert!(contents.contains("--sysroot="), "{contents}");
}

/// UT: tool resolution docs describe the full-triple wrapper convention.
#[test]
fn ohos_tool_docs_mention_full_triple_wrappers() {
    let source = include_str!("../ohos.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    for signature in ["fn ohos_cc(", "fn ohos_cxx(", "fn ohos_linker("] {
        let fn_start = production
            .find(signature)
            .unwrap_or_else(|| panic!("missing {signature}"));
        let before = &production[..fn_start];
        let doc_start = before.rfind("\n\n").map(|idx| idx + 2).unwrap_or(0);
        let doc = &production[doc_start..fn_start];
        assert!(
            doc.contains("full"),
            "{signature} docs must mention full triple: {doc}"
        );
        assert!(
            doc.contains("aarch64-unknown-linux-ohos-clang"),
            "{signature} docs must mention the full-triple wrapper: {doc}"
        );
        assert!(
            doc.contains("sysroot_target"),
            "{signature} docs must reference sysroot_target: {doc}"
        );
    }
}

/// UT: triple selection prefers explicit, then probed, then host.
#[test]
fn choose_ohos_triple_prefers_explicit_then_probed_then_host() {
    let explicit: Triple = "aarch64-unknown-linux-ohos".parse().unwrap();
    let probed: Triple = "armv7-unknown-linux-ohos".parse().unwrap();
    let host: Triple = "x86_64-unknown-linux-ohos".parse().unwrap();

    assert_eq!(
        choose_ohos_triple(Some(explicit.clone()), Some(probed.clone()), || Ok(
            host.clone()
        ))
        .unwrap(),
        explicit
    );
    assert_eq!(
        choose_ohos_triple(None, Some(probed.clone()), || Ok(host.clone())).unwrap(),
        probed
    );
    assert_eq!(
        choose_ohos_triple(None, None, || Ok(host.clone())).unwrap(),
        host
    );
    assert!(choose_ohos_triple(None, None, || anyhow::bail!("no host")).is_err());
}

/// UT: hdc target args are omitted without a device serial.
#[test]
fn ohos_hdc_target_args_none_is_empty() {
    assert!(ohos_hdc_target_args(None).is_empty());
    assert!(ohos_hdc_target_args(Some("  ")).is_empty());
    assert_eq!(
        ohos_hdc_target_args(Some("SERIAL")),
        vec!["-t".to_string(), "SERIAL".to_string()]
    );
}

#[test]
fn ohos_tools_prefers_bundled_hdc() {
    let temp = tempfile::tempdir().unwrap();
    let sdk_root = temp.path().join("sdk");
    let native_root = sdk_root.join("native");
    let bundled_hdc = sdk_root.join("toolchains").join("hdc");

    std::fs::create_dir_all(bundled_hdc.parent().unwrap()).unwrap();
    std::fs::create_dir_all(native_root.join("llvm/bin")).unwrap();
    std::fs::write(&bundled_hdc, b"").unwrap();

    let tools = OhosTools {
        sdk_root,
        native_root,
    };

    assert_eq!(tools.hdc().unwrap(), bundled_hdc);
}

/// UT: missing DevEco/SDK tools still report an expected path for errors.
#[test]
fn ohos_tools_report_expected_paths_for_missing_tools() {
    let temp = tempfile::tempdir().unwrap();
    let sdk_root = temp.path().join("sdk");
    let tools = OhosTools {
        sdk_root: sdk_root.clone(),
        native_root: sdk_root.join("native"),
    };

    let expected_hdc = tools.expected_hdc_path();
    assert!(expected_hdc.starts_with(sdk_root.join("toolchains")));
    let hdc_name = expected_hdc
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    assert!(hdc_name == "hdc" || hdc_name == "hdc.exe", "{hdc_name}");

    let hvigorw =
        tools.expected_deveco_tool_path(&["tools", "hvigor", "bin"], &["hvigorw.bat", "hvigorw"]);
    assert!(hvigorw.to_string_lossy().contains("hvigorw"));
    let ohpm = tools.expected_deveco_tool_path(&["tools", "ohpm", "bin"], &["ohpm.bat", "ohpm"]);
    assert!(ohpm.to_string_lossy().contains("ohpm"));
}

/// UT for the generated OHOS patch manifest contract (design D4).
#[test]
fn ohos_patch_manifest_contract() {
    let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("patches")
        .join("manifest.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|error| panic!("read {}: {error}", manifest_path.display()));
    let manifest: serde_json::Value =
        serde_json::from_str(&raw).expect("patch manifest must be valid JSON");

    assert_eq!(
        manifest["schemaVersion"].as_u64(),
        Some(1),
        "manifest schemaVersion must be 1"
    );
    assert_eq!(
        manifest["seriesDir"].as_str(),
        Some("patches/v0.7.11"),
        "manifest seriesDir must be patches/v0.7.11"
    );

    let matrix = manifest["upstreamMatrix"]
        .as_array()
        .expect("manifest upstreamMatrix must be an array");
    let v0711 = matrix
        .iter()
        .find(|entry| entry["version"].as_str() == Some("v0.7.11"))
        .expect("upstreamMatrix must contain v0.7.11");
    assert_eq!(
        v0711["status"].as_str(),
        Some("supported"),
        "v0.7.11 must be supported"
    );

    let unsupported = manifest["unsupportedFeatures"]
        .as_array()
        .expect("manifest unsupportedFeatures must be an array");
    let features: Vec<&str> = unsupported
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(
        features.contains(&"rwh_04"),
        "unsupportedFeatures must contain rwh_04: {features:?}"
    );
    assert!(
        features.contains(&"rwh_05"),
        "unsupportedFeatures must contain rwh_05: {features:?}"
    );

    let patches = manifest["patches"]
        .as_array()
        .expect("manifest patches must be an array");
    assert!(!patches.is_empty(), "manifest patches must be non-empty");
}

/// UT: DevEco home falls back to Linux install locations.
#[test]
fn deveco_home_falls_back_to_linux_paths() {
    let opt = PathBuf::from("/opt/deveco-studio");
    let usr_local = PathBuf::from("/usr/local/deveco-studio");
    let home = PathBuf::from("/home/tester");
    let home_deveco = home.join("deveco-studio");

    let env_with_home = |name: &str| -> Option<PathBuf> {
        match name {
            "HOME" => Some(home.clone()),
            _ => None,
        }
    };
    assert_eq!(
        deveco_home_with(env_with_home, |path| path == opt),
        Some(opt.clone())
    );
    assert_eq!(
        deveco_home_with(env_with_home, |path| path == home_deveco),
        Some(home_deveco.clone())
    );
    assert_eq!(
        deveco_home_with(env_with_home, |path| path == usr_local),
        Some(usr_local.clone())
    );

    let env_userprofile = |name: &str| -> Option<PathBuf> {
        match name {
            "USERPROFILE" => Some(home.clone()),
            _ => None,
        }
    };
    assert_eq!(
        deveco_home_with(env_userprofile, |path| path == home_deveco),
        Some(home_deveco.clone())
    );

    let env_explicit = |name: &str| -> Option<PathBuf> {
        match name {
            "DEVECO_HOME" => Some(PathBuf::from("/custom/deveco")),
            "DEVECO_STUDIO_HOME" => Some(PathBuf::from("/studio/deveco")),
            _ => None,
        }
    };
    assert_eq!(
        deveco_home_with(env_explicit, |_| false),
        Some(PathBuf::from("/custom/deveco"))
    );
    let env_studio = |name: &str| -> Option<PathBuf> {
        match name {
            "DEVECO_STUDIO_HOME" => Some(PathBuf::from("/studio/deveco")),
            _ => None,
        }
    };
    assert_eq!(
        deveco_home_with(env_studio, |_| false),
        Some(PathBuf::from("/studio/deveco"))
    );

    let local_appdata = PathBuf::from("/local/appdata");
    let windows_deveco = local_appdata.join("Programs").join("DevEco Studio");
    let env_windows = |name: &str| -> Option<PathBuf> {
        match name {
            "LOCALAPPDATA" => Some(local_appdata.clone()),
            _ => None,
        }
    };
    assert_eq!(
        deveco_home_with(env_windows, |path| path == windows_deveco),
        Some(windows_deveco)
    );
}

/// UT: `hdc list targets` output parsing skips empty and error lines.
#[test]
fn first_device_serial_parses_targets_output() {
    assert_eq!(parse_ohos_hdc_targets("[empty]\n"), None);
    assert_eq!(parse_ohos_hdc_targets("ERR: something\n"), None);
    assert_eq!(parse_ohos_hdc_targets(""), None);
    assert_eq!(
        parse_ohos_hdc_targets("SERIAL1\nSERIAL2\n"),
        Some("SERIAL1".to_string())
    );
    assert_eq!(
        parse_ohos_hdc_targets("[empty]\nSERIAL1\n"),
        Some("SERIAL1".to_string())
    );
    assert_eq!(
        parse_ohos_hdc_targets("[EMPTY]\r\nSERIAL1\r\n"),
        Some("SERIAL1".to_string())
    );

    let source = include_str!("../ohos.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let start = production
        .find("pub(crate) fn first_device_serial")
        .expect("first_device_serial must exist");
    let rest = &production[start..];
    let end = rest.find("\n    }\n").unwrap_or(rest.len());
    assert!(
        rest[..end].contains("targets.status.success()"),
        "first_device_serial must check hdc exit status"
    );
}

fn triple(text: &str) -> Triple {
    text.parse().expect("valid triple")
}

fn write_lldb_candidate(root: &Path, relative: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create lldb candidate dir");
    }
    std::fs::write(&path, b"lldb").expect("write lldb-server candidate");
}

fn ohos_tools_for_test(sdk_root: &Path) -> OhosTools {
    let native_root = sdk_root.join("native");
    std::fs::create_dir_all(native_root.join("llvm").join("bin")).expect("create native root");
    OhosTools {
        sdk_root: sdk_root.to_path_buf(),
        native_root,
    }
}

/// UT: device lldb-server resolves from the clang resource directory for the
/// target ABI, preferring newer clang versions and never host `llvm/bin`.
#[test]
fn ohos_lldb_server_resolves_device_abi_from_clang_resource_dir() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let tools = ohos_tools_for_test(dir.path());
    for abi in ["aarch64-linux-ohos", "arm-linux-ohos", "x86_64-linux-ohos"] {
        write_lldb_candidate(
            dir.path(),
            &format!("native/llvm/lib/clang/15.0.4/bin/{abi}/lldb-server"),
        );
    }
    write_lldb_candidate(
        dir.path(),
        "native/llvm/lib/clang/20.0.0/bin/aarch64-linux-ohos/lldb-server",
    );

    assert_eq!(
        tools
            .lldb_server(&triple("aarch64-unknown-linux-ohos"))
            .expect("aarch64 lldb-server"),
        dir.path()
            .join("native/llvm/lib/clang/20.0.0/bin/aarch64-linux-ohos/lldb-server")
    );
    assert_eq!(
        tools
            .lldb_server(&triple("armv7-unknown-linux-ohos"))
            .expect("arm lldb-server"),
        dir.path()
            .join("native/llvm/lib/clang/15.0.4/bin/arm-linux-ohos/lldb-server")
    );
    assert_eq!(
        tools
            .lldb_server(&triple("x86_64-unknown-linux-ohos"))
            .expect("x86_64 lldb-server"),
        dir.path()
            .join("native/llvm/lib/clang/15.0.4/bin/x86_64-linux-ohos/lldb-server")
    );

    let candidates = ohos_lldb_server_candidates_with(
        &dir.path().join("native"),
        dir.path(),
        &triple("aarch64-unknown-linux-ohos"),
        &["20.0.0".to_string(), "15.0.4".to_string()],
    )
    .expect("candidates");
    assert_eq!(
        candidates,
        vec![
            dir.path()
                .join("native/llvm/lib/clang/20.0.0/bin/aarch64-linux-ohos/lldb-server"),
            dir.path()
                .join("native/llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server"),
            dir.path()
                .join("hms/native/lldb/aarch64-linux-ohos/lldb-server"),
        ]
    );
    assert!(candidates
        .iter()
        .all(|path| !path.ends_with("llvm/bin/lldb-server")));
}

/// UT: HMS lldb directory is used when the clang resource directory has no
/// matching device lldb-server.
#[test]
fn ohos_lldb_server_falls_back_to_hms_lldb_dir() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let tools = ohos_tools_for_test(dir.path());
    write_lldb_candidate(dir.path(), "hms/native/lldb/aarch64-linux-ohos/lldb-server");

    assert_eq!(
        tools
            .lldb_server(&triple("aarch64-unknown-linux-ohos"))
            .expect("HMS lldb-server"),
        dir.path()
            .join("hms/native/lldb/aarch64-linux-ohos/lldb-server")
    );
}

/// UT: a host `llvm/bin/lldb-server(.exe)` is never selected as a device binary.
#[test]
fn ohos_lldb_server_ignores_host_llvm_bin_lldb_server() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let tools = ohos_tools_for_test(dir.path());
    write_lldb_candidate(dir.path(), "native/llvm/bin/lldb-server.exe");
    write_lldb_candidate(dir.path(), "native/llvm/bin/lldb-server");

    let error = tools
        .lldb_server(&triple("aarch64-unknown-linux-ohos"))
        .expect_err("host llvm/bin/lldb-server must not be used")
        .to_string()
        .replace('\\', "/");
    assert!(
        error.contains("llvm/lib/clang/<version>/bin/aarch64-linux-ohos/lldb-server"),
        "{error}"
    );
    assert!(
        error.contains("hms/native/lldb/aarch64-linux-ohos/lldb-server"),
        "{error}"
    );
    assert!(!error.contains("llvm/bin/lldb-server"), "{error}");
}

/// UT: i686 and unsupported/non-OHOS triples fail with explicit errors.
#[test]
fn ohos_lldb_server_rejects_i686_and_non_ohos_triple() {
    let i686 = ohos_lldb_server_abi_dir(&triple("i686-unknown-linux-ohos"))
        .expect_err("i686 has no device lldb-server")
        .to_string();
    assert!(i686.contains("i686"), "{i686}");
    assert!(i686.contains("32-bit"), "{i686}");

    let riscv = ohos_lldb_server_abi_dir(&triple("riscv64-unknown-linux-ohos"))
        .expect_err("unsupported architecture must fail")
        .to_string();
    assert!(riscv.contains("riscv64-unknown-linux-ohos"), "{riscv}");

    let gnu = ohos_lldb_server_abi_dir(&triple("aarch64-unknown-linux-gnu"))
        .expect_err("non-OHOS triple must fail")
        .to_string();
    assert!(gnu.contains("OpenHarmony target triple"), "{gnu}");
}

/// UT: missing lldb-server errors list concrete candidates or the clang
/// `<version>` pattern plus the HMS path.
#[test]
fn ohos_lldb_server_missing_lists_candidate_paths() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let tools = ohos_tools_for_test(dir.path());

    let error = tools
        .lldb_server(&triple("aarch64-unknown-linux-ohos"))
        .expect_err("empty SDK must fail")
        .to_string()
        .replace('\\', "/");
    assert!(
        error.contains("llvm/lib/clang/<version>/bin/aarch64-linux-ohos/lldb-server"),
        "{error}"
    );
    assert!(
        error.contains("hms/native/lldb/aarch64-linux-ohos/lldb-server"),
        "{error}"
    );
    assert!(error.contains("OHOS_SDK_HOME"), "{error}");

    std::fs::create_dir_all(dir.path().join("native/llvm/lib/clang/15.0.4"))
        .expect("create clang version dir");
    let error = tools
        .lldb_server(&triple("aarch64-unknown-linux-ohos"))
        .expect_err("missing binary must fail")
        .to_string()
        .replace('\\', "/");
    assert!(
        error.contains("llvm/lib/clang/15.0.4/bin/aarch64-linux-ohos/lldb-server"),
        "{error}"
    );
    assert!(!error.contains("<version>"), "{error}");
}

/// UT: known OHOS architectures map to their device ABI directory names.
#[test]
fn ohos_lldb_server_abi_dir_maps_known_architectures() {
    assert_eq!(
        ohos_lldb_server_abi_dir(&triple("aarch64-unknown-linux-ohos")).expect("aarch64"),
        "aarch64-linux-ohos"
    );
    assert_eq!(
        ohos_lldb_server_abi_dir(&triple("armv7-unknown-linux-ohos")).expect("arm"),
        "arm-linux-ohos"
    );
    assert_eq!(
        ohos_lldb_server_abi_dir(&triple("x86_64-unknown-linux-ohos")).expect("x86_64"),
        "x86_64-linux-ohos"
    );
}
