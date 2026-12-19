//! OpenHarmony scaffolding for `dx new --ohos` / `dx init --ohos`.
//!
//! Adapts a freshly generated Dioxus project with the OHOS entrypoint, build
//! script setup and dependencies while preserving existing user files.

use crate::Result;
use anyhow::{bail, Context};
use regex::Regex;
use std::path::{Path, PathBuf};

pub(crate) const OHOS_ABILITY_REPO: &str =
    "https://github.com/harmony-contrib/openharmony-ability.git";
/// Pinned revision of `openharmony-ability` used by generated projects.
pub(crate) const OHOS_ABILITY_REV: &str = "d723ff89";
/// Exact napi version matching `Cargo.lock: napi-ohos 1.2.0`.
///
/// This must match the napi version used by openharmony-ability itself, or the
/// scaffolded cdylib links a second, incompatible napi runtime.
pub(crate) const OHOS_NAPI_VERSION: &str = "=1.2.0";
pub(crate) const OHOS_README_SECTION: &str = r#"
## OpenHarmony

This project includes the OpenHarmony entrypoint required by Dioxus.

```bash
dx serve --ohos
```

Build a HAP package with:

```bash
dx bundle --platform ohos
```

Pass `--ohos` to `dx new` / `dx init` to opt into the OpenHarmony scaffold.
Placeholder icons live under `AppScope/resources/base/media/` and
`entry/src/main/resources/base/media/` and are only written when absent, so
custom `background.png` / `foreground.png` (and `startIcon.png`) files are
preserved.

Debugger attachment depends on `lldb-server` shipped with the OpenHarmony SDK
native toolchain (`llvm/bin/lldb-server`). On a device, the CLI forwards port
10086 with `hdc fport` and opens a CodeLLDB attach URL; device side execution
from `/data/local/tmp/dx` must be verified manually.
"#;
pub(crate) const OHOS_LIB_BEGIN: &str = "// >>> dioxus ohos scaffold (managed block) >>>";
pub(crate) const OHOS_LIB_END: &str = "// <<< dioxus ohos scaffold <<<";

const OHOS_LIB_APP_TEMPLATE: &str = r#"#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

#[path = "main.rs"]
mod main_app;

#[cfg(target_env = "ohos")]
use dioxus::{
    mobile::{
        tao::event_loop::EventLoopBuilder,
        tao::platform::ohos::EventLoopBuilderExtOpenHarmony,
        Config,
        UserWindowEvent,
    },
    LaunchBuilder,
};
#[cfg(target_env = "ohos")]
use openharmony_ability::OpenHarmonyApp;
#[cfg(target_env = "ohos")]
use openharmony_ability_derive::ability;

#[cfg(target_env = "ohos")]
#[ability]
fn openharmony(app: OpenHarmonyApp) {
    let event_loop = EventLoopBuilder::<UserWindowEvent>::with_user_event()
        .with_openharmony_app(app)
        .build();

    let config = Config::new().with_event_loop(event_loop);

    LaunchBuilder::new().with_cfg(config).launch(main_app::App);
}
"#;

const OHOS_LIB_COMPILE_ERROR_TEMPLATE: &str = r#"#[cfg(target_env = "ohos")]
compile_error!(
    "OpenHarmony scaffolding requires a public `App` component in `src/main.rs`. \
Add `pub fn App() -> Element` or replace `src/lib.rs` with your own OpenHarmony entrypoint."
);
"#;

const OHOS_BUILD_RS_TEMPLATE: &str = r#"fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ENV");

    if std::env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() == Some("ohos") {
        napi_build_ohos::setup();
    }
}
"#;

