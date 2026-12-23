use super::*;
use std::fs;
use tempfile::TempDir;

const SCAFFOLD_MAIN_RS: &str = r#"use dioxus::prelude::*;

fn main() {
dioxus::launch(App);
}

#[component]
fn App() -> Element {
rsx! {
    div { "hello" }
}
}
"#;

const SCAFFOLD_CARGO_TOML: &str = r#"[package]
name = "hello-ohos"
version = "0.1.0"
edition = "2021"

[dependencies]
dioxus = { version = "0.7.0", features = [] }

[features]
default = ["web"]
web = ["dioxus/web"]
desktop = ["dioxus/desktop"]
"#;

fn write_fixture(dir: &Path, cargo_toml: &str, main_rs: &str) -> Result<()> {
    fs::create_dir_all(dir.join("src"))?;
    fs::write(dir.join("Cargo.toml"), cargo_toml)?;
    fs::write(dir.join("src").join("main.rs"), main_rs)?;
    fs::write(dir.join("README.md"), "# Demo\n")?;
    Ok(())
}

fn scaffold_fixture() -> Result<(TempDir, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    Ok((dir, app))
}

fn ohos_dependencies(doc: &toml_edit::DocumentMut) -> Option<&toml_edit::Table> {
    doc.get("target")?
        .get(r#"cfg(target_env = "ohos")"#)?
        .get("dependencies")?
        .as_table()
}

fn inline_dep<'a>(table: &'a toml_edit::Table, name: &str) -> Option<&'a toml_edit::InlineTable> {
    table.get(name)?.as_value()?.as_inline_table()
}

fn snapshot_files(dir: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    for name in [
        "Cargo.toml",
        "src/main.rs",
        "src/lib.rs",
        "build.rs",
        "README.md",
    ] {
        files.push((name.to_string(), fs::read(dir.join(name))?));
    }
    Ok(files)
}

/// UT: default template without OHOS markers is skipped unless --ohos is passed.
#[test]
fn ohos_scaffold_gate_skips_default_template() -> Result<()> {
    let (_dir, app) = scaffold_fixture()?;
    let options = OhosScaffoldOptions {
        explicit_ohos: false,
        ..Default::default()
    };
    assert!(!should_adapt_ohos(&app, options.explicit_ohos));
    assert!(!adapt_ohos_scaffold_if_enabled(&app, &options)?);
    assert!(!app.join("src").join("lib.rs").exists());
    assert!(!app.join("build.rs").exists());
    Ok(())
}

/// UT: explicit --ohos adapts the default template completely.
#[test]
fn ohos_scaffold_explicit_flag_adapts_default_template() -> Result<()> {
    let (_dir, app) = scaffold_fixture()?;
    let options = OhosScaffoldOptions {
        explicit_ohos: true,
        ..Default::default()
    };
    assert!(should_adapt_ohos(&app, options.explicit_ohos));
    assert!(adapt_ohos_scaffold_if_enabled(&app, &options)?);
    let cargo = fs::read_to_string(app.join("Cargo.toml"))?;
    assert!(cargo.contains("cdylib"));
    let lib = fs::read_to_string(app.join("src").join("lib.rs"))?;
    assert!(lib.contains("with_openharmony_app"));
    let build = fs::read_to_string(app.join("build.rs"))?;
    assert!(build.contains("napi_build_ohos::setup()"));
    Ok(())
}

/// UT: each of the five project markers enables adaptation automatically.
#[test]
fn ohos_scaffold_marker_enables_adaptation() -> Result<()> {
    let dir = TempDir::new()?;
    let cases = [
        (
            "cargo-target-env",
            "Cargo.toml",
            "[package]\nname = \"x\"\n[target.'cfg(target_env = \"ohos\")']\n",
        ),
        (
            "cargo-ability",
            "Cargo.toml",
            "[package]\nname = \"x\"\n# openharmony-ability\n",
        ),
        ("dioxus-toml", "Dioxus.toml", "[ohos]\n"),
        (
            "lib-rs",
            "src/lib.rs",
            "fn x() { with_openharmony_app(); }\n",
        ),
        (
            "build-rs",
            "build.rs",
            "fn main() { napi_build_ohos::setup(); }\n",
        ),
    ];
    for (name, file, contents) in cases {
        let project = dir.path().join(name);
        let target = project.join(file);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, contents)?;
        assert!(is_ohos_project(&project), "marker {name} should enable");
    }
    assert!(!is_ohos_project(&dir.path().join("empty")));
    assert!(!should_adapt_ohos(&dir.path().join("empty"), false));
    Ok(())
}

/// UT: rlib is preserved and cdylib is appended.
#[test]
fn crate_type_merges_rlib_with_cdylib() -> Result<()> {
    let doc: toml_edit::DocumentMut = "[lib]\ncrate-type = [\"rlib\"]\n".parse()?;
    let merged = crate_type_merged_value(doc.get("lib").and_then(|lib| lib.get("crate-type")))?;
    let values = merged
        .as_array()
        .context("merged array")?
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(values, vec!["rlib", "cdylib"]);
    Ok(())
}

/// UT: an existing cdylib keeps its order and is not duplicated.
#[test]
fn crate_type_existing_cdylib_is_unchanged() -> Result<()> {
    let doc: toml_edit::DocumentMut = "[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n".parse()?;
    let merged = crate_type_merged_value(doc.get("lib").and_then(|lib| lib.get("crate-type")))?;
    let values = merged
        .as_array()
        .context("merged array")?
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(values, vec!["cdylib", "rlib"]);
    Ok(())
}

