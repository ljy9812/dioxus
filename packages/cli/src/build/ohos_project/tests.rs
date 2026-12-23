use super::*;
use crate::build::ohos_manifest::{
    ohos_template_settings, OhosPermissionEntry, OhosPermissionReason,
    DEFAULT_OHOS_COMPATIBLE_SDK_VERSION, DEFAULT_OHOS_RUNTIME_OS,
};
use crate::DioxusConfig;
use std::fs;

const BUILD_PROFILE_TEMPLATE: &str =
    include_str!("../../../assets/ohos/gen/build-profile.json5.hbs");

fn hbs_data() -> OhosHandlebarsObjects {
    OhosHandlebarsObjects {
        app_name: "Demo".to_string(),
        bundle_name: "com.example.demo".to_string(),
        description: "Description".to_string(),
        module_name: "demo".to_string(),
        version: "0.1.0".to_string(),
        version_code: 100,
        ability_deps: Vec::new(),
        ability_modules: Vec::new(),
        request_permissions: Vec::<OhosPermissionEntry>::new(),
        permission_reasons: Vec::<OhosPermissionReason>::new(),
        ohos_background_modes: Vec::new(),
        notification_scheme: "dioxus".to_string(),
        deep_link_skills: Vec::new(),
        signing_configs_json: "[]".to_string(),
        signing_config: None,
        compatible_sdk_version: DEFAULT_OHOS_COMPATIBLE_SDK_VERSION.to_string(),
        runtime_os: DEFAULT_OHOS_RUNTIME_OS.to_string(),
    }
}

fn render_build_profile(
    signing_configs_json: &str,
    signing_config: Option<&str>,
    compatible_sdk_version: &str,
    runtime_os: &str,
) -> String {
    let mut data = hbs_data();
    data.signing_configs_json = signing_configs_json.to_string();
    data.signing_config = signing_config.map(str::to_string);
    data.compatible_sdk_version = compatible_sdk_version.to_string();
    data.runtime_os = runtime_os.to_string();
    render_ohos_template(BUILD_PROFILE_TEMPLATE, &data).expect("render build profile")
}

fn write_module_json5(module_dir: &Path, content: &str) -> PathBuf {
    let manifest = module_dir.join("src").join("main").join("module.json5");
    fs::create_dir_all(manifest.parent().expect("manifest parent")).expect("create dirs");
    fs::write(&manifest, content).expect("write module.json5");
    manifest
}

fn write_file(path: &Path, contents: &[u8]) {
    fs::create_dir_all(path.parent().expect("file parent")).expect("create dirs");
    fs::write(path, contents).expect("write fixture");
}

/// UT: install is skipped only when oh_modules exists with the same
/// fingerprint.
#[test]
fn ohos_install_needed_false_when_fingerprint_matches() {
    assert!(!ohos_install_needed(true, Some("abc"), "abc"));
    assert!(ohos_install_needed(true, Some("old"), "abc"));
    assert!(ohos_install_needed(true, None, "abc"));
    assert!(ohos_install_needed(false, Some("abc"), "abc"));
}

