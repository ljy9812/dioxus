//! OpenHarmony scaffolding for `dx new --ohos` / `dx init --ohos`.
//!
//! Adapts a freshly generated Dioxus project with the OHOS entrypoint, build
//! script setup and dependencies while preserving existing user files.

use crate::Result;
use anyhow::{bail, Context};
use proc_macro2::{LineColumn, Span};
use std::ops::Range;
use std::path::{Path, PathBuf};
use syn::spanned::Spanned;

pub(crate) const OHOS_ABILITY_REPO: &str =
    "https://github.com/harmony-contrib/openharmony-ability.git";
/// Pinned short git revision of `openharmony-ability` used by generated
/// projects.
///
/// Source: the `openharmony-ability` pin inside `deps-tauri3` (update this
/// value together with the companion repository sync). Format: 8-character
/// lowercase hexadecimal git rev.
pub(crate) const OHOS_ABILITY_REV: &str = "2a74f81d";
/// Exact napi version matching the workspace `Cargo.lock` entries for
/// `napi-ohos`, `napi-derive-ohos` and `napi-build-ohos`.
///
/// This must match the napi version used by openharmony-ability itself, or the
/// scaffolded cdylib links a second, incompatible napi runtime.
pub(crate) const OHOS_NAPI_VERSION: &str = "=1.2.0";
/// Ancestor directory holding the synced ability source snapshot.
pub(crate) const OHOS_ABILITY_DEPS_TAURI_DIR: &str = "deps-tauri3";
/// Repository directory name of the OpenHarmony ability crates.
pub(crate) const OHOS_ABILITY_CRATES_DIR: &str = "openharmony-ability";
/// Subdirectory inside the ability repository holding the Rust crates.
pub(crate) const OHOS_ABILITY_CRATES_SUBDIR: &str = "crates";
/// Crate member providing the OpenHarmony runtime entrypoint.
pub(crate) const OHOS_ABILITY_MEMBER: &str = "ability";
/// Crate member providing the `#[ability]` attribute macro.
pub(crate) const OHOS_ABILITY_DERIVE_MEMBER: &str = "derive";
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
`entry/src/main/resources/base/media/`. The built-in placeholder PNG is
written when a file is missing or still contains the placeholder bytes, so
custom `background.png` / `foreground.png` (and `startIcon.png`) files are
preserved.

Debugger attachment uses the device `lldb-server` shipped with the OpenHarmony
SDK native toolchain, selected for the build target ABI from
`native/llvm/lib/clang/<version>/bin/<abi>-linux-ohos/lldb-server` (or the
`hms/native/lldb/<abi>-linux-ohos/lldb-server` fallback). On a device, the CLI
pushes it to `/data/local/tmp/dx/lldb-server`, forwards port 10086 with
`hdc fport`, and opens a CodeLLDB attach URL.
"#;
pub(crate) const OHOS_LIB_BEGIN: &str = "// >>> dioxus ohos scaffold (managed block) >>>";
pub(crate) const OHOS_LIB_END: &str = "// <<< dioxus ohos scaffold <<<";
pub(crate) const OHOS_LIB_INNER_ATTR: &str =
    "#![cfg_attr(not(target_env = \"ohos\"), allow(dead_code))]";
const DIOXUS_DEP_SOURCE_KEYS: &[&str] = &[
    "version",
    "workspace",
    "git",
    "branch",
    "tag",
    "rev",
    "registry",
    "registry-index",
    "path",
];

const OHOS_LIB_APP_TEMPLATE: &str = r#"#[path = "main.rs"]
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
    if dioxus_toml.is_file() {
        let has_ohos_table = std::fs::read_to_string(&dioxus_toml)
            .ok()
            .and_then(|contents| contents.parse::<toml_edit::DocumentMut>().ok())
            .map(|doc| doc.as_table().contains_key("ohos"))
            .unwrap_or(false);
        if has_ohos_table {
            return true;
        }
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
    adapt_ohos_scaffold_with_options_and_env(path, options, ability_src_from_env())
}