/// UT: missing crate-type becomes cdylib; a string value is an error.
#[test]
fn crate_type_missing_adds_cdylib() -> Result<()> {
    let none = crate_type_merged_value(None)?;
    let values = none
        .as_array()
        .context("array")?
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(values, vec!["cdylib"]);

    let doc: toml_edit::DocumentMut = "[lib]\ncrate-type = \"rlib\"\n".parse()?;
    let error = crate_type_merged_value(doc.get("lib").and_then(|lib| lib.get("crate-type")))
        .expect_err("string crate-type must fail")
        .to_string();
    assert!(error.contains("crate-type"), "{error}");
    Ok(())
}

/// UT: existing user lib.rs is preserved and the managed entry is appended.
#[test]
fn scaffold_preserves_existing_lib_rs_and_appends_entry() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    let lib_path = app.join("src").join("lib.rs");
    fs::write(&lib_path, "pub fn helper() {}\n")?;

    let outcome = write_ohos_lib_rs(&app, true)?;
    assert_eq!(outcome, LibWriteOutcome::Appended);
    let lib = fs::read_to_string(&lib_path)?;
    assert!(
        lib.starts_with(&format!("{OHOS_LIB_INNER_ATTR}\n")),
        "{lib}"
    );
    assert!(lib.contains("pub fn helper() {}\n"));
    assert!(lib.contains(OHOS_LIB_BEGIN));
    assert!(lib.contains(OHOS_LIB_END));
    assert!(lib.contains("with_openharmony_app"));
    Ok(())
}

/// UT: created template places the inner attribute at the top exactly once.
#[test]
fn scaffold_inner_attr_created_template_at_top() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    let outcome = write_ohos_lib_rs(&app, true)?;
    assert_eq!(outcome, LibWriteOutcome::Created);
    let lib = fs::read_to_string(app.join("src").join("lib.rs"))?;
    assert!(
        lib.starts_with(&format!("{OHOS_LIB_INNER_ATTR}\n")),
        "{lib}"
    );
    assert_eq!(lib.matches(OHOS_LIB_INNER_ATTR).count(), 1);
    let attr_index = lib.find(OHOS_LIB_INNER_ATTR).context("inner attr")?;
    let path_index = lib.find("#[path = \"main.rs\"]").context("main_app")?;
    assert!(path_index > attr_index);
    Ok(())
}

/// UT: appended and legacy-updated lib.rs keep the inner attribute at the top.
#[test]
fn scaffold_inner_attr_appended_and_legacy_idempotent() -> Result<()> {
    let dir = TempDir::new()?;

    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    let lib_path = app.join("src").join("lib.rs");
    fs::write(&lib_path, "pub fn helper() {}\n")?;
    assert_eq!(write_ohos_lib_rs(&app, true)?, LibWriteOutcome::Appended);
    let lib = fs::read_to_string(&lib_path)?;
    assert!(
        lib.starts_with(&format!("{OHOS_LIB_INNER_ATTR}\n")),
        "{lib}"
    );
    assert!(lib.contains("pub fn helper() {}"));
    let begin = lib.find(OHOS_LIB_BEGIN).context("begin marker")?;
    let end = lib.find(OHOS_LIB_END).context("end marker")?;
    assert!(!lib[begin..end].contains("#!["));
    assert_eq!(lib.matches(OHOS_LIB_INNER_ATTR).count(), 1);

    let app2 = dir.path().join("app2");
    write_fixture(&app2, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    let lib_path2 = app2.join("src").join("lib.rs");
    fs::write(&lib_path2, "\n// 你好\nfn x(){}\n")?;
    assert_eq!(write_ohos_lib_rs(&app2, true)?, LibWriteOutcome::Appended);
    let lib2 = fs::read_to_string(&lib_path2)?;
    assert!(
        lib2.starts_with(&format!("{OHOS_LIB_INNER_ATTR}\n")),
        "{lib2}"
    );
    assert!(lib2.contains("// 你好\nfn x(){}"));
    assert_eq!(lib2.matches(OHOS_LIB_INNER_ATTR).count(), 1);

    let app3 = dir.path().join("app3");
    write_fixture(&app3, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    let lib_path3 = app3.join("src").join("lib.rs");
    let old_block = format!(
        "pub fn helper() {{}}\n{OHOS_LIB_BEGIN}\n{OHOS_LIB_INNER_ATTR}\n\n#[path = \"main.rs\"]\nmod main_app;\n{OHOS_LIB_END}\n"
    );
    fs::write(&lib_path3, &old_block)?;
    assert_eq!(
        write_ohos_lib_rs(&app3, true)?,
        LibWriteOutcome::UpdatedManaged
    );
    let first = fs::read_to_string(&lib_path3)?;
    assert!(
        first.starts_with(&format!("{OHOS_LIB_INNER_ATTR}\n")),
        "{first}"
    );
    assert_eq!(first.matches(OHOS_LIB_INNER_ATTR).count(), 1);
    assert_eq!(write_ohos_lib_rs(&app3, true)?, LibWriteOutcome::Unchanged);
    assert_eq!(fs::read_to_string(&lib_path3)?, first);
    Ok(())
}

/// UT: the compile_error template does not write the inner attribute.
#[test]
fn scaffold_compile_error_template_has_no_inner_attr() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, "fn main() {}\n")?;
    let options = OhosScaffoldOptions {
        explicit_ohos: true,
        ..Default::default()
    };
    adapt_ohos_scaffold_with_options(&app, &options)?;
    let lib = fs::read_to_string(app.join("src").join("lib.rs"))?;
    assert!(
        !lib.contains("#![cfg_attr(not(target_env = \"ohos\")"),
        "{lib}"
    );
    assert!(lib.contains("compile_error!"));
    Ok(())
}