/// UT: fingerprints are stable, order-independent and include every
/// vendored manifest.
#[test]
fn ohos_dependency_fingerprint_is_stable_and_order_independent() {
    let a = (
        PathBuf::from("vendor/a/oh-package.json5"),
        "{\"a\":1}".to_string(),
    );
    let b = (
        PathBuf::from("vendor/b/oh-package.json5"),
        "{\"b\":1}".to_string(),
    );
    let first = ohos_dependency_fingerprint(&[a.clone(), b.clone()]);
    let second = ohos_dependency_fingerprint(&[b.clone(), a.clone()]);
    assert_eq!(first, second);
    assert_eq!(first.len(), 16);
    assert!(first
        .chars()
        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

    let changed_b = (b.0.clone(), "{\"b\":2}".to_string());
    assert_ne!(first, ohos_dependency_fingerprint(&[a.clone(), changed_b]));
    let changed_a = (a.0.clone(), "{\"a\":2}".to_string());
    assert_ne!(first, ohos_dependency_fingerprint(&[changed_a, b]));
}

/// UT: dependency manifest collection covers root, entry and vendored
/// manifests recursively and reports unreadable required manifests.
#[test]
fn ohos_dependency_manifests_collect_root_entry_and_vendor() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write_file(&root.join("oh-package.json5"), b"{\"root\":true}");
    write_file(
        &root.join("entry").join("oh-package.json5"),
        b"{\"entry\":true}",
    );
    write_file(
        &root.join("vendor").join("a").join("oh-package.json5"),
        b"{\"a\":1}",
    );
    write_file(
        &root
            .join("vendor")
            .join("nested")
            .join("b")
            .join("oh-package.json5"),
        b"{\"b\":1}",
    );

    let manifests = collect_ohos_dependency_manifests(root).expect("collect manifests");
    let paths: Vec<String> = manifests
        .iter()
        .map(|(path, _)| path.to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(
        paths,
        vec![
            "oh-package.json5",
            "entry/oh-package.json5",
            "vendor/a/oh-package.json5",
            "vendor/nested/b/oh-package.json5",
        ]
    );

    let before = ohos_dependency_fingerprint(&manifests);
    write_file(
        &root
            .join("vendor")
            .join("nested")
            .join("b")
            .join("oh-package.json5"),
        b"{\"b\":2}",
    );
    let after = ohos_dependency_fingerprint(
        &collect_ohos_dependency_manifests(root).expect("collect manifests"),
    );
    assert_ne!(before, after);

    fs::remove_file(root.join("entry").join("oh-package.json5")).expect("remove entry");
    let error = collect_ohos_dependency_manifests(root)
        .expect_err("missing entry manifest must fail")
        .to_string();
    assert!(error.contains("oh-package.json5"), "{error}");
}

/// UT: a changed fingerprint cleans all ohpm state before reinstalling.
#[test]
fn ohos_install_needed_and_clean_removes_state() {
    assert!(ohos_install_needed(true, Some("h1"), "h2"));

    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write_file(&root.join("oh_modules").join("pkg").join("a.txt"), b"a");
    write_file(
        &root
            .join("entry")
            .join("oh_modules")
            .join("pkg")
            .join("a.txt"),
        b"a",
    );
    write_file(&root.join("oh-package-lock.json5"), b"{}");
    write_file(&root.join("entry").join("oh-package-lock.json5"), b"{}");
    write_file(
        &root
            .join("vendor")
            .join("a")
            .join("oh_modules")
            .join("keep.txt"),
        b"keep",
    );

    clean_ohos_ohpm_state(root).expect("clean state");
    assert!(!root.join("oh_modules").exists());
    assert!(!root.join("entry").join("oh_modules").exists());
    assert!(!root.join("oh-package-lock.json5").exists());
    assert!(!root.join("entry").join("oh-package-lock.json5").exists());
    assert!(root
        .join("vendor")
        .join("a")
        .join("oh_modules")
        .join("keep.txt")
        .exists());
    clean_ohos_ohpm_state(root).expect("clean state is idempotent");
}

/// UT: stale ABI directories, stray files and old HAP outputs are removed
/// while the current ABI survives.
#[test]
fn ohos_clean_stale_artifacts_keeps_current_abi_and_removes_other_abi_and_outputs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write_file(&root.join("entry/libs/arm64-v8a/keep.so"), b"keep");
    write_file(&root.join("entry/libs/armeabi-v7a/stale.so"), b"stale");
    write_file(&root.join("entry/libs/stray.txt"), b"stray");
    write_file(
        &root.join("entry/build/default/outputs/default/entry-default-signed.hap"),
        b"hap",
    );

    ohos_clean_stale_artifacts(root, "arm64-v8a").expect("clean stale");
    assert!(root.join("entry/libs/arm64-v8a/keep.so").exists());
    assert!(!root.join("entry/libs/armeabi-v7a").exists());
    assert!(!root.join("entry/libs/stray.txt").exists());
    assert!(!root.join("entry/build/default/outputs").exists());
}