/// Options that customize the OHOS scaffold applied after generation.
#[derive(Default, Clone, Debug)]
pub(crate) struct OhosScaffoldOptions {
    pub dioxus_path: Option<PathBuf>,
    pub explicit_ohos: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct AbilityCrates {
    pub(crate) ability: PathBuf,
    pub(crate) derive: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LibWriteOutcome {
    Created,
    UpdatedManaged,
    RewroteLegacy,
    Appended,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuildWriteOutcome {
    Created,
    Unchanged,
    Appended,
}

/// Decide whether the OHOS scaffold should run for a generated project.
pub(crate) fn should_adapt_ohos(path: &Path, explicit: bool) -> bool {
    explicit || is_ohos_project(path)
}

/// Detect an OHOS project from Cargo.toml, Dioxus.toml, lib.rs or build.rs markers.
pub(crate) fn is_ohos_project(path: &Path) -> bool {
    let cargo_has_marker = std::fs::read_to_string(path.join("Cargo.toml"))
        .map(|contents| {
            contents.contains("target_env = \"ohos\"") || contents.contains("openharmony-ability")
        })
        .unwrap_or(false);
    if cargo_has_marker {
        return true;
    }

    let dioxus_toml = path.join("Dioxus.toml");
    if dioxus_toml.is_file()
        && std::fs::read_to_string(&dioxus_toml)
            .map(|contents| contents.contains("[ohos]"))
            .unwrap_or(false)
    {
        return true;
    }

    let lib_marker = std::fs::read_to_string(path.join("src").join("lib.rs"))
        .map(|contents| contents.contains("with_openharmony_app"))
        .unwrap_or(false);
    if lib_marker {
        return true;
    }

    std::fs::read_to_string(path.join("build.rs"))
        .map(|contents| contents.contains("napi_build_ohos"))
        .unwrap_or(false)
}

/// Apply the OHOS scaffold only when explicitly requested or already detected.
pub(crate) fn adapt_ohos_scaffold_if_enabled(
    path: &Path,
    options: &OhosScaffoldOptions,
) -> Result<bool> {
    if !should_adapt_ohos(path, options.explicit_ohos) {
        tracing::info!(
            dx_src = ?crate::TraceSrc::Dev,
            "Skipping OpenHarmony scaffold (pass `--ohos` to opt in)."
        );
        return Ok(false);
    }
    adapt_ohos_scaffold_with_options(path, options)?;
    Ok(true)
}

pub(crate) fn adapt_ohos_scaffold_with_options(
    path: &Path,
    options: &OhosScaffoldOptions,
) -> Result<()> {
    update_ohos_cargo_toml(path, options)?;
    let has_public_app = update_ohos_main_rs(path)?;
    let lib_outcome = write_ohos_lib_rs(path, has_public_app)?;
    match lib_outcome {
        LibWriteOutcome::RewroteLegacy => {
            tracing::info!("Updated legacy OpenHarmony scaffold src/lib.rs");
        }
        LibWriteOutcome::Appended => {
            tracing::info!("Appended OpenHarmony entrypoint to existing src/lib.rs");
        }
        _ => {}
    }
    let build_outcome = write_ohos_build_rs(path)?;
    if build_outcome == BuildWriteOutcome::Appended {
        tracing::info!("Appended OpenHarmony setup to existing build.rs");
    }
    append_ohos_readme(path)?;
    Ok(())
}

pub(crate) fn update_ohos_cargo_toml(path: &Path, options: &OhosScaffoldOptions) -> Result<()> {
    let cargo_toml_path = path.join("Cargo.toml");
    let cargo_toml = std::fs::read_to_string(&cargo_toml_path)
        .with_context(|| format!("failed to read {}", cargo_toml_path.display()))?;
    let mut doc = cargo_toml
        .parse::<toml_edit::DocumentMut>()
        .with_context(|| format!("failed to parse {}", cargo_toml_path.display()))?;

    if let Some(dioxus_path) = options.dioxus_path.as_deref() {
        rewrite_dioxus_dependency(&mut doc, dioxus_path)?;
    }

    let lib = ensure_table(&mut doc["lib"])?;
    let merged = crate_type_merged_value(lib.get("crate-type"))?;
    lib["crate-type"] = toml_edit::Item::Value(merged);

    let features = ensure_table(&mut doc["features"])?;
    if !features.contains_key("mobile") {
        features["mobile"] = array_item(["dioxus/mobile"]);
    }

    let sibling_crates = options
        .dioxus_path
        .as_deref()
        .and_then(find_sibling_ability_crates);
    let target = ensure_table(&mut doc["target"])?;
    let ohos_target = ensure_child_table(target, r#"cfg(target_env = "ohos")"#)?;
    let ohos_dependencies = ensure_child_table(ohos_target, "dependencies")?;
    let ability_entries = match &sibling_crates {
        Some(crates) => vec![(
            "path",
            toml_edit::Value::from(toml_path_string(&crates.ability)),
        )],
        None => vec![
            ("git", toml_edit::Value::from(OHOS_ABILITY_REPO)),
            ("rev", toml_edit::Value::from(OHOS_ABILITY_REV)),
        ],
    };
    upsert_inline_dep(ohos_dependencies, "openharmony-ability", &ability_entries);
    let derive_entries = match &sibling_crates {
        Some(crates) => vec![(
            "path",
            toml_edit::Value::from(toml_path_string(&crates.derive)),
        )],
        None => vec![
            ("git", toml_edit::Value::from(OHOS_ABILITY_REPO)),
            ("rev", toml_edit::Value::from(OHOS_ABILITY_REV)),
        ],
    };
    upsert_inline_dep(
        ohos_dependencies,
        "openharmony-ability-derive",
        &derive_entries,
    );
    upsert_string_dep(ohos_dependencies, "napi-ohos", OHOS_NAPI_VERSION);
    upsert_string_dep(ohos_dependencies, "napi-derive-ohos", OHOS_NAPI_VERSION);
    // `#[ability]` expands to code that calls `log::info!`/`log::error!`
    upsert_string_dep(ohos_dependencies, "log", "0.4");

    let build_dependencies = ensure_table(&mut doc["build-dependencies"])?;
    upsert_string_dep(build_dependencies, "napi-build-ohos", OHOS_NAPI_VERSION);

    std::fs::write(&cargo_toml_path, doc.to_string())
        .with_context(|| format!("failed to write {}", cargo_toml_path.display()))?;
    Ok(())
}

/// Merge `cdylib` into `[lib].crate-type`, preserving existing entries and order.
pub(crate) fn crate_type_merged_value(
    existing: Option<&toml_edit::Item>,
) -> Result<toml_edit::Value> {
    match existing {
        None => Ok(array_value(["cdylib"])),
        Some(toml_edit::Item::Value(toml_edit::Value::Array(values))) => {
            let mut merged = toml_edit::Array::default();
            let mut has_cdylib = false;
            for value in values.iter() {
                if value.as_str() == Some("cdylib") {
                    has_cdylib = true;
                }
                merged.push(value.clone());
            }
            if !has_cdylib {
                merged.push("cdylib");
            }
            Ok(toml_edit::Value::from(merged))
        }
        Some(_) => bail!("[lib].crate-type must be an array of strings"),
    }
}

pub(crate) fn update_ohos_main_rs(path: &Path) -> Result<bool> {
    let main_rs_path = path.join("src").join("main.rs");
    let main_rs = std::fs::read_to_string(&main_rs_path)
        .with_context(|| format!("failed to read {}", main_rs_path.display()))?;

    if main_rs.contains("pub fn App(")
        || main_rs.contains("pub(crate) fn App(")
        || main_rs.contains("pub(super) fn App(")
    {
        return Ok(true);
    }

    let app_fn_regex =
        Regex::new(r"(?m)^fn\s+App\s*\(").context("App component regex should compile")?;
    if !app_fn_regex.is_match(&main_rs) {
        tracing::warn!(
            dx_src = ?crate::TraceSrc::Dev,
            "Skipping automatic OpenHarmony App export because `src/main.rs` does not define `fn App(...)`."
        );
        return Ok(false);
    }

    let rewritten = app_fn_regex.replace(&main_rs, "pub fn App(").to_string();
    std::fs::write(&main_rs_path, rewritten)
        .with_context(|| format!("failed to write {}", main_rs_path.display()))?;
    Ok(true)
}

fn managed_lib_template(has_public_app: bool) -> String {
    let body = if has_public_app {
        OHOS_LIB_APP_TEMPLATE
    } else {
        OHOS_LIB_COMPILE_ERROR_TEMPLATE
    };
    format!("{OHOS_LIB_BEGIN}\n{body}{OHOS_LIB_END}\n")
}

/// Write or update `src/lib.rs`, preserving existing user code.
pub(crate) fn write_ohos_lib_rs(path: &Path, has_public_app: bool) -> Result<LibWriteOutcome> {
    let lib_rs_path = path.join("src").join("lib.rs");
    let template = managed_lib_template(has_public_app);
    let existing = std::fs::read_to_string(&lib_rs_path).ok();

    let Some(content) = existing.filter(|content| !content.trim().is_empty()) else {
        std::fs::write(&lib_rs_path, &template)
            .with_context(|| format!("failed to write {}", lib_rs_path.display()))?;
        return Ok(LibWriteOutcome::Created);
    };

    if content.contains(OHOS_LIB_BEGIN) {
        let begin = content
            .find(OHOS_LIB_BEGIN)
            .context("missing OpenHarmony managed block begin marker")?;
        let body_start = begin + OHOS_LIB_BEGIN.len();
        let upper = &content[body_start..];
        let end_offset = upper
            .find(OHOS_LIB_END)
            .context("src/lib.rs has an unterminated OpenHarmony managed block")?;
        let end_start = body_start + end_offset;
        let mut updated = String::new();
        updated.push_str(&content[..body_start]);
        updated.push('\n');
        updated.push_str(if has_public_app {
            OHOS_LIB_APP_TEMPLATE
        } else {
            OHOS_LIB_COMPILE_ERROR_TEMPLATE
        });
        updated.push_str(&content[end_start..]);
        if updated == content {
            return Ok(LibWriteOutcome::Unchanged);
        }
        std::fs::write(&lib_rs_path, updated)
            .with_context(|| format!("failed to write {}", lib_rs_path.display()))?;
        return Ok(LibWriteOutcome::UpdatedManaged);
    }

    let looks_legacy =
        content.contains("with_openharmony_app") && content.contains(r#"#[path = "main.rs"]"#);
    if looks_legacy {
        std::fs::write(&lib_rs_path, &template)
            .with_context(|| format!("failed to write {}", lib_rs_path.display()))?;
        return Ok(LibWriteOutcome::RewroteLegacy);
    }

    let mut appended = content;
    if !appended.ends_with('\n') {
        appended.push('\n');
    }
    appended.push_str(&template);
    std::fs::write(&lib_rs_path, appended)
        .with_context(|| format!("failed to write {}", lib_rs_path.display()))?;
    Ok(LibWriteOutcome::Appended)
}

/// Write or update `build.rs`, preserving existing user code.
pub(crate) fn write_ohos_build_rs(path: &Path) -> Result<BuildWriteOutcome> {
    let build_rs_path = path.join("build.rs");
    let existing = std::fs::read_to_string(&build_rs_path).ok();
    let Some(content) = existing else {
        std::fs::write(&build_rs_path, OHOS_BUILD_RS_TEMPLATE)
            .with_context(|| format!("failed to write {}", build_rs_path.display()))?;
        return Ok(BuildWriteOutcome::Created);
    };
    if content.contains("napi_build_ohos::setup()") {
        return Ok(BuildWriteOutcome::Unchanged);
    }
    let main_index = content.find("fn main").ok_or_else(|| {
        anyhow::anyhow!(
            "existing build.rs has no fn main; add napi_build_ohos::setup() under cfg ohos manually"
        )
    })?;
    let brace_offset = content[main_index..]
        .find('{')
        .ok_or_else(|| {
            anyhow::anyhow!(
                "existing build.rs has no fn main; add napi_build_ohos::setup() under cfg ohos manually"
            )
        })?;
    let insert_at = main_index + brace_offset + 1;
    let insertion = "\n    if std::env::var(\"CARGO_CFG_TARGET_ENV\").ok().as_deref() == Some(\"ohos\") {\n        napi_build_ohos::setup();\n    }\n";
    let mut updated = String::with_capacity(content.len() + insertion.len());
    updated.push_str(&content[..insert_at]);
    updated.push_str(insertion);
    updated.push_str(&content[insert_at..]);
    std::fs::write(&build_rs_path, updated)
        .with_context(|| format!("failed to write {}", build_rs_path.display()))?;
    Ok(BuildWriteOutcome::Appended)
}

fn append_ohos_readme(path: &Path) -> Result<()> {
    let readme_path = path.join("README.md");
    let Ok(readme) = std::fs::read_to_string(&readme_path) else {
        return Ok(());
    };

    if readme.contains("dx serve --ohos") {
        return Ok(());
    }

    let mut updated = readme;
    if !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(OHOS_README_SECTION);

    std::fs::write(&readme_path, updated)
        .with_context(|| format!("failed to write {}", readme_path.display()))?;
    Ok(())
}

/// Ensure a TOML item is a table, replacing non-table values with a warning.
pub(crate) fn ensure_table(item: &mut toml_edit::Item) -> Result<&mut toml_edit::Table> {
    if !item.is_table() {
        if item.is_value() || item.is_array_of_tables() {
            tracing::warn!("replacing non-table Cargo.toml entry with an empty table");
        }
        *item = toml_edit::Item::Table(toml_edit::Table::new());
    }
    match item {
        toml_edit::Item::Table(table) => Ok(table),
        _ => bail!("failed to replace Cargo.toml entry with a table"),
    }
}

/// Ensure a child entry is a table, replacing non-table values with a warning.
pub(crate) fn ensure_child_table<'a>(
    parent: &'a mut toml_edit::Table,
    key: &str,
) -> Result<&'a mut toml_edit::Table> {
    if !matches!(parent.get(key), Some(toml_edit::Item::Table(_))) {
        if parent.contains_key(key) {
            tracing::warn!("replacing non-table Cargo.toml entry '{key}' with an empty table");
        }
        parent.insert(key, toml_edit::Item::Table(toml_edit::Table::new()));
    }
    match parent.get_mut(key) {
        Some(toml_edit::Item::Table(table)) => Ok(table),
        _ => bail!("failed to replace Cargo.toml entry '{key}' with a table"),
    }
}

fn array_item<const N: usize>(values: [&str; N]) -> toml_edit::Item {
    toml_edit::Item::Value(array_value(values))
}

fn array_value<const N: usize>(values: [&str; N]) -> toml_edit::Value {
    let mut array = toml_edit::Array::default();
    for value in values {
        array.push(value);
    }
    toml_edit::Value::from(array)
}

fn upsert_string_dep(table: &mut toml_edit::Table, key: &str, version: &str) {
    if !table.contains_key(key) {
        table[key] = toml_edit::value(version);
    }
}

fn upsert_inline_dep(
    table: &mut toml_edit::Table,
    key: &str,
    entries: &[(&str, toml_edit::Value)],
) {
    if table.contains_key(key) {
        return;
    }

    let mut inline = toml_edit::InlineTable::default();
    for (entry_key, value) in entries {
        inline.insert(*entry_key, value.clone());
    }

    table[key] = toml_edit::Item::Value(toml_edit::Value::InlineTable(inline));
}

pub(crate) fn find_sibling_ability_crates(dioxus_path: &Path) -> Option<AbilityCrates> {
    for ancestor in dioxus_path.ancestors() {
        let crates_dir = ancestor
            .join("deps-tauri3")
            .join("openharmony-ability")
            .join("crates");
        let ability = crates_dir.join("ability");
        let derive = crates_dir.join("derive");
        if ability.join("Cargo.toml").is_file() && derive.join("Cargo.toml").is_file() {
            return Some(AbilityCrates { ability, derive });
        }
    }
    None
}

pub(crate) fn toml_path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn rewrite_dioxus_dependency(doc: &mut toml_edit::DocumentMut, dioxus_path: &Path) -> Result<()> {
    let dependencies = ensure_table(&mut doc["dependencies"])?;
    let existing = dependencies.get("dioxus").cloned();
    let mut inline = toml_edit::InlineTable::default();

    if let Some(item) = existing {
        match item {
            toml_edit::Item::Value(toml_edit::Value::InlineTable(table)) => {
                for (key, value) in table.iter() {
                    if key != "version" {
                        inline.insert(key, value.clone());
                    }
                }
            }
            toml_edit::Item::Table(table) => {
                for (key, item) in table.iter() {
                    if key != "version" {
                        if let Some(value) = item.as_value() {
                            inline.insert(key, value.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    inline.insert(
        "path",
        toml_edit::Value::from(toml_path_string(dioxus_path)),
    );
    dependencies["dioxus"] = toml_edit::Item::Value(toml_edit::Value::InlineTable(inline));
    Ok(())
}

#[cfg(test)]
pub(crate) fn adapt_ohos_scaffold(path: &Path) -> Result<()> {
    adapt_ohos_scaffold_with_options(path, &OhosScaffoldOptions::default())
}

#[cfg(test)]
mod tests;