fn dioxus_path_fixture() -> PathBuf {
    PathBuf::from("C:/").join("dioxus")
}

fn source_key_assignment(key: &str) -> String {
    if key == "workspace" {
        "true".to_string()
    } else {
        format!("\"old-{key}\"")
    }
}

fn assert_rewritten_dioxus_dep(doc: &toml_edit::DocumentMut, expected_path: &str) -> Result<()> {
    let dep = doc["dependencies"]["dioxus"]
        .as_value()
        .and_then(|value| value.as_inline_table())
        .context("dioxus dependency must be an inline table")?;
    let keys = dep
        .iter()
        .map(|(key, _)| key.to_string())
        .collect::<std::collections::BTreeSet<_>>();
    let expected = [
        "path",
        "features",
        "default-features",
        "package",
        "optional",
        "custom-key",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys, expected);
    for source_key in DIOXUS_DEP_SOURCE_KEYS {
        if *source_key != "path" {
            assert!(dep.get(source_key).is_none(), "source key {source_key}");
        }
    }
    assert_eq!(
        dep.get("path").and_then(|v| v.as_str()),
        Some(expected_path)
    );
    let features = dep
        .get("features")
        .and_then(|v| v.as_array())
        .context("features array")?;
    let features = features
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>();
    assert_eq!(features, vec!["router"]);
    assert_eq!(
        dep.get("default-features").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        dep.get("package").and_then(|v| v.as_str()),
        Some("dioxus-pkg")
    );
    assert_eq!(dep.get("optional").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(dep.get("custom-key").and_then(|v| v.as_str()), Some("kept"));
    Ok(())
}

/// UT: rewriting the dioxus path removes all conflicting source keys.
#[test]
fn dioxus_path_removes_conflicting_source_keys() -> Result<()> {
    let dioxus_path = dioxus_path_fixture();
    let expected_path = "C:/dioxus";
    for key in DIOXUS_DEP_SOURCE_KEYS {
        let assignment = source_key_assignment(key);
        let inline_toml = format!(
            "[dependencies]\ndioxus = {{ {key} = {assignment}, features = [\"router\"], default-features = false, package = \"dioxus-pkg\", optional = true, custom-key = \"kept\" }}\n"
        );
        let mut inline_doc: toml_edit::DocumentMut = inline_toml.parse()?;
        rewrite_dioxus_dependency(&mut inline_doc, &dioxus_path)?;
        assert_rewritten_dioxus_dep(&inline_doc, expected_path)?;

        let table_toml = format!(
            "[dependencies.dioxus]\n{key} = {assignment}\nfeatures = [\"router\"]\ndefault-features = false\npackage = \"dioxus-pkg\"\noptional = true\ncustom-key = \"kept\"\n"
        );
        let mut table_doc: toml_edit::DocumentMut = table_toml.parse()?;
        rewrite_dioxus_dependency(&mut table_doc, &dioxus_path)?;
        assert_rewritten_dioxus_dep(&table_doc, expected_path)?;
    }
    Ok(())
}

/// UT: a string dioxus dependency becomes an inline table containing only path.
#[test]
fn dioxus_path_string_dependency_becomes_inline_table() -> Result<()> {
    let dioxus_path = dioxus_path_fixture();
    let mut doc: toml_edit::DocumentMut = "[dependencies]\ndioxus = \"0.7.0\"\n".parse()?;
    rewrite_dioxus_dependency(&mut doc, &dioxus_path)?;
    let dep = doc["dependencies"]["dioxus"]
        .as_value()
        .and_then(|value| value.as_inline_table())
        .context("dioxus dependency must be an inline table")?;
    let keys = dep
        .iter()
        .map(|(key, _)| key.to_string())
        .collect::<Vec<_>>();
    assert_eq!(keys, vec!["path"]);
    assert_eq!(dep.get("path").and_then(|v| v.as_str()), Some("C:/dioxus"));
    Ok(())
}

/// UT: other workspace dependencies are preserved unchanged.
#[test]
fn dioxus_path_preserves_other_workspace_dependencies() -> Result<()> {
    let dioxus_path = dioxus_path_fixture();
    let mut doc: toml_edit::DocumentMut =
        "[dependencies]\ndioxus = \"0.7.0\"\nserde = { workspace = true }\n".parse()?;
    rewrite_dioxus_dependency(&mut doc, &dioxus_path)?;
    let serde = doc["dependencies"]["serde"]
        .as_value()
        .and_then(|value| value.as_inline_table())
        .context("serde dependency must be an inline table")?;
    assert_eq!(serde.get("workspace").and_then(|v| v.as_bool()), Some(true));
    assert!(serde.get("path").is_none());
    Ok(())
}

/// UT: App with attributes, async, or unsafe is exported with pub while preserving syntax.
#[test]
fn app_export_rewrites_attr_async_private() -> Result<()> {
    let source = "#[component]\nasync fn App() -> Element {\n    rsx!{}\n}\n";
    let result = ensure_public_app(source);
    assert!(result.has_public_app);
    assert!(result.parse_error.is_none());
    let rewritten = result.rewritten.context("expected rewrite")?;
    assert!(rewritten.contains("#[component]"));
    assert!(rewritten.contains("pub async fn App()"), "{rewritten}");
    assert!(rewritten.contains("    rsx!{}\n"));

    let unsafe_result = ensure_public_app("unsafe fn App() {}\n");
    assert!(unsafe_result.has_public_app);
    let unsafe_rewritten = unsafe_result.rewritten.context("expected rewrite")?;
    assert!(
        unsafe_rewritten.contains("pub unsafe fn App()"),
        "{unsafe_rewritten}"
    );

    let unicode_result = ensure_public_app("// 你好\nasync fn App() {}\n");
    assert!(unicode_result.has_public_app);
    let unicode_rewritten = unicode_result.rewritten.context("expected rewrite")?;
    assert_eq!(unicode_rewritten, "// 你好\npub async fn App() {}\n");
    Ok(())
}

/// UT: crate-visible App is preserved and restricted visibility is replaced with pub.
#[test]
fn app_export_preserves_crate_visible_and_rewrites_restricted() -> Result<()> {
    for source in ["pub(crate) fn App() {}\n", "pub(super) fn App() {}\n"] {
        let result = ensure_public_app(source);
        assert!(result.has_public_app);
        assert!(result.parse_error.is_none());
        assert!(result.rewritten.is_none(), "{source}");
    }

    for source in [
        "pub(self) fn App() {}\n",
        "pub(in crate::views) fn App() {}\n",
    ] {
        let result = ensure_public_app(source);
        assert!(result.has_public_app, "{source}");
        let rewritten = result.rewritten.context("expected rewrite")?;
        assert!(rewritten.contains("pub fn App()"), "{rewritten}");
        assert!(!rewritten.contains("pub(self)"), "{rewritten}");
        assert!(!rewritten.contains("pub(in"), "{rewritten}");
    }
    Ok(())
}

/// UT: nested, missing, or invalid App sources are not rewritten.
#[test]
fn app_export_skips_nested_missing_and_invalid() -> Result<()> {
    let nested = ensure_public_app("mod inner { fn App() {} }\n");
    assert!(!nested.has_public_app);
    assert!(nested.parse_error.is_none());
    assert!(nested.rewritten.is_none());

    let missing = ensure_public_app("fn main() {}\n");
    assert!(!missing.has_public_app);
    assert!(missing.parse_error.is_none());
    assert!(missing.rewritten.is_none());

    let invalid = ensure_public_app("fn App( {\n");
    assert!(!invalid.has_public_app);
    assert!(invalid.parse_error.is_some());
    assert!(invalid.rewritten.is_none());

    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, "fn App( {\n")?;
    let main_path = app.join("src").join("main.rs");
    let before = fs::read_to_string(&main_path)?;
    assert!(!update_ohos_main_rs(&app)?);
    assert_eq!(fs::read_to_string(&main_path)?, before);
    Ok(())
}