/// Apply the OHOS scaffold with an explicit ability source override for tests.
pub(crate) fn adapt_ohos_scaffold_with_options_and_env(
    path: &Path,
    options: &OhosScaffoldOptions,
    env_ability_src: Option<PathBuf>,
) -> Result<()> {
    update_ohos_cargo_toml_with_env(path, options, env_ability_src)?;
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

fn ability_src_from_env() -> Option<PathBuf> {
    std::env::var_os(crate::build::OHOS_ABILITY_SRC_ENV).map(PathBuf::from)
}

fn update_ohos_cargo_toml_with_env(
    path: &Path,
    options: &OhosScaffoldOptions,
    env_ability_src: Option<PathBuf>,
) -> Result<()> {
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

    let sibling_crates = match options.dioxus_path.as_deref() {
        Some(path) => find_sibling_ability_crates(path),
        None => {
            env_ability_src.and_then(|src| ability_crates_in(&src.join(OHOS_ABILITY_CRATES_SUBDIR)))
        }
    };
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
    upsert_pinned_string_dep(ohos_dependencies, "napi-ohos", OHOS_NAPI_VERSION);
    upsert_pinned_string_dep(ohos_dependencies, "napi-derive-ohos", OHOS_NAPI_VERSION);
    // `#[ability]` expands to code that calls `log::info!`/`log::error!`
    upsert_string_dep(ohos_dependencies, "log", "0.4");

    let build_dependencies = ensure_table(&mut doc["build-dependencies"])?;
    upsert_pinned_string_dep(build_dependencies, "napi-build-ohos", OHOS_NAPI_VERSION);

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppExportResult {
    pub(crate) has_public_app: bool,
    pub(crate) rewritten: Option<String>,
    pub(crate) parse_error: Option<String>,
}

/// Export a top-level `App` component as `pub` so the OHOS entrypoint can call it.
pub(crate) fn ensure_public_app(source: &str) -> AppExportResult {
    let file = match syn::parse_file(source) {
        Ok(file) => file,
        Err(error) => {
            return AppExportResult {
                has_public_app: false,
                rewritten: None,
                parse_error: Some(error.to_string()),
            };
        }
    };

    let app_fns = file
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Fn(item_fn) if item_fn.sig.ident == "App" => Some(item_fn),
            _ => None,
        })
        .collect::<Vec<_>>();
    if app_fns.is_empty() {
        return AppExportResult {
            has_public_app: false,
            rewritten: None,
            parse_error: None,
        };
    }
    if app_fns
        .iter()
        .all(|item_fn| is_crate_root_visible(&item_fn.vis))
    {
        return AppExportResult {
            has_public_app: true,
            rewritten: None,
            parse_error: None,
        };
    }

    let mut edits = Vec::new();
    for item_fn in &app_fns {
        if is_crate_root_visible(&item_fn.vis) {
            continue;
        }
        let edit = match &item_fn.vis {
            syn::Visibility::Inherited => {
                app_fn_start_byte(&item_fn.sig, source).map(|start| (start..start, "pub "))
            }
            syn::Visibility::Restricted(_) => {
                span_byte_range(item_fn.vis.span(), source).map(|range| (range, "pub"))
            }
            syn::Visibility::Public(_) => None,
        };
        match edit {
            Some(edit) => edits.push(edit),
            None => {
                return AppExportResult {
                    has_public_app: false,
                    rewritten: None,
                    parse_error: Some("failed to locate `App` visibility span".to_string()),
                };
            }
        }
    }

    let rewritten = apply_text_edits(source, edits);
    match rewritten {
        Some(rewritten) => AppExportResult {
            has_public_app: true,
            rewritten: Some(rewritten),
            parse_error: None,
        },
        None => AppExportResult {
            has_public_app: false,
            rewritten: None,
            parse_error: Some("failed to rewrite `App` visibility".to_string()),
        },
    }
}

fn is_crate_root_visible(vis: &syn::Visibility) -> bool {
    match vis {
        syn::Visibility::Public(_) => true,
        syn::Visibility::Restricted(restricted) => {
            let mut segments = restricted.path.segments.iter();
            match (segments.next(), segments.next()) {
                (Some(segment), None) => segment.ident == "crate" || segment.ident == "super",
                _ => false,
            }
        }
        syn::Visibility::Inherited => false,
    }
}

fn app_fn_start_byte(sig: &syn::Signature, source: &str) -> Option<usize> {
    let mut spans = vec![sig.fn_token.span()];
    if let Some(token) = &sig.constness {
        spans.push(token.span());
    }
    if let Some(token) = &sig.asyncness {
        spans.push(token.span());
    }
    if let Some(token) = &sig.unsafety {
        spans.push(token.span());
    }
    if let Some(abi) = &sig.abi {
        spans.push(abi.span());
    }
    spans
        .into_iter()
        .filter_map(|span| span_byte_range(span, source).map(|range| range.start))
        .min()
}

fn span_byte_range(span: Span, source: &str) -> Option<Range<usize>> {
    let range = span.byte_range();
    if range.start < range.end && range.end <= source.len() {
        return Some(range);
    }
    line_column_byte_range(source, span.start(), span.end())
}

fn line_column_byte_range(
    source: &str,
    start: LineColumn,
    end: LineColumn,
) -> Option<Range<usize>> {
    let start_offset = line_column_to_byte(source, start)?;
    let end_offset = line_column_to_byte(source, end)?;
    (start_offset < end_offset).then_some(start_offset..end_offset)
}