/// UT: first-build reset removes the whole libs and outputs directories.
#[test]
fn ohos_reset_ohos_build_outputs_removes_libs_and_outputs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write_file(&root.join("entry/libs/arm64-v8a/old.so"), b"old");
    write_file(
        &root.join("entry/build/default/outputs/default/entry-default-signed.hap"),
        b"hap",
    );

    ohos_reset_ohos_build_outputs(root).expect("reset outputs");
    assert!(!root.join("entry/libs").exists());
    assert!(!root.join("entry/build/default/outputs").exists());
}

/// UT: JSON string fields escape quotes, backslashes and control characters
/// while leaving HTML-looking characters untouched.
#[test]
fn ohos_template_escapes_json_string_fields() {
    let mut data = hbs_data();
    let description = "A&B<C>\"'\\\n\u{1}";
    data.description = description.to_string();
    let rendered = render_ohos_template("{{description}}", &data).expect("render template");
    assert_eq!(rendered, r#"A&B<C>\"'\\\n\u0001"#);
    let parsed: String =
        serde_json5::from_str(&format!("\"{rendered}\"")).expect("valid escaped JSON string");
    assert_eq!(parsed, description);
    for escaped in ["&amp;", "&lt;", "&gt;", "&quot;", "&#x27;"] {
        assert!(!rendered.contains(escaped), "{escaped} in {rendered}");
    }
}

/// UT: triple-stache signing JSON is inserted raw while the double-stache name
/// is escaped exactly once.
#[test]
fn ohos_signing_configs_json_is_not_escaped() {
    let signing_json = r#"[{"name":"a\"b"}]"#;
    let rendered = render_build_profile(
        signing_json,
        Some(r#"a"b"#),
        DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
        DEFAULT_OHOS_RUNTIME_OS,
    );
    assert!(
        rendered.contains(r#""signingConfigs": [{"name":"a\"b"}]"#),
        "{rendered}"
    );
    let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
    assert_eq!(
        value["app"]["signingConfigs"][0]["name"].as_str(),
        Some("a\"b")
    );
    assert_eq!(
        value["app"]["products"][0]["signingConfig"].as_str(),
        Some("a\"b")
    );
    assert!(!rendered.contains(r#"\\\"b"#), "{rendered}");
}

/// UT: the JSON escape helper escapes control characters per RFC 8259.
#[test]
fn ohos_escape_escapes_control_characters() {
    assert_eq!(escape_ohos_json_string("\u{0}"), r"\u0000");
    assert_eq!(escape_ohos_json_string("\u{1f}"), r"\u001f");
    assert_eq!(escape_ohos_json_string("\t"), r"\t");
    assert_eq!(escape_ohos_json_string("\r"), r"\r");
    assert_eq!(escape_ohos_json_string("\u{8}"), r"\b");
    assert_eq!(escape_ohos_json_string("\u{c}"), r"\f");
    assert_eq!(escape_ohos_json_string("'&<>你好"), "'&<>你好");
    assert_eq!(escape_ohos_json_string("\"\\\n"), r#"\"\\\n"#);
}

/// UT: template data drops unused fields and every shipped template renders.
#[test]
fn ohos_handlebars_data_omits_unused_fields() {
    let value = serde_json::to_value(hbs_data()).expect("serialize data");
    let object = value.as_object().expect("object");
    assert!(!object.contains_key("library_name"), "{value}");
    assert!(!object.contains_key("project_name"), "{value}");

    let gen = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ohos/gen");
    let mut templates = Vec::new();
    collect_hbs_files(&gen, &mut templates);
    assert!(
        !templates.is_empty(),
        "expected templates under {}",
        gen.display()
    );
    for template in templates {
        let source = fs::read_to_string(&template).expect("read template");
        render_ohos_template(&source, &hbs_data())
            .unwrap_or_else(|error| panic!("{}: {error}", template.display()));
    }
}

fn collect_hbs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read template dir") {
        let entry = entry.expect("template entry");
        let path = entry.path();
        if path.is_dir() {
            collect_hbs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "hbs") {
            out.push(path);
        }
    }
}

/// UT: default description replaces the placeholder with an app-specific one.
#[test]
fn ohos_default_description_is_not_placeholder() {
    assert_eq!(
        crate::build::ohos_default_description(None, "my-app"),
        "my-app (Dioxus OHOS app)"
    );
    assert_eq!(
        crate::build::ohos_default_description(Some("Custom"), "my-app"),
        "Custom"
    );
    let rendered = render_ohos_template("{{description}}", &hbs_data()).expect("render");
    assert!(!rendered.contains("Please describe the basic information."));
}

/// UT: EntryAbility logs fullscreen layout failures instead of swallowing them.
#[test]
fn ohos_entry_ability_logs_fullscreen_failure() {
    let rendered = render_ohos_template(
        include_str!(
            "../../../assets/ohos/gen/entry/src/main/ets/entryability/EntryAbility.ets.hbs"
        ),
        &hbs_data(),
    )
    .expect("render EntryAbility.ets");
    assert!(!rendered.contains(".catch(() => {})"), "{rendered}");
    assert!(rendered.contains("console.error"), "{rendered}");
    assert!(rendered.contains("setWindowLayoutFullScreen"), "{rendered}");
}

/// UT: the legacy Index page and main_pages profile are no longer generated.
#[test]
fn ohos_project_omits_legacy_index_page() {
    let gen = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ohos/gen");
    assert!(!gen.join("entry/src/main/ets/pages/Index.ets.hbs").exists());
    assert!(!gen
        .join("entry/src/main/resources/base/profile/main_pages.json")
        .exists());

    let rendered = render_ohos_template(
        include_str!("../../../assets/ohos/gen/entry/src/main/module.json5.hbs"),
        &hbs_data(),
    )
    .expect("render module.json5");
    assert!(!rendered.contains("main_pages"), "{rendered}");
    let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
    assert!(value["module"].get("pages").is_none(), "{rendered}");

    let source = include_str!("../request.rs");
    assert!(
        !source.contains("Index.ets.hbs"),
        "request.rs writes Index.ets"
    );
    assert!(
        !source.contains("main_pages.json"),
        "request.rs writes main_pages.json"
    );
}

/// UT: missing metadata gets a single Api11ArkTSCheck entry.
#[test]
fn skip_arkts_inserts_metadata_when_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest = write_module_json5(dir.path(), r#"{"module":{"name":"x"}}"#);
    skip_arkts_api11_check(dir.path()).expect("insert metadata");
    let source = fs::read_to_string(&manifest).expect("read module.json5");
    assert_eq!(source.matches("\"metadata\"").count(), 1, "{source}");
    let value: serde_json::Value = serde_json5::from_str(&source).expect("valid json5");
    let metadata = value
        .get("module")
        .and_then(|module| module.get("metadata"))
        .and_then(|metadata| metadata.as_array())
        .expect("metadata array");
    assert_eq!(metadata.len(), 1);
    assert_eq!(
        metadata[0].get("name").and_then(|name| name.as_str()),
        Some("Api11ArkTSCheck")
    );
    assert_eq!(
        metadata[0].get("value").and_then(|value| value.as_str()),
        Some("SkipArkTSCheckInApi11")
    );
}

/// UT: existing metadata is appended to without duplicating the key.
#[test]
fn skip_arkts_appends_without_duplicate_key() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest = write_module_json5(
        dir.path(),
        r#"{"module":{"metadata":[{"name":"other","value":"1"}]}}"#,
    );
    skip_arkts_api11_check(dir.path()).expect("append metadata");
    let source = fs::read_to_string(&manifest).expect("read module.json5");
    assert_eq!(source.matches("\"metadata\"").count(), 1, "{source}");
    let value: serde_json::Value = serde_json5::from_str(&source).expect("valid json5");
    let metadata = value
        .get("module")
        .and_then(|module| module.get("metadata"))
        .and_then(|metadata| metadata.as_array())
        .expect("metadata array");
    assert_eq!(metadata.len(), 2);
    assert!(metadata
        .iter()
        .any(|item| item.get("name").and_then(|name| name.as_str()) == Some("other")));
    assert!(metadata.iter().any(|item| {
        item.get("name").and_then(|name| name.as_str()) == Some("Api11ArkTSCheck")
    }));
}

/// UT: existing Api11ArkTSCheck is left byte-for-byte untouched.
#[test]
fn skip_arkts_is_idempotent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let original =
        r#"{"module":{"metadata":[{"name":"Api11ArkTSCheck","value":"SkipArkTSCheckInApi11"}]}}"#;
    let manifest = write_module_json5(dir.path(), original);
    skip_arkts_api11_check(dir.path()).expect("already opted out");
    assert_eq!(
        fs::read_to_string(&manifest).expect("read module.json5"),
        original
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let manifest = write_module_json5(dir.path(), r#"{"module":{"name":"x"}}"#);
    skip_arkts_api11_check(dir.path()).expect("first patch");
    let first = fs::read_to_string(&manifest).expect("read module.json5");
    skip_arkts_api11_check(dir.path()).expect("second patch");
    assert_eq!(
        fs::read_to_string(&manifest).expect("read module.json5"),
        first
    );
}

/// UT: malformed manifests and missing modules report errors containing the
/// manifest path instead of silently succeeding.
#[test]
fn skip_arkts_propagates_invalid_json5_and_missing_module() {
    let dir = tempfile::tempdir().expect("tempdir");
    let manifest = write_module_json5(dir.path(), "{not json5");
    let error = skip_arkts_api11_check(dir.path())
        .expect_err("invalid json5 must fail")
        .to_string();
    assert!(error.contains("module.json5"), "{error}");

    write_module_json5(dir.path(), r#"{"module": 1}"#);
    let error = skip_arkts_api11_check(dir.path())
        .expect_err("non-object module must fail")
        .to_string();
    assert!(
        error.contains(&manifest.to_string_lossy().to_string()),
        "{error}"
    );

    write_module_json5(dir.path(), r#"{"module":{"metadata":"x"}}"#);
    let error = skip_arkts_api11_check(dir.path())
        .expect_err("non-array metadata must fail")
        .to_string();
    assert!(error.contains("metadata"), "{error}");
    assert!(error.contains("module.json5"), "{error}");

    let missing_dir = tempfile::tempdir().expect("tempdir");
    let error = skip_arkts_api11_check(missing_dir.path())
        .expect_err("missing manifest must fail")
        .to_string();
    assert!(error.contains("module.json5"), "{error}");
}

/// UT: default build-profile renders the default SDK/runtime and omits any
/// signingConfig reference.
#[test]
fn build_profile_renders_default_sdk_runtime_and_no_signing_config() {
    let settings = ohos_template_settings(&DioxusConfig::default()).expect("default settings");
    assert_eq!(settings.compatible_sdk_version, "5.0.0(12)");
    assert_eq!(settings.runtime_os, "HarmonyOS");

    let rendered = render_build_profile(
        "[]",
        None,
        &settings.compatible_sdk_version,
        &settings.runtime_os,
    );
    assert!(
        rendered.contains("\"compatibleSdkVersion\": \"5.0.0(12)\""),
        "{rendered}"
    );
    assert!(
        rendered.contains("\"runtimeOS\": \"HarmonyOS\""),
        "{rendered}"
    );
    assert!(rendered.contains("\"signingConfigs\": []"), "{rendered}");
    assert!(!rendered.contains("\"signingConfig\":"), "{rendered}");
    let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
    let product = &value["app"]["products"][0];
    assert!(product.get("signingConfig").is_none());
}

/// UT: configured SDK/runtime values are rendered and validated.
#[test]
fn build_profile_uses_configured_sdk_runtime() {
    let mut config = DioxusConfig::default();
    config.ohos.compatible_sdk_version = Some("5.1.0(13)".to_string());
    config.ohos.runtime_os = Some("OpenHarmony".to_string());
    let settings = ohos_template_settings(&config).expect("configured settings");
    assert_eq!(settings.compatible_sdk_version, "5.1.0(13)");
    assert_eq!(settings.runtime_os, "OpenHarmony");
    let rendered = render_build_profile(
        "[]",
        None,
        &settings.compatible_sdk_version,
        &settings.runtime_os,
    );
    assert!(
        rendered.contains("\"compatibleSdkVersion\": \"5.1.0(13)\""),
        "{rendered}"
    );
    assert!(
        rendered.contains("\"runtimeOS\": \"OpenHarmony\""),
        "{rendered}"
    );

    for field in ["compatible_sdk_version", "runtime_os"] {
        for invalid in ["", " ", "bad\"value", "line\nbreak"] {
            let mut config = DioxusConfig::default();
            match field {
                "compatible_sdk_version" => {
                    config.ohos.compatible_sdk_version = Some(invalid.to_string())
                }
                _ => config.ohos.runtime_os = Some(invalid.to_string()),
            }
            let error = ohos_template_settings(&config)
                .expect_err("invalid setting must fail")
                .to_string();
            assert!(error.contains(field), "{field} {invalid:?}: {error}");
        }
    }
}

/// UT: previous signing configs are merged and the rendered product
/// references the first config name; a missing profile references nothing.
#[test]
fn build_profile_merges_signing_configs_and_references_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("build-profile.json5");
    fs::write(
        &path,
        r#"{"app":{"signingConfigs":[{"name":"myDebug","type":"HarmonyOS"}]}}"#,
    )
    .expect("write profile");
    let (json, name) = previous_ohos_signing_profile(&path)
        .expect("read previous profile")
        .expect("signing configs present");
    assert_eq!(name, "myDebug");
    let rendered = render_build_profile(
        &json,
        Some(&name),
        DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
        DEFAULT_OHOS_RUNTIME_OS,
    );
    let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
    let configs = value["app"]["signingConfigs"]
        .as_array()
        .expect("signingConfigs array");
    assert_eq!(configs.len(), 1);
    assert_eq!(
        configs[0].get("name").and_then(|name| name.as_str()),
        Some("myDebug")
    );
    assert_eq!(
        value["app"]["products"][0]
            .get("signingConfig")
            .and_then(|name| name.as_str()),
        Some("myDebug")
    );

    let missing = dir.path().join("missing.json5");
    assert!(previous_ohos_signing_profile(&missing)
        .expect("missing profile")
        .is_none());
    let rendered = render_build_profile(
        "[]",
        None,
        DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
        DEFAULT_OHOS_RUNTIME_OS,
    );
    let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
    assert!(value["app"]["products"][0].get("signingConfig").is_none());
}

/// UT: previous signing profiles with an invalid first `name`, non-array
/// signingConfigs or invalid JSON5 are rejected.
#[test]
fn previous_signing_profile_rejects_missing_first_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("build-profile.json5");
    for content in [
        r#"{"app":{"signingConfigs":[{}]}}"#,
        r#"{"app":{"signingConfigs":[{"name":""}]}}"#,
    ] {
        fs::write(&path, content).expect("write profile");
        let error = previous_ohos_signing_profile(&path)
            .expect_err("missing name must fail")
            .to_string();
        assert!(error.contains("name"), "{error}");
        assert!(
            error.contains(&path.display().to_string()),
            "missing signing name error must include the profile path: {error}"
        );
    }

    fs::write(&path, r#"{"app":{"signingConfigs":{}}}"#).expect("write profile");
    assert!(previous_ohos_signing_profile(&path).is_err());

    fs::write(&path, "{not json5").expect("write profile");
    let error = previous_ohos_signing_profile(&path)
        .expect_err("invalid json5 must fail")
        .to_string();
    assert!(error.contains("build-profile.json5"), "{error}");

    fs::write(&path, r#"{"app":{"signingConfigs":[]}}"#).expect("write profile");
    assert!(previous_ohos_signing_profile(&path)
        .expect("empty array")
        .is_none());
}

/// UT: signing config names are JSON-escaped by the template engine exactly once.
#[test]
fn signing_config_name_is_escaped_for_template() {
    assert_eq!(escape_ohos_json_string("myDebug"), "myDebug");
    assert_eq!(escape_ohos_json_string(r#"a"b\c"#), r#"a\"b\\c"#);
    let rendered = render_build_profile(
        "[]",
        Some(r#"a"b"#),
        DEFAULT_OHOS_COMPATIBLE_SDK_VERSION,
        DEFAULT_OHOS_RUNTIME_OS,
    );
    let value: serde_json::Value = serde_json5::from_str(&rendered).expect("valid json5");
    assert_eq!(
        value["app"]["products"][0]
            .get("signingConfig")
            .and_then(|name| name.as_str()),
        Some("a\"b")
    );
}

/// UT: generated template assets no longer ship unused C++/test scaffolding.
#[test]
fn ohos_templates_drop_unused_cpp_and_ohos_test() {
    let gen = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ohos/gen");
    assert!(!gen.join("entry/src/main/cpp").exists());
    assert!(!gen
        .join("entry/src/main/resources/base/element/float.json")
        .exists());
    let entry_profile = include_str!("../../../assets/ohos/gen/entry/build-profile.json5");
    assert!(!entry_profile.contains("ohosTest"));
    let entry_package = include_str!("../../../assets/ohos/gen/entry/oh-package.json5.hbs");
    assert!(!entry_package.contains("src/main/cpp"));
    let root_package = include_str!("../../../assets/ohos/gen/oh-package.json5.hbs");
    assert!(!root_package.contains("hypium"));
    assert!(!root_package.contains("hamock"));
}

/// UT: custom icons survive generation while missing files get the
/// placeholder PNG.
#[test]
fn placeholder_icon_preserves_custom_png() {
    const CUSTOM_BYTES: &[u8] = b"CUSTOM_BYTES";
    let dir = tempfile::tempdir().expect("tempdir");
    let custom = dir.path().join("custom.png");
    fs::write(&custom, CUSTOM_BYTES).expect("write custom icon");
    write_ohos_placeholder_png(&custom).expect("preserve custom");
    assert_eq!(fs::read(&custom).expect("read custom"), CUSTOM_BYTES);

    let missing = dir.path().join("missing.png");
    write_ohos_placeholder_png(&missing).expect("write placeholder");
    let bytes = fs::read(&missing).expect("read placeholder");
    assert!(bytes.starts_with(&[0x89, 0x50, 0x4e, 0x47]));
    assert_eq!(bytes, PLACEHOLDER_PNG);

    let existing_placeholder = dir.path().join("placeholder.png");
    fs::write(&existing_placeholder, PLACEHOLDER_PNG).expect("write placeholder");
    write_ohos_placeholder_png(&existing_placeholder).expect("rewrite placeholder");
    assert_eq!(
        fs::read(&existing_placeholder).expect("read placeholder"),
        PLACEHOLDER_PNG
    );
}

/// UT: an empty icon file is treated as missing and overwritten with the
/// placeholder PNG.
#[test]
fn placeholder_icon_overwrites_empty_custom_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let custom = dir.path().join("empty.png");
    fs::write(&custom, b"").expect("write empty custom icon");
    write_ohos_placeholder_png(&custom).expect("overwrite empty custom icon");
    assert_eq!(
        fs::read(&custom).expect("read custom icon"),
        PLACEHOLDER_PNG
    );
}

/// UT: a missing icon file is written with the placeholder PNG bytes.
#[test]
fn placeholder_icon_writes_when_missing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("missing.png");
    assert!(!missing.exists());
    write_ohos_placeholder_png(&missing).expect("write placeholder");
    assert_eq!(
        fs::read(&missing).expect("read placeholder"),
        PLACEHOLDER_PNG
    );
}

const PNG_HEADER: &[u8] = b"\x89PNG\r\n\x1a\n";

fn app_icon_targets(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("AppScope/resources/base/media/background.png"),
        root.join("AppScope/resources/base/media/foreground.png"),
        root.join("entry/src/main/resources/base/media/background.png"),
        root.join("entry/src/main/resources/base/media/foreground.png"),
        root.join("entry/src/main/resources/base/media/startIcon.png"),
    ]
}

fn create_app_icon_dirs(root: &Path) {
    fs::create_dir_all(root.join("AppScope/resources/base/media")).expect("create app scope media");
    fs::create_dir_all(root.join("entry/src/main/resources/base/media"))
        .expect("create entry media");
}

fn assert_all_targets(root: &Path, expected: &[u8]) {
    for target in app_icon_targets(root) {
        assert_eq!(
            fs::read(&target).unwrap_or_else(|e| panic!("{}: {e}", target.display())),
            expected,
            "{}",
            target.display()
        );
    }
}

/// UT: without a configured icon every target gets the placeholder PNG.
#[test]
fn app_icons_missing_writes_placeholder_to_all_targets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, None, &mut |message| warnings.push(message.to_string()))
        .expect("write placeholders");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_all_targets(root, PLACEHOLDER_PNG);
}

/// UT: a valid configured PNG is copied byte-for-byte to all five targets.
#[test]
fn app_icons_valid_png_copied_to_all_targets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let source = dir.path().join("icon.png");
    let mut bytes = PNG_HEADER.to_vec();
    bytes.extend_from_slice(b"VALID_ICON_BYTES");
    fs::write(&source, &bytes).expect("write source icon");
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, Some(&source), &mut |message| {
        warnings.push(message.to_string())
    })
    .expect("copy configured icon");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_all_targets(root, &bytes);
}

/// UT: a configured icon path that does not exist warns and falls back to
/// the placeholder on every target.
#[test]
fn app_icons_missing_path_warns_and_falls_back() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let missing = dir.path().join("missing.png");
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, Some(&missing), &mut |message| {
        warnings.push(message.to_string())
    })
    .expect("fallback placeholder");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("OHOS app icon"), "{warnings:?}");
    assert!(
        warnings[0].contains("falling back to placeholder"),
        "{warnings:?}"
    );
    assert_all_targets(root, PLACEHOLDER_PNG);
}