/// UT: exporting App is idempotent on the rewritten output.
#[test]
fn app_export_is_idempotent() -> Result<()> {
    let first = ensure_public_app("fn App() {}\n");
    assert!(first.has_public_app);
    let rewritten = first.rewritten.context("expected rewrite")?;
    let second = ensure_public_app(&rewritten);
    assert!(second.has_public_app);
    assert!(second.parse_error.is_none());
    assert!(second.rewritten.is_none());
    Ok(())
}

/// UT: [ohos] inside comments or strings is not treated as an OHOS project marker.
#[test]
fn is_ohos_project_ignores_comments_and_strings() -> Result<()> {
    let dir = TempDir::new()?;
    for (name, contents) in [
        ("comment", "# [ohos]\ntitle = \"demo\"\n"),
        ("string", "[application]\ntitle = \"[ohos]\"\n"),
    ] {
        let project = dir.path().join(name);
        fs::create_dir_all(&project)?;
        fs::write(project.join("Dioxus.toml"), contents)?;
        assert!(!is_ohos_project(&project), "case {name}");
    }
    Ok(())
}

/// UT: table and inline ohos keys are detected while invalid TOML is rejected.
#[test]
fn is_ohos_project_detects_table_and_inline_and_rejects_invalid_toml() -> Result<()> {
    let dir = TempDir::new()?;
    for (name, contents, expected) in [
        ("table", "[ohos]\n", true),
        ("inline", "ohos = { permissions = [] }\n", true),
        ("flag", "ohos = true\n", true),
        ("invalid", "[ohos\n", false),
    ] {
        let project = dir.path().join(name);
        fs::create_dir_all(&project)?;
        fs::write(project.join("Dioxus.toml"), contents)?;
        assert_eq!(is_ohos_project(&project), expected, "case {name}");
    }
    Ok(())
}

/// UT: existing build.rs keeps user lines and gets setup inside fn main.
#[test]
fn scaffold_preserves_existing_build_rs_and_appends_setup() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    fs::create_dir_all(&app)?;
    let build_path = app.join("build.rs");
    fs::write(
        &build_path,
        "fn main() {\n    println!(\"cargo:rerun-if-changed=foo\");\n}\n",
    )?;

    let outcome = write_ohos_build_rs(&app)?;
    assert_eq!(outcome, BuildWriteOutcome::Appended);
    let build = fs::read_to_string(&build_path)?;
    assert!(build.contains("rerun-if-changed=foo"));
    let main_brace = build.find("fn main").expect("fn main") + "fn main".len();
    let setup = build.find("napi_build_ohos::setup()").expect("setup");
    assert!(setup > main_brace);
    assert!(build[main_brace..setup].contains('{'));

    let bad = dir.path().join("bad");
    fs::create_dir_all(&bad)?;
    let bad_build = bad.join("build.rs");
    fs::write(&bad_build, "pub fn not_main() {}\n")?;
    let error = write_ohos_build_rs(&bad)
        .expect_err("missing fn main must fail")
        .to_string();
    assert!(error.contains("fn main"), "{error}");
    assert_eq!(fs::read_to_string(&bad_build)?, "pub fn not_main() {}\n");
    Ok(())
}