fn line_column_to_byte(source: &str, pos: LineColumn) -> Option<usize> {
    let line_start = line_start_offset(source, pos.line)?;
    let line = source.get(line_start..)?.split('\n').next().unwrap_or("");
    let column_byte = line
        .chars()
        .take(pos.column)
        .try_fold(0usize, |acc, ch| acc.checked_add(ch.len_utf8()))?;
    let offset = line_start.checked_add(column_byte)?;
    (offset <= source.len()).then_some(offset)
}

fn line_start_offset(source: &str, line: usize) -> Option<usize> {
    match line {
        0 => None,
        1 => Some(0),
        target => {
            let mut current = 1usize;
            for (index, ch) in source.char_indices() {
                if ch == '\n' {
                    current += 1;
                    if current == target {
                        return Some(index + 1);
                    }
                }
            }
            None
        }
    }
}

fn apply_text_edits(source: &str, mut edits: Vec<(Range<usize>, &'static str)>) -> Option<String> {
    edits.sort_by_key(|(range, _)| range.start);
    for pair in edits.windows(2) {
        if pair[0].0.end > pair[1].0.start {
            return None;
        }
    }
    let mut updated = source.to_string();
    for (range, replacement) in edits.into_iter().rev() {
        if range.start > range.end
            || range.end > updated.len()
            || !updated.is_char_boundary(range.start)
            || !updated.is_char_boundary(range.end)
        {
            return None;
        }
        updated.replace_range(range, replacement);
    }
    Some(updated)
}

pub(crate) fn update_ohos_main_rs(path: &Path) -> Result<bool> {
    let main_rs_path = path.join("src").join("main.rs");
    let main_rs = std::fs::read_to_string(&main_rs_path)
        .with_context(|| format!("failed to read {}", main_rs_path.display()))?;

    let result = ensure_public_app(&main_rs);
    if let Some(error) = result.parse_error {
        tracing::warn!(
            dx_src = ?crate::TraceSrc::Dev,
            "Failed to parse `src/main.rs` for the OpenHarmony App export: {error}"
        );
        return Ok(false);
    }
    if !result.has_public_app {
        tracing::warn!(
            dx_src = ?crate::TraceSrc::Dev,
            "Skipping automatic OpenHarmony App export because `src/main.rs` does not define a top-level `App`."
        );
        return Ok(false);
    }
    if let Some(rewritten) = result.rewritten {
        std::fs::write(&main_rs_path, rewritten)
            .with_context(|| format!("failed to write {}", main_rs_path.display()))?;
    }
    Ok(true)
}

/// Move the scaffold inner attribute to the top of the file and keep it unique.
pub(crate) fn ensure_inner_attr_at_top(content: &str) -> String {
    let (bom, rest) = match content.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", content),
    };
    let mut kept = Vec::new();
    let mut first_was_attr = false;
    for (index, line) in rest.split_inclusive('\n').enumerate() {
        let without_ending = line.trim_end_matches('\n').trim_end_matches('\r');
        if without_ending.trim() == OHOS_LIB_INNER_ATTR {
            if index == 0 {
                first_was_attr = true;
            }
            continue;
        }
        kept.push(line);
    }
    if first_was_attr {
        if let Some(first) = kept.first() {
            if first.trim().is_empty() {
                kept.remove(0);
            }
        }
    }
    let remaining = kept.concat();
    if remaining.trim().is_empty() {
        format!("{bom}{OHOS_LIB_INNER_ATTR}\n")
    } else {
        format!("{bom}{OHOS_LIB_INNER_ATTR}\n\n{remaining}")
    }
}

fn finalize_lib_text(text: &str, has_public_app: bool) -> String {
    if has_public_app {
        ensure_inner_attr_at_top(text)
    } else {
        text.to_string()
    }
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
        let created = finalize_lib_text(&template, has_public_app);
        std::fs::write(&lib_rs_path, &created)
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
        let updated = finalize_lib_text(&updated, has_public_app);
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
        let rewritten = finalize_lib_text(&template, has_public_app);
        std::fs::write(&lib_rs_path, rewritten)
            .with_context(|| format!("failed to write {}", lib_rs_path.display()))?;
        return Ok(LibWriteOutcome::RewroteLegacy);
    }

    let mut appended = content;
    if !appended.ends_with('\n') {
        appended.push('\n');
    }
    appended.push_str(&template);
    let appended = finalize_lib_text(&appended, has_public_app);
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

/// Insert a string dependency only when it is missing.
///
/// Used for `log`, where a user-pinned version must not be overwritten.
fn upsert_string_dep(table: &mut toml_edit::Table, key: &str, version: &str) {
    if !table.contains_key(key) {
        table[key] = toml_edit::value(version);
    }
}

/// Overwrite a dependency with a pinned string version.
///
/// Any existing value (string, inline table or other type) is replaced.
fn upsert_pinned_string_dep(table: &mut toml_edit::Table, key: &str, version: &str) {
    table[key] = toml_edit::value(version);
}

