use super::*;
use std::fs;

fn temp_test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dx-ohos-ffi-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

fn write_plugin_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(dir.join("nested")).expect("create plugin dir");
    fs::write(dir.join("Index.ets"), format!("// {name} plugin\n")).expect("write Index.ets");
    fs::write(dir.join("nested").join("helper.ets"), "// helper\n").expect("write helper");
    dir
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn leak(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

#[test]
fn ohos_ffi_plan_and_validation_errors() {
    let root = temp_test_dir("plan");
    let echo_dir = write_plugin_dir(&root, "echo");
    let echo_path = echo_dir.to_string_lossy().to_string();
    let other_path = root.join("other").to_string_lossy().to_string();

    let metas = vec![
        OhosPluginMetadata::new("echo", leak(echo_path.clone())),
        OhosPluginMetadata::new("echo", leak(echo_path.clone())),
    ];
    let plans = plan_ohos_plugins(&metas).expect("duplicate plan should succeed");
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].name, "echo");
    assert_eq!(plans[0].source_dir, echo_dir);

    let conflict = vec![
        OhosPluginMetadata::new("echo", leak(echo_path.clone())),
        OhosPluginMetadata::new("echo", leak(other_path.clone())),
    ];
    let err = plan_ohos_plugins(&conflict).expect_err("conflicting paths should fail");
    let err = err.to_string();
    assert!(
        err.contains("conflicting source paths"),
        "unexpected error: {err}"
    );
    assert!(
        err.contains(&echo_path),
        "missing first path in error: {err}"
    );
    assert!(
        err.contains(&other_path),
        "missing second path in error: {err}"
    );

    let invalid_upper =
        plan_ohos_plugins(&[OhosPluginMetadata::new("Echo", leak(echo_path.clone()))])
            .expect_err("uppercase name should fail");
    assert!(invalid_upper.to_string().contains("Echo"));
    let invalid_digit =
        plan_ohos_plugins(&[OhosPluginMetadata::new("2echo", leak(echo_path.clone()))])
            .expect_err("leading digit name should fail");
    assert!(invalid_digit.to_string().contains("2echo"));

    let missing_dir = root.join("missing");
    let missing_path = missing_dir.to_string_lossy().to_string();
    let err = write_ohos_ffi_plugins(
        &root.join("entry_ets"),
        &[OhosPluginMetadata::new("echo", leak(missing_path.clone()))],
    )
    .expect_err("missing source dir should fail");
    let err = err.to_string();
    assert!(err.contains("echo"), "missing plugin name: {err}");
    assert!(err.contains(&missing_path), "missing path: {err}");

    let no_index = root.join("no_index");
    fs::create_dir_all(&no_index).expect("create no_index dir");
    let no_index_path = no_index.to_string_lossy().to_string();
    let err = write_ohos_ffi_plugins(
        &root.join("entry_ets"),
        &[OhosPluginMetadata::new("echo", leak(no_index_path.clone()))],
    )
    .expect_err("missing Index.ets should fail");
    let err = err.to_string();
    assert!(err.contains("echo"), "missing plugin name: {err}");
    assert!(
        err.contains("Index.ets"),
        "missing Index.ets mention: {err}"
    );
    assert!(err.contains(&no_index_path), "missing path: {err}");

    cleanup(&root);
}

#[test]
fn ohos_ffi_write_plugins_copies_and_registers() {
    let root = temp_test_dir("write");
    let plugin_dir = write_plugin_dir(&root, "echo");
    let entry_ets = root.join("entry").join("ets");
    let plugins_ets = entry_ets.join("ffi").join("plugins.ets");

    // An existing plugins.ets is overwritten.
    fs::create_dir_all(entry_ets.join("ffi")).expect("create ffi dir");
    fs::write(&plugins_ets, "old").expect("write old plugins.ets");

    let source = leak(plugin_dir.to_string_lossy().to_string());
    write_ohos_ffi_plugins(&entry_ets, &[OhosPluginMetadata::new("echo", source)])
        .expect("write plugins should succeed");

    assert_eq!(
        fs::read_to_string(entry_ets.join("plugins").join("echo").join("Index.ets"))
            .expect("read copied Index.ets"),
        fs::read_to_string(plugin_dir.join("Index.ets")).expect("read source Index.ets")
    );
    assert_eq!(
        fs::read_to_string(
            entry_ets
                .join("plugins")
                .join("echo")
                .join("nested")
                .join("helper.ets")
        )
        .expect("read copied helper"),
        "// helper\n"
    );
    let rendered = fs::read_to_string(&plugins_ets).expect("read plugins.ets");
    assert!(
        rendered.contains("import create_echo from \"../plugins/echo/Index\";"),
        "unexpected plugins.ets: {rendered}"
    );
    assert!(
        rendered.contains("registerFfiProvider(\"echo\", create_echo());"),
        "unexpected plugins.ets: {rendered}"
    );

    cleanup(&root);
}

/// UT for the OHOS FFI template contract.
/// # Brief: the bundled ArkTS templates keep the wire protocol entry points the generated bridge relies on.
#[test]
fn ut_ffi_templates_contract() {
    assert!(OHOS_FFI_BRIDGE_PLUGIN_ETS.contains("\"std.string\""));
    assert!(OHOS_FFI_BRIDGE_PLUGIN_ETS.contains("JSON.parse"));
    assert!(OHOS_FFI_BRIDGE_PLUGIN_ETS.contains("Array.isArray"));
    assert!(OHOS_FFI_BRIDGE_PLUGIN_ETS.contains("invokeFfiProvider"));
    assert!(OHOS_FFI_REGISTRY_ETS.contains("interface FfiPluginProvider"));
    assert!(OHOS_FFI_REGISTRY_ETS.contains("invoke(method: string, args: string[]): string"));
    assert!(OHOS_FFI_PLUGINS_ETS.contains("export {};"));
}

#[test]
fn ohos_ffi_write_plugins_empty_default() {
    let root = temp_test_dir("empty");
    let entry_ets = root.join("entry").join("ets");
    fs::create_dir_all(entry_ets.join("plugins")).expect("create plugins dir");
    fs::write(entry_ets.join("plugins").join("old.txt"), "stale").expect("write stale file");

    write_ohos_ffi_plugins(&entry_ets, &[]).expect("empty write should succeed");

    let rendered =
        fs::read_to_string(entry_ets.join("ffi").join("plugins.ets")).expect("read plugins.ets");
    assert_eq!(rendered, "// Generated by dx. Do not edit.\nexport {};\n");
    assert!(!entry_ets.join("plugins").join("old.txt").exists());
    assert!(entry_ets.join("plugins").is_dir());

    cleanup(&root);
}