/// UT: repeated adaptation leaves appended blocks byte-identical.
#[test]
fn scaffold_append_blocks_are_idempotent() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    fs::write(app.join("src").join("lib.rs"), "pub fn helper() {}\n")?;
    fs::write(app.join("build.rs"), "fn main() {}\n")?;

    let options = OhosScaffoldOptions {
        explicit_ohos: true,
        ..Default::default()
    };
    adapt_ohos_scaffold_with_options(&app, &options)?;
    let first = snapshot_files(&app)?;
    adapt_ohos_scaffold_with_options(&app, &options)?;
    let second = snapshot_files(&app)?;
    assert_eq!(first, second);
    let lib = fs::read_to_string(app.join("src").join("lib.rs"))?;
    let build = fs::read_to_string(app.join("build.rs"))?;
    assert_eq!(lib.matches(OHOS_LIB_BEGIN).count(), 1);
    assert_eq!(lib.matches(OHOS_LIB_END).count(), 1);
    assert_eq!(build.matches("napi_build_ohos::setup()").count(), 1);
    Ok(())
}

/// UT: legacy generated lib.rs is rewritten without duplicating the entry.
#[test]
fn scaffold_rewrites_legacy_generated_lib_rs_without_duplicate() -> Result<()> {
    let (_dir, app) = scaffold_fixture()?;
    let legacy = r#"#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

#[path = "main.rs"]
mod main_app;

#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(app: OpenHarmonyApp) {
let event_loop = EventLoopBuilder::<UserWindowEvent>::with_user_event()
    .with_openharmony_app(app)
    .build();
}
"#;
    fs::write(app.join("src").join("lib.rs"), legacy)?;
    let outcome = write_ohos_lib_rs(&app, true)?;
    assert_eq!(outcome, LibWriteOutcome::RewroteLegacy);
    let lib = fs::read_to_string(app.join("src").join("lib.rs"))?;
    assert_eq!(lib.matches("#[ability]").count(), 1);
    assert_eq!(lib.matches("mod main_app").count(), 1);
    let again = write_ohos_lib_rs(&app, true)?;
    assert_eq!(again, LibWriteOutcome::Unchanged);
    assert_eq!(fs::read_to_string(app.join("src").join("lib.rs"))?, lib);
    Ok(())
}

/// UT: non-table Cargo.toml entries are replaced with tables without panicking.
#[test]
fn ensure_child_table_replaces_non_table_without_panic() -> Result<()> {
    let mut doc: toml_edit::DocumentMut =
        "[target]\n'cfg(target_env = \"ohos\")' = \"x\"\n".parse()?;
    let target = doc["target"].as_table_mut().context("target table")?;
    let ohos = ensure_child_table(target, r#"cfg(target_env = "ohos")"#)?;
    assert!(ohos.is_empty());

    let mut doc: toml_edit::DocumentMut = "dependencies = \"bad\"\n".parse()?;
    let table = ensure_table(&mut doc["dependencies"])?;
    assert!(table.is_empty());
    doc.to_string().parse::<toml_edit::DocumentMut>()?;
    Ok(())
}

/// UT: git dependencies pin the ability rev and exact napi version.
#[test]
fn scaffold_pins_ability_rev_and_exact_napi_version() -> Result<()> {
    let (_dir, app) = scaffold_fixture()?;
    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["openharmony-ability", "openharmony-ability-derive"] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert_eq!(
            dep.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO)
        );
        assert_eq!(
            dep.get("rev").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REV)
        );
    }
    for name in ["napi-ohos", "napi-derive-ohos"] {
        assert_eq!(
            deps.get(name)
                .and_then(|item| item.as_value())
                .and_then(|value| value.as_str()),
            Some(OHOS_NAPI_VERSION)
        );
    }
    assert_eq!(OHOS_NAPI_VERSION, "=1.2.0");
    let build_deps = doc["build-dependencies"].as_table().context("build deps")?;
    assert_eq!(
        build_deps
            .get("napi-build-ohos")
            .and_then(|item| item.as_value())
            .and_then(|value| value.as_str()),
        Some(OHOS_NAPI_VERSION)
    );
    Ok(())
}

/// UT: path-mode ability dependencies do not carry a rev key.
#[test]
fn scaffold_path_dependency_omits_ability_rev() -> Result<()> {    let dir = TempDir::new()?;
    let root = dir.path();
    let dioxus_dir = root.join("dioxus").join("packages").join("dioxus");
    fs::create_dir_all(&dioxus_dir)?;
    fs::write(
        dioxus_dir.join("Cargo.toml"),
        "[package]\nname = \"dioxus\"\nversion = \"0.7.0\"\n",
    )?;
    let ability = root
        .join("deps-tauri3")
        .join("openharmony-ability")
        .join("crates")
        .join("ability");
    let derive = root
        .join("deps-tauri3")
        .join("openharmony-ability")
        .join("crates")
        .join("derive");
    for crate_dir in [&ability, &derive] {
        fs::create_dir_all(crate_dir)?;
        fs::write(crate_dir.join("Cargo.toml"), "[package]\nname = \"stub\"\n")?;
    }
    let app = root.join("app");
    write_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
    let options = OhosScaffoldOptions {
        dioxus_path: Some(dunce::canonicalize(&dioxus_dir)?),
        explicit_ohos: true,
    };
    adapt_ohos_scaffold_with_options(&app, &options)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["openharmony-ability", "openharmony-ability-derive"] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert!(dep.get("path").is_some(), "{name}");
        assert!(dep.get("rev").is_none(), "{name}");
    }
    Ok(())
}