/// UT: an empty configured icon file is rejected as an invalid PNG and falls
/// back to the placeholder.
#[test]
fn app_icons_empty_file_warns_and_falls_back() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let source = dir.path().join("empty.png");
    fs::write(&source, b"").expect("write empty icon");
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, Some(&source), &mut |message| {
        warnings.push(message.to_string())
    })
    .expect("fallback placeholder");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("is not a valid PNG"),
        "{warnings:?}"
    );
    assert_all_targets(root, PLACEHOLDER_PNG);
}

/// UT: a non-PNG configured icon warns and falls back to the placeholder,
/// overwriting existing custom content in the generated directory.
#[test]
fn app_icons_invalid_png_warns_and_falls_back() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let custom = app_icon_targets(root)[0].clone();
    fs::write(&custom, b"CUSTOM").expect("write custom target");
    let source = dir.path().join("icon.png");
    fs::write(&source, b"NOT_A_PNG").expect("write invalid icon");
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, Some(&source), &mut |message| {
        warnings.push(message.to_string())
    })
    .expect("fallback placeholder");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("OHOS app icon"),
        "{warnings:?}"
    );
    assert!(
        warnings[0].contains("is not a valid PNG"),
        "{warnings:?}"
    );
    assert_all_targets(root, PLACEHOLDER_PNG);
}

