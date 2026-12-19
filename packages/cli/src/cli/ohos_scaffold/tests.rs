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
    assert!(lib.starts_with("pub fn helper() {}\n"));
    assert!(lib.contains(OHOS_LIB_BEGIN));
    assert!(lib.contains(OHOS_LIB_END));
    assert!(lib.contains("with_openharmony_app"));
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
    adapt_ohos_scaffold(&app)?;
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
fn scaffold_path_dependency_omits_ability_rev() -> Result<()> {
    let dir = TempDir::new()?;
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