fn cargo_toml_with_ohos_deps(ohos_deps: &str, build_deps: &str) -> String {
    format!(
        r#"[package]
name = "hello-ohos"
version = "0.1.0"
edition = "2021"

[dependencies]
dioxus = {{ version = "0.7.0", features = [] }}

[build-dependencies]
{build_deps}

[features]
default = ["web"]
web = ["dioxus/web"]
desktop = ["dioxus/desktop"]

[target.'cfg(target_env = "ohos")'.dependencies]
{ohos_deps}
"#
    )
}

fn write_sibling_ability_layout(root: &Path) -> Result<PathBuf> {
    let dioxus_dir = root.join("dioxus").join("packages").join("dioxus");
    fs::create_dir_all(&dioxus_dir)?;
    fs::write(
        dioxus_dir.join("Cargo.toml"),
        "[package]\nname = \"dioxus\"\nversion = \"0.7.0\"\n",
    )?;
    for name in ["ability", "derive"] {
        let crate_dir = root
            .join("deps-tauri3")
            .join("openharmony-ability")
            .join("crates")
            .join(name);
        fs::create_dir_all(&crate_dir)?;
        fs::write(crate_dir.join("Cargo.toml"), "[package]\nname = \"stub\"\n")?;
    }
    Ok(dunce::canonicalize(&dioxus_dir)?)
}

/// UT: stale napi pins (string and inline) are overwritten with the exact version.
#[test]
fn scaffold_updates_stale_napi_pins() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    let toml = cargo_toml_with_ohos_deps(
        "napi-ohos = \"1.1\"\nnapi-derive-ohos = { version = \"1.1\", default-features = false }\n",
        "napi-build-ohos = \"1.1\"\n",
    );
    write_fixture(&app, &toml, SCAFFOLD_MAIN_RS)?;
    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["napi-ohos", "napi-derive-ohos"] {
        assert_eq!(
            deps.get(name)
                .and_then(|item| item.as_value())
                .and_then(|value| value.as_str()),
            Some(OHOS_NAPI_VERSION),
            "{name}"
        );
    }
    let build_deps = doc["build-dependencies"].as_table().context("build deps")?;
    assert_eq!(
        build_deps
            .get("napi-build-ohos")
            .and_then(|item| item.as_value())
            .and_then(|value| value.as_str()),
        Some(OHOS_NAPI_VERSION)
    );
    Ok(())
}

/// UT: stale ability revs are updated and conflicting branch/tag keys removed.
#[test]
fn scaffold_updates_stale_ability_rev() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    let toml = cargo_toml_with_ohos_deps(
        r#"openharmony-ability = { git = "https://example.com/old.git", rev = "deadbeef", branch = "main", tag = "v0.1" }
openharmony-ability-derive = { git = "https://example.com/old.git", rev = "deadbeef", branch = "main", tag = "v0.1" }
"#,
        "",
    );
    write_fixture(&app, &toml, SCAFFOLD_MAIN_RS)?;
    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["openharmony-ability", "openharmony-ability-derive"] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert_eq!(
            dep.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO),
            "{name}"
        );
        assert_eq!(
            dep.get("rev").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REV),
            "{name}"
        );
        for removed in ["branch", "tag", "path", "version", "registry"] {
            assert!(dep.get(removed).is_none(), "{name} must not keep {removed}");
        }
    }
    Ok(())
}

/// UT: switching between git and path ability dependencies removes the old source keys.
#[test]
fn scaffold_switches_ability_git_to_path_and_back() -> Result<()> {
    let dir = TempDir::new()?;
    let root = dir.path();
    let dioxus_dir = write_sibling_ability_layout(root)?;
    let app = root.join("app");
    let toml = cargo_toml_with_ohos_deps(
        r#"openharmony-ability = { git = "https://example.com/old.git", rev = "deadbeef" }
openharmony-ability-derive = { git = "https://example.com/old.git", rev = "deadbeef" }
"#,
        "",
    );
    write_fixture(&app, &toml, SCAFFOLD_MAIN_RS)?;
    let options = OhosScaffoldOptions {
        dioxus_path: Some(dioxus_dir),
        explicit_ohos: true,
    };
    adapt_ohos_scaffold_with_options_and_env(&app, &options, None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["openharmony-ability", "openharmony-ability-derive"] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert!(dep.get("path").is_some(), "{name}");
        assert!(dep.get("git").is_none(), "{name}");
        assert!(dep.get("rev").is_none(), "{name}");
    }

    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["openharmony-ability", "openharmony-ability-derive"] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert_eq!(
            dep.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO),
            "{name}"
        );
        assert_eq!(
            dep.get("rev").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REV),
            "{name}"
        );
        assert!(dep.get("path").is_none(), "{name}");
    }
    Ok(())
}