/// Update a dependency inline table in place.
///
/// Sets the given `entries` (overwriting existing values for those keys) and
/// removes source keys that conflict with the new source mode: when `entries`
/// contains `git`, `path`/`branch`/`tag`/`version`/`registry` are removed;
/// when it contains `path`, `git`/`rev`/`branch`/`tag`/`version`/`registry`
/// are removed. Extra keys such as `features`, `default-features`, `package`
/// and `optional` are preserved. A non-table existing value is replaced by an
/// inline table.
fn upsert_inline_dep(
    table: &mut toml_edit::Table,
    key: &str,
    entries: &[(&str, toml_edit::Value)],
) {
    let mut inline = match table.get(key) {
        Some(toml_edit::Item::Value(toml_edit::Value::InlineTable(existing))) => existing.clone(),
        Some(toml_edit::Item::Table(existing)) => {
            let mut inline = toml_edit::InlineTable::default();
            for (entry_key, item) in existing.iter() {
                if let Some(value) = item.as_value() {
                    inline.insert(entry_key, value.clone());
                }
            }
            inline
        }
        _ => toml_edit::InlineTable::default(),
    };

    let has_git = entries.iter().any(|(entry_key, _)| *entry_key == "git");
    let has_path = entries.iter().any(|(entry_key, _)| *entry_key == "path");
    let conflict_keys: &[&str] = if has_git {
        &["path", "branch", "tag", "version", "registry"]
    } else if has_path {
        &["git", "rev", "branch", "tag", "version", "registry"]
    } else {
        &[]
    };
    for conflict in conflict_keys {
        let _ = inline.remove(conflict);
    }
    for (entry_key, value) in entries {
        inline.insert(*entry_key, value.clone());
    }

    table[key] = toml_edit::Item::Value(toml_edit::Value::InlineTable(inline));
}

/// Locate the `ability` and `derive` crates inside a `crates` directory.
///
/// Both `<crates>/ability/Cargo.toml` and `<crates>/derive/Cargo.toml` must
/// exist for the layout to be accepted.
pub(crate) fn ability_crates_in(crates_dir: &Path) -> Option<AbilityCrates> {
    let ability = crates_dir.join(OHOS_ABILITY_MEMBER);
    let derive = crates_dir.join(OHOS_ABILITY_DERIVE_MEMBER);
    (ability.join("Cargo.toml").is_file() && derive.join("Cargo.toml").is_file())
        .then_some(AbilityCrates { ability, derive })
}

/// Ordered candidate `crates` directories for the sibling ability layout.
///
/// The explicit `DIOXUS_OHOS_ABILITY_SRC` override comes first, then
/// `deps-tauri3/openharmony-ability/crates` under every ancestor, then a
/// sibling `openharmony-ability/crates` under every ancestor. Candidates are
/// returned unvalidated; callers pick the first one that contains both crates
/// via [`ability_crates_in`], so an override missing either crate falls through
/// to the later candidates.
pub(crate) fn ability_crates_candidates(
    dioxus_path: &Path,
    env_src: Option<&Path>,
) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(env_src) = env_src {
        candidates.push(env_src.join(OHOS_ABILITY_CRATES_SUBDIR));
    }
    let ancestors: Vec<&Path> = dioxus_path.ancestors().collect();
    for ancestor in &ancestors {
        candidates.push(
            ancestor
                .join(OHOS_ABILITY_DEPS_TAURI_DIR)
                .join(OHOS_ABILITY_CRATES_DIR)
                .join(OHOS_ABILITY_CRATES_SUBDIR),
        );
    }
    for ancestor in &ancestors {
        candidates.push(
            ancestor
                .join(OHOS_ABILITY_CRATES_DIR)
                .join(OHOS_ABILITY_CRATES_SUBDIR),
        );
    }
    candidates
}

fn find_sibling_ability_crates_with(
    dioxus_path: &Path,
    env_src: Option<&Path>,
) -> Option<AbilityCrates> {
    ability_crates_candidates(dioxus_path, env_src)
        .into_iter()
        .find_map(|crates_dir| ability_crates_in(&crates_dir))
}

pub(crate) fn find_sibling_ability_crates(dioxus_path: &Path) -> Option<AbilityCrates> {
    let env_src = std::env::var_os(crate::build::OHOS_ABILITY_SRC_ENV).map(PathBuf::from);
    find_sibling_ability_crates_with(dioxus_path, env_src.as_deref())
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
                    if !DIOXUS_DEP_SOURCE_KEYS.contains(&key) {
                        inline.insert(key, value.clone());
                    }
                }
            }
            toml_edit::Item::Table(table) => {
                for (key, item) in table.iter() {
                    if !DIOXUS_DEP_SOURCE_KEYS.contains(&key) {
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