/// UT: without a configured icon existing custom icon content is preserved.
#[test]
fn app_icons_without_config_preserves_custom_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let custom = app_icon_targets(root)[1].clone();
    fs::write(&custom, b"CUSTOM_BYTES").expect("write custom target");
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, None, &mut |message| warnings.push(message.to_string()))
        .expect("write placeholders");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(fs::read(&custom).expect("read custom"), b"CUSTOM_BYTES");
    for target in app_icon_targets(root) {
        if target == custom {
            continue;
        }
        assert_eq!(
            fs::read(&target).expect("read target"),
            PLACEHOLDER_PNG,
            "{}",
            target.display()
        );
    }
}

/// UT: without a configured icon an empty target file is treated as missing
/// and overwritten with the placeholder.
#[test]
fn app_icons_without_config_overwrites_empty_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    create_app_icon_dirs(root);
    let empty = app_icon_targets(root)[2].clone();
    fs::write(&empty, b"").expect("write empty target");
    let mut warnings = Vec::new();
    write_ohos_app_icons_with(root, None, &mut |message| warnings.push(message.to_string()))
        .expect("write placeholders");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(fs::read(&empty).expect("read target"), PLACEHOLDER_PNG);
}

/// UT: build_ohos_app_dir delegates icon writing to write_ohos_app_icons_with.
#[test]
fn build_ohos_app_dir_uses_write_ohos_app_icons() {
    let source = include_str!("../request.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    assert!(
        !production.contains("write_ohos_placeholder_png"),
        "request.rs must not call write_ohos_placeholder_png directly"
    );
    assert!(
        production.contains("write_ohos_app_icons_with"),
        "request.rs must use write_ohos_app_icons_with"
    );
}