/// UT: extra dependency keys survive source updates.
#[test]
fn scaffold_preserves_extra_dep_keys() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    let toml = cargo_toml_with_ohos_deps(
        r#"openharmony-ability = { git = "https://example.com/old.git", rev = "deadbeef", features = ["foo"], default-features = false, package = "ability-real", optional = true }
openharmony-ability-derive = { git = "https://example.com/old.git", rev = "deadbeef", features = ["bar"], default-features = false, package = "derive-real", optional = true }
"#,
        "",
    );
    write_fixture(&app, &toml, SCAFFOLD_MAIN_RS)?;
    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for (name, feature, package) in [
        ("openharmony-ability", "foo", "ability-real"),
        ("openharmony-ability-derive", "bar", "derive-real"),
    ] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert_eq!(
            dep.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO),
            "{name}"
        );
        assert_eq!(
            dep.get("rev").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REV),
            "{name}"
        );
        let features = dep
            .get("features")
            .and_then(|value| value.as_array())
            .context("features array")?;
        assert!(
            features.iter().any(|value| value.as_str() == Some(feature)),
            "{name}: {features:?}"
        );
        assert_eq!(
            dep.get("default-features").and_then(|v| v.as_bool()),
            Some(false),
            "{name}"
        );
        assert_eq!(
            dep.get("package").and_then(|v| v.as_str()),
            Some(package),
            "{name}"
        );
        assert_eq!(
            dep.get("optional").and_then(|v| v.as_bool()),
            Some(true),
            "{name}"
        );
    }
    Ok(())
}

/// UT: the scaffold keeps a user-pinned log version.
#[test]
fn scaffold_preserves_user_log_version() -> Result<()> {
    let dir = TempDir::new()?;
    let app = dir.path().join("app");
    let toml = cargo_toml_with_ohos_deps("log = \"0.4.99\"\n", "");
    write_fixture(&app, &toml, SCAFFOLD_MAIN_RS)?;
    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    assert_eq!(
        deps.get("log")
            .and_then(|item| item.as_value())
            .and_then(|value| value.as_str()),
        Some("0.4.99")
    );
    Ok(())
}

/// UT: the pinned napi version matches the workspace Cargo.lock.
#[test]
fn scaffold_napi_pin_matches_cargo_lock() -> Result<()> {
    let lock_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("Cargo.lock");
    let lock_source = fs::read_to_string(&lock_path)
        .with_context(|| format!("read {}", lock_path.display()))?;
    let lock: toml::Value = toml::from_str(&lock_source)?;
    let packages = lock
        .get("package")
        .and_then(|packages| packages.as_array())
        .context("package array")?;
    let expected = OHOS_NAPI_VERSION.trim_start_matches('=');
    for name in ["napi-ohos", "napi-derive-ohos", "napi-build-ohos"] {
        let version = packages
            .iter()
            .find(|package| package.get("name").and_then(|name| name.as_str()) == Some(name))
            .and_then(|package| package.get("version").and_then(|version| version.as_str()));
        assert_eq!(version, Some(expected), "{name} version in Cargo.lock");
    }
    Ok(())
}

/// UT: OHOS_ABILITY_REV is an 8-character lowercase hexadecimal git rev.
#[test]
fn ohos_ability_rev_is_short_git_rev() {
    assert_eq!(OHOS_ABILITY_REV.len(), 8, "{OHOS_ABILITY_REV}");
    assert!(
        OHOS_ABILITY_REV
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "{OHOS_ABILITY_REV}"
    );
}

/// UT: scaffold uses the synced ability rev and env/ancestor layout candidates.
#[test]
fn scaffold_uses_synced_ability_rev_and_layout_candidates() -> Result<()> {
    assert_eq!(OHOS_ABILITY_REV, "2a74f81d");

    // No sibling layout: generated Cargo.toml pins the synced git rev.
    let (_dir, app) = scaffold_fixture()?;
    adapt_ohos_scaffold_with_options_and_env(&app, &OhosScaffoldOptions::default(), None)?;
    let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
    let deps = ohos_dependencies(&doc).context("ohos dependencies")?;
    for name in ["openharmony-ability", "openharmony-ability-derive"] {
        let dep = inline_dep(deps, name).context("inline dep")?;
        assert_eq!(
            dep.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO)
        );
        assert_eq!(dep.get("rev").and_then(|v| v.as_str()), Some("2a74f81d"));
    }

    let dir = TempDir::new()?;
    let root = dir.path();
    let dioxus_dir = root.join("dioxus").join("packages").join("dioxus");
    fs::create_dir_all(&dioxus_dir)?;

    let make_crates = |crates_dir: &Path| -> Result<()> {
        for name in ["ability", "derive"] {
            let crate_dir = crates_dir.join(name);
            fs::create_dir_all(&crate_dir)?;
            fs::write(crate_dir.join("Cargo.toml"), "[package]\nname = \"stub\"\n")?;
        }
        Ok(())
    };

    // Env override points at an openharmony-ability repo root.
    let env_root = root.join("env-ability");
    make_crates(&env_root.join("crates"))?;
    let from_env =
        find_sibling_ability_crates_with(&dioxus_dir, Some(&env_root)).context("env layout")?;
    assert_eq!(from_env.ability, env_root.join("crates").join("ability"));
    assert_eq!(from_env.derive, env_root.join("crates").join("derive"));

    // Ancestor deps-tauri3 layout still hits.
    let deps_crates = root
        .join("deps-tauri3")
        .join("openharmony-ability")
        .join("crates");
    make_crates(&deps_crates)?;
    let from_deps =
        find_sibling_ability_crates_with(&dioxus_dir, None).context("deps-tauri3 layout")?;
    assert_eq!(from_deps.ability, deps_crates.join("ability"));

    // Candidate order: env -> deps-tauri3 -> sibling.
    let sibling_crates = root.join("openharmony-ability").join("crates");
    let candidates = ability_crates_candidates(&dioxus_dir, Some(&env_root));
    assert_eq!(candidates.first(), Some(&env_root.join("crates")));
    let deps_pos = candidates
        .iter()
        .position(|path| path == &deps_crates)
        .context("deps-tauri3 candidate")?;
    let sibling_pos = candidates
        .iter()
        .position(|path| path == &sibling_crates)
        .context("sibling candidate")?;
    assert!(deps_pos < sibling_pos, "{candidates:?}");
    assert!(candidates.len() > 2);

    // Env override wins over ancestor layouts when both exist.
    let preferred =
        find_sibling_ability_crates_with(&dioxus_dir, Some(&env_root)).context("preferred")?;
    assert_eq!(preferred.ability, env_root.join("crates").join("ability"));

    // Env override pointing at an invalid directory falls back to ancestor deps-tauri3.
    let invalid_env = root.join("missing-ability");
    let from_invalid_env = find_sibling_ability_crates_with(&dioxus_dir, Some(&invalid_env))
        .context("invalid env fallback")?;
    assert_eq!(from_invalid_env.ability, deps_crates.join("ability"));

    // Sibling layout hits when no env or deps-tauri3 candidate exists.
    let dir = TempDir::new()?;
    let root = dir.path();
    let dioxus_dir = root.join("dioxus").join("packages").join("dioxus");
    fs::create_dir_all(&dioxus_dir)?;
    let sibling_crates = root.join("openharmony-ability").join("crates");
    make_crates(&sibling_crates)?;
    let from_sibling =
        find_sibling_ability_crates_with(&dioxus_dir, None).context("sibling layout")?;
    assert_eq!(from_sibling.ability, sibling_crates.join("ability"));
    Ok(())
}

/// UT: scaffold README documents device ABI lldb-server and icon semantics.
#[test]
fn scaffold_readme_documents_device_abi_lldb_server_and_icon_semantics() -> Result<()> {
    for needle in [
        "native/llvm/lib/clang/",
        "hms/native/lldb/",
        "/data/local/tmp/dx",
        "fport",
        "10086",
        "placeholder",
        "custom",
    ] {
        assert!(
            OHOS_README_SECTION.contains(needle),
            "OHOS_README_SECTION missing {needle}: {OHOS_README_SECTION}"
        );
    }
    for forbidden in ["llvm/bin/lldb-server", "only written when absent"] {
        assert!(
            !OHOS_README_SECTION.contains(forbidden),
            "OHOS_README_SECTION must not contain {forbidden}: {OHOS_README_SECTION}"
        );
    }

    let (_dir, app) = scaffold_fixture()?;
    adapt_ohos_scaffold_with_options(&app, &OhosScaffoldOptions::default())?;
    let readme = fs::read_to_string(app.join("README.md"))?;
    assert!(readme.contains(OHOS_README_SECTION.trim()), "{readme}");
    for needle in [
        "native/llvm/lib/clang/",
        "hms/native/lldb/",
        "/data/local/tmp/dx",
        "fport",
        "10086",
        "placeholder",
        "custom",
    ] {
        assert!(readme.contains(needle), "generated README missing {needle}");
    }
    for forbidden in ["llvm/bin/lldb-server", "only written when absent"] {
        assert!(
            !readme.contains(forbidden),
            "generated README must not contain {forbidden}"
        );
    }
    Ok(())
}

/// UT (source): the ability source env var has a single constant definition
/// and no production file repeats the literal.
#[test]
fn ability_src_env_constant_is_used() {
    let scaffold = include_str!("../ohos_scaffold.rs").replace("\r\n", "\n");
    let scaffold_production = scaffold.split("#[cfg(test)]").next().unwrap_or(&scaffold);
    assert!(
        !scaffold_production.contains("\"DIOXUS_OHOS_ABILITY_SRC\""),
        "ohos_scaffold.rs must not repeat the ability src env literal"
    );
    assert!(
        scaffold_production.contains("OHOS_ABILITY_SRC_ENV"),
        "ohos_scaffold.rs must reference OHOS_ABILITY_SRC_ENV"
    );

    let request = include_str!("../../build/request.rs").replace("\r\n", "\n");
    let request_production = request.split("#[cfg(test)]").next().unwrap_or(&request);
    assert!(
        !request_production.contains("\"DIOXUS_OHOS_ABILITY_SRC\""),
        "request.rs must not repeat the ability src env literal"
    );
    assert!(
        request_production.contains("OHOS_ABILITY_SRC_ENV"),
        "request.rs must reference OHOS_ABILITY_SRC_ENV"
    );

    let manifest = include_str!("../../build/ohos_manifest.rs").replace("\r\n", "\n");
    let manifest_production = manifest.split("#[cfg(test)]").next().unwrap_or(&manifest);
    assert!(
        !manifest_production.contains("\"DIOXUS_OHOS_ABILITY_SRC\""),
        "ohos_manifest.rs must not repeat the ability src env literal"
    );

    let ohos = include_str!("../../build/ohos.rs").replace("\r\n", "\n");
    let ohos_production = ohos.split("#[cfg(test)]").next().unwrap_or(&ohos);
    assert!(
        ohos_production.contains("const OHOS_ABILITY_SRC_ENV: &str = \"DIOXUS_OHOS_ABILITY_SRC\";"),
        "ohos.rs must define OHOS_ABILITY_SRC_ENV with the env name"
    );

    let build_mod = include_str!("../../build/mod.rs").replace("\r\n", "\n");
    let build_production = build_mod.split("#[cfg(test)]").next().unwrap_or(&build_mod);
    assert!(
        build_production.contains("OHOS_ABILITY_SRC_ENV"),
        "build/mod.rs must re-export OHOS_ABILITY_SRC_ENV"
    );
}
