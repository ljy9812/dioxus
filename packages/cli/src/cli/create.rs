use super::*;
use crate::TraceSrc;
use anyhow::{bail, Context};
use cargo_generate::{GenerateArgs, TemplatePath, Vcs};
use regex::Regex;
use std::{fs, path::Path};

pub(crate) static DEFAULT_TEMPLATE: &str = "gh:dioxuslabs/dioxus-template";
const OHOS_ABILITY_REPO: &str = "https://github.com/harmony-contrib/openharmony-ability.git";
// must match the napi version used by openharmony-ability itself, or the
// scaffolded cdylib links a second, incompatible napi runtime
const OHOS_NAPI_VERSION: &str = "1.2";
const OHOS_README_SECTION: &str = r#"
## OpenHarmony

This project includes the OpenHarmony entrypoint required by Dioxus.

```bash
dx serve --ohos
```
"#;

#[derive(Clone, Debug, Default, Deserialize, Parser)]
#[clap(name = "new")]
pub struct Create {
    /// Create a new Dioxus project at PATH
    pub path: PathBuf,

    /// Project name. Defaults to directory name
    #[arg(short, long)]
    pub name: Option<String>,

    /// Template path
    #[clap(short, long)]
    pub template: Option<String>,

    /// Branch to select when using `template` from a git repository.
    /// Mutually exclusive with: `--revision`, `--tag`.
    #[clap(long, conflicts_with_all(["revision", "tag"]))]
    pub branch: Option<String>,

    /// A commit hash to select when using `template` from a git repository.
    /// Mutually exclusive with: `--branch`, `--tag`.
    #[clap(long, conflicts_with_all(["branch", "tag"]))]
    pub revision: Option<String>,

    /// Tag to select when using `template` from a git repository.
    /// Mutually exclusive with: `--branch`, `--revision`.
    #[clap(long, conflicts_with_all(["branch", "revision"]))]
    pub tag: Option<String>,

    /// Specify a sub-template within the template repository to be used as the actual template
    #[clap(long)]
    pub subtemplate: Option<String>,

    /// Pass `<option>=<value>` for the used template (e.g., `foo=bar`)
    #[clap(short, long)]
    pub option: Vec<String>,

    /// Skip user interaction by using the default values for the used template.
    /// Default values can be overridden with `--option`
    #[clap(short, long)]
    pub yes: bool,

    /// Specify the VCS used to initialize the generated template.
    /// Options: `git`, `none`.
    #[arg(long, value_parser)]
    pub vcs: Option<Vcs>,

    /// Path to a local `dioxus` crate (must be a Cargo package named `dioxus`).
    /// Rewrites the generated project's dioxus dependency to a path dependency.
    #[clap(long)]
    pub dioxus_path: Option<PathBuf>,
}

impl Create {
    pub async fn create(mut self) -> Result<StructuredOutput> {
        let ohos_options = OhosScaffoldOptions {
            dioxus_path: match self.dioxus_path.as_deref() {
                Some(path) => Some(resolve_dioxus_path(path)?),
                None => None,
            },
        };

        // Project name defaults to directory name.
        if self.name.is_none() {
            self.name = Some(create::name_from_path(&self.path)?);
        }

        check_path(&self.path).await?;

        // Perform a connectivity check so we just don't it around doing nothing if there's a network error
        if self.template.is_none() {
            check_connectivity().await?;
        }

        // If no template is specified, use the default one and set the branch to the latest release.
        resolve_template_and_branch(&mut self.template, &mut self.branch);

        // cargo-generate requires the path to be created first.
        std::fs::create_dir_all(&self.path)?;

        let args = GenerateArgs {
            define: self.option,
            destination: Some(self.path),
            // NOTE: destination without init means base_dir + name, with —
            // means dest_dir. So use `init: true` and always handle
            // the dest_dir manually and carefully.
            // Cargo never adds name to the path. Name is solely for project name.
            // https://github.com/cargo-generate/cargo-generate/issues/1250
            init: true,
            name: self.name,
            silent: self.yes,
            vcs: self.vcs,
            template_path: TemplatePath {
                auto_path: self.template,
                branch: self.branch,
                revision: self.revision,
                subfolder: self.subtemplate,
                tag: self.tag,
                ..Default::default()
            },
            verbose: crate::logging::VERBOSITY
                .get()
                .map(|f| f.verbose)
                .unwrap_or(false),
            ..Default::default()
        };

        tracing::debug!(dx_src = ?TraceSrc::Dev, "Creating new project with args: {args:#?}");
        let path = cargo_generate::generate(args)?;

        post_create(&path, &self.vcs.unwrap_or(Vcs::Git), &ohos_options)?;

        Ok(StructuredOutput::Success)
    }
}

/// If no template is specified, use the default one and set the branch to the latest release.
///
/// Allows us to version templates under the v0.5/v0.6 scheme on the templates repo.
pub(crate) fn resolve_template_and_branch(
    template: &mut Option<String>,
    branch: &mut Option<String>,
) {
    if template.is_none() {
        use crate::dx_build_info::{PKG_VERSION_MAJOR, PKG_VERSION_MINOR};
        *template = Some(DEFAULT_TEMPLATE.to_string());

        if branch.is_none() {
            *branch = Some(format!("v{PKG_VERSION_MAJOR}.{PKG_VERSION_MINOR}"));
        }
    };
}

/// Extracts the last directory name from the `path`.
pub(crate) fn name_from_path(path: &Path) -> Result<String> {
    use path_absolutize::Absolutize;

    Ok(path
        .absolutize()?
        .to_path_buf()
        .file_name()
        .context("Current path does not include directory name".to_string())?
        .to_str()
        .context("Current directory name is not a valid UTF-8 string".to_string())?
        .to_string())
}

/// Post-creation actions for newly setup crates.
pub(crate) fn post_create(path: &Path, vcs: &Vcs, ohos: &OhosScaffoldOptions) -> Result<()> {
    let metadata = if let Some(parent_dir) = path.parent() {
        match cargo_metadata::MetadataCommand::new()
            .current_dir(parent_dir)
            .exec()
        {
            Ok(v) => Some(v),
            // Only 1 error means that CWD isn't a cargo project.
            Err(cargo_metadata::Error::CargoMetadata { .. }) => None,
            Err(err) => {
                anyhow::bail!("Couldn't retrieve cargo metadata: {:?}", err)
            }
        }
    } else {
        None
    };

    // 1. Add the new project to the workspace, if it exists.
    //    This must be executed first in order to run `cargo fmt` on the new project.
    let is_workspace = metadata.is_some();
    metadata.and_then(|metadata| {
        let cargo_toml_path = &metadata.workspace_root.join("Cargo.toml");
        let cargo_toml_str = std::fs::read_to_string(cargo_toml_path).ok()?;
        let relative_path = path.strip_prefix(metadata.workspace_root).ok()?;

        let mut cargo_toml: toml_edit::DocumentMut = cargo_toml_str.parse().ok()?;
        cargo_toml
            .get_mut("workspace")?
            .get_mut("members")?
            .as_array_mut()?
            .push(relative_path.display().to_string());

        std::fs::write(cargo_toml_path, cargo_toml.to_string()).ok()
    });

    // Apply Dioxus default scaffold tweaks before formatting.
    adapt_ohos_scaffold_with_options(path, ohos)?;

    // 2. Run `cargo fmt` on the new project.
    let mut cmd = Command::new("cargo");
    let cmd = cmd.arg("fmt").current_dir(path);
    let output = cmd.output().expect("failed to execute process");
    if !output.status.success() {
        tracing::error!(dx_src = ?TraceSrc::Dev, "cargo fmt failed");
        tracing::error!(dx_src = ?TraceSrc::Build, "stdout: {}", String::from_utf8_lossy(&output.stdout));
        tracing::error!(dx_src = ?TraceSrc::Build, "stderr: {}", String::from_utf8_lossy(&output.stderr));
    }

    // 3. Format the `Cargo.toml` and `Dioxus.toml` files.
    let toml_paths = [path.join("Cargo.toml"), path.join("Dioxus.toml")];
    for toml_path in &toml_paths {
        let Ok(toml) = std::fs::read_to_string(toml_path) else {
            continue;
        };

        let mut toml = toml.parse::<toml_edit::DocumentMut>().map_err(|e| {
            anyhow::anyhow!("failed to parse toml at {}: {}", toml_path.display(), e)
        })?;

        toml.as_table_mut().fmt();

        let as_string = toml.to_string();
        let new_string = remove_triple_newlines(&as_string);
        let mut file = std::fs::File::create(toml_path)?;
        file.write_all(new_string.as_bytes())?;
    }

    // 4. Remove any triple newlines from the readme.
    let readme_path = path.join("README.md");
    let readme = std::fs::read_to_string(&readme_path)?;
    let new_readme = remove_triple_newlines(&readme);
    let mut file = std::fs::File::create(readme_path)?;
    file.write_all(new_readme.as_bytes())?;

    // 5. Run git init
    if !is_workspace {
        vcs.initialize(path, Some("main"), true)?;
    }

    tracing::info!(
        dx_src = ?TraceSrc::Dev,
        "Generated project at {}\n\n`cd` to your project and run `dx serve` to start developing.\nMore information is available in the generated `README.md`.\n\nBuild cool things! ✌️",
        path.display(),
    );

    Ok(())
}

const INIT_ALLOWED_VCS_ENTRIES: [&str; 4] = [".git", ".hg", ".svn", ".jj"];
const DIOXUS_PATH_HINT: &str =
    "expected --dioxus-path to point to a Cargo package with `package.name = \"dioxus\"`";

/// Options that customize the OHOS scaffold applied after generation.
#[derive(Default, Clone, Debug)]
pub(crate) struct OhosScaffoldOptions {
    pub dioxus_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
struct AbilityCrates {
    ability: PathBuf,
    derive: PathBuf,
}

/// Check that `dx init` can populate `path` without overwriting user files.
///
/// A missing path, an empty directory, or a directory containing only VCS
/// metadata is allowed. Anything else is rejected with the conflicting entries
/// listed in sorted order.
pub(crate) fn check_init_path(path: &Path) -> Result<()> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(err).with_context(|| format!("failed to inspect {}", path.display()));
        }
    };

    if !metadata.is_dir() {
        bail!(
            "cannot initialize project at `{}`: path exists and is not a directory",
            path.display()
        );
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(path)
        .with_context(|| format!("failed to read directory {}", path.display()))?
    {
        let entry = entry.with_context(|| format!("failed to read entry in {}", path.display()))?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !INIT_ALLOWED_VCS_ENTRIES.contains(&name.as_str()) {
            entries.push(name);
        }
    }

    if entries.is_empty() {
        return Ok(());
    }

    entries.sort();
    bail!(
        "cannot initialize project at `{}`: directory is not empty; conflicting entries: {}",
        path.display(),
        entries.join(", ")
    );
}

/// Canonicalize and validate a `--dioxus-path` value.
pub(crate) fn resolve_dioxus_path(input: &Path) -> Result<PathBuf> {
    let path = dunce::canonicalize(input).with_context(|| {
        format!(
            "invalid --dioxus-path `{}`: path does not exist or cannot be accessed; {DIOXUS_PATH_HINT}",
            input.display()
        )
    })?;
    if !path.is_dir() {
        bail!(
            "invalid --dioxus-path `{}`: path is not a directory; {DIOXUS_PATH_HINT}",
            path.display()
        );
    }
    let cargo_toml_path = path.join("Cargo.toml");
    let cargo_toml = fs::read_to_string(&cargo_toml_path).with_context(|| {
        format!(
            "invalid --dioxus-path `{}`: failed to read Cargo.toml; {DIOXUS_PATH_HINT}",
            path.display()
        )
    })?;
    let document = cargo_toml
        .parse::<toml_edit::DocumentMut>()
        .with_context(|| {
            format!(
                "invalid --dioxus-path `{}`: failed to parse Cargo.toml; {DIOXUS_PATH_HINT}",
                path.display()
            )
        })?;
    if document["package"]["name"].as_str() != Some("dioxus") {
        bail!(
            "invalid --dioxus-path `{}`: {DIOXUS_PATH_HINT}",
            path.display()
        );
    }
    Ok(path)
}

fn find_sibling_ability_crates(dioxus_path: &Path) -> Option<AbilityCrates> {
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

fn toml_path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn rewrite_dioxus_dependency(doc: &mut toml_edit::DocumentMut, dioxus_path: &Path) {
    let dependencies = ensure_table(&mut doc["dependencies"]);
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
}

#[cfg(test)]
fn adapt_ohos_scaffold(path: &Path) -> Result<()> {
    adapt_ohos_scaffold_with_options(path, &OhosScaffoldOptions::default())
}

fn adapt_ohos_scaffold_with_options(path: &Path, options: &OhosScaffoldOptions) -> Result<()> {
    update_ohos_cargo_toml(path, options)?;
    let has_public_app = update_ohos_main_rs(path)?;
    write_ohos_lib_rs(path, has_public_app)?;
    write_ohos_build_rs(path)?;
    append_ohos_readme(path)?;
    Ok(())
}

fn update_ohos_cargo_toml(path: &Path, options: &OhosScaffoldOptions) -> Result<()> {
    let cargo_toml_path = path.join("Cargo.toml");
    let cargo_toml = std::fs::read_to_string(&cargo_toml_path)
        .with_context(|| format!("failed to read {}", cargo_toml_path.display()))?;
    let mut doc = cargo_toml
        .parse::<toml_edit::DocumentMut>()
        .with_context(|| format!("failed to parse {}", cargo_toml_path.display()))?;

    if let Some(dioxus_path) = options.dioxus_path.as_deref() {
        rewrite_dioxus_dependency(&mut doc, dioxus_path);
    }

    let lib = ensure_table(&mut doc["lib"]);
    if !lib.contains_key("crate-type") {
        lib["crate-type"] = array_item(["cdylib"]);
    }

    let features = ensure_table(&mut doc["features"]);
    if !features.contains_key("mobile") {
        features["mobile"] = array_item(["dioxus/mobile"]);
    }

    let sibling_crates = options
        .dioxus_path
        .as_deref()
        .and_then(find_sibling_ability_crates);
    let target = ensure_table(&mut doc["target"]);
    let ohos_target = ensure_child_table(target, r#"cfg(target_env = "ohos")"#);
    let ohos_dependencies = ensure_child_table(ohos_target, "dependencies");
    let ability_entries = match &sibling_crates {
        Some(crates) => vec![(
            "path",
            toml_edit::Value::from(toml_path_string(&crates.ability)),
        )],
        None => vec![("git", toml_edit::Value::from(OHOS_ABILITY_REPO))],
    };
    upsert_inline_dep(ohos_dependencies, "openharmony-ability", &ability_entries);
    let derive_entries = match &sibling_crates {
        Some(crates) => vec![(
            "path",
            toml_edit::Value::from(toml_path_string(&crates.derive)),
        )],
        None => vec![("git", toml_edit::Value::from(OHOS_ABILITY_REPO))],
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

    let build_dependencies = ensure_table(&mut doc["build-dependencies"]);
    upsert_string_dep(build_dependencies, "napi-build-ohos", OHOS_NAPI_VERSION);

    std::fs::write(&cargo_toml_path, doc.to_string())
        .with_context(|| format!("failed to write {}", cargo_toml_path.display()))?;
    Ok(())
}

fn update_ohos_main_rs(path: &Path) -> Result<bool> {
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
        Regex::new(r"(?m)^fn\s+App\s*\(").expect("App component regex should compile");
    if !app_fn_regex.is_match(&main_rs) {
        tracing::warn!(
            dx_src = ?TraceSrc::Dev,
            "Skipping automatic OpenHarmony App export because `src/main.rs` does not define `fn App(...)`."
        );
        return Ok(false);
    }

    let rewritten = app_fn_regex.replace(&main_rs, "pub fn App(").to_string();
    std::fs::write(&main_rs_path, rewritten)
        .with_context(|| format!("failed to write {}", main_rs_path.display()))?;
    Ok(true)
}

fn write_ohos_lib_rs(path: &Path, has_public_app: bool) -> Result<()> {
    let lib_rs_path = path.join("src").join("lib.rs");
    let contents = if has_public_app {
        r#"#![cfg_attr(not(target_env = "ohos"), allow(dead_code))]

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
"#
    } else {
        r#"#[cfg(target_env = "ohos")]
compile_error!(
    "OpenHarmony scaffolding requires a public `App` component in `src/main.rs`. \
Add `pub fn App() -> Element` or replace `src/lib.rs` with your own OpenHarmony entrypoint."
);
"#
    };

    std::fs::write(&lib_rs_path, contents)
        .with_context(|| format!("failed to write {}", lib_rs_path.display()))?;
    Ok(())
}

fn write_ohos_build_rs(path: &Path) -> Result<()> {
    let build_rs_path = path.join("build.rs");
    std::fs::write(
        &build_rs_path,
        r#"fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_ENV");

    if std::env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() == Some("ohos") {
        napi_build_ohos::setup();
    }
}
"#,
    )
    .with_context(|| format!("failed to write {}", build_rs_path.display()))?;
    Ok(())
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

fn ensure_table(item: &mut toml_edit::Item) -> &mut toml_edit::Table {
    if !item.is_table() {
        *item = toml_edit::Item::Table(toml_edit::Table::new());
    }
    item.as_table_mut().expect("item should be a table")
}

fn ensure_child_table<'a>(parent: &'a mut toml_edit::Table, key: &str) -> &'a mut toml_edit::Table {
    if !parent.contains_key(key) {
        parent[key] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    parent[key]
        .as_table_mut()
        .expect("child item should be a table")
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

fn remove_triple_newlines(string: &str) -> String {
    let mut new_string = String::new();
    for char in string.chars() {
        if char == '\n' && new_string.ends_with("\n\n") {
            continue;
        }
        new_string.push(char);
    }
    new_string
}

/// Check if the requested project can be created in the filesystem
pub(crate) async fn check_path(path: &std::path::PathBuf) -> Result<()> {
    match fs::metadata(path) {
        Ok(_metadata) => {
            bail!(
                "A file or directory with the given project name \"{}\" already exists.",
                path.to_string_lossy()
            )
        }
        Err(_err) => Ok(()),
    }
}

/// Perform a health check against github itself before we attempt to download any templates hosted
/// on github.
pub(crate) async fn check_connectivity() -> Result<()> {
    if crate::verbosity_or_default().offline {
        return Ok(());
    }

    use crate::styles::{GLOW_STYLE, LINK_STYLE};
    let client = reqwest::Client::new();
    for x in 0..=5 {
        tokio::select! {
            res = client.head("https://github.com/DioxusLabs/").header("User-Agent", "dioxus-cli").send() => {
                if res.is_ok() {
                    return Ok(());
                }
                tokio::time::sleep(std::time::Duration::from_millis(2000)).await;
            },
            _ = tokio::time::sleep(std::time::Duration::from_millis(if x == 1 { 500 } else { 2000 })) => {}
        }
        if x == 0 {
            eprintln!("{GLOW_STYLE}warning{GLOW_STYLE:#}: Waiting for {LINK_STYLE}https://github.com/dioxuslabs{LINK_STYLE:#}...")
        } else {
            eprintln!(
                "{GLOW_STYLE}warning{GLOW_STYLE:#}: ({x}/5) Taking a while, maybe your internet is down?"
            );
        }
    }

    bail!(
        "Error connecting to template repository. Try cloning the template manually or add `dioxus` to a `cargo new` project."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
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

    fn write_scaffold_fixture(dir: &Path, cargo_toml: &str, main_rs: &str) -> Result<()> {
        fs::create_dir_all(dir.join("src"))?;
        fs::write(dir.join("Cargo.toml"), cargo_toml)?;
        fs::write(dir.join("src").join("main.rs"), main_rs)?;
        fs::write(dir.join("README.md"), "# Demo\n")?;
        Ok(())
    }

    fn write_dioxus_crate(dir: &Path, cargo_toml: &str) -> Result<PathBuf> {
        fs::create_dir_all(dir)?;
        fs::write(dir.join("Cargo.toml"), cargo_toml)?;
        Ok(dunce::canonicalize(dir)?)
    }

    fn default_dioxus_crate(dir: &Path) -> Result<PathBuf> {
        write_dioxus_crate(
            dir,
            r#"[package]
name = "dioxus"
version = "0.7.10"
edition = "2021"
"#,
        )
    }

    fn scaffold_dirs() -> Result<(TempDir, PathBuf)> {
        let dir = tempfile::tempdir()?;
        let app = dir.path().join("app");
        write_scaffold_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
        Ok((dir, app))
    }

    fn inline_dep<'a>(
        table: &'a toml_edit::Table,
        name: &str,
    ) -> Option<&'a toml_edit::InlineTable> {
        table.get(name)?.as_value()?.as_inline_table()
    }

    fn ohos_dependencies(doc: &toml_edit::DocumentMut) -> Option<&toml_edit::Table> {
        doc.get("target")?
            .get(r#"cfg(target_env = "ohos")"#)?
            .get("dependencies")?
            .as_table()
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

    fn fixture_with_features() -> Result<(TempDir, PathBuf)> {
        let dir = tempfile::tempdir()?;
        let app = dir.path().join("app");
        write_scaffold_fixture(
            &app,
            r#"[package]
name = "hello-ohos"
version = "0.1.0"
edition = "2021"

[dependencies]
dioxus = { version = "0.7.0", features = ["router"], default-features = false }
"#,
            SCAFFOLD_MAIN_RS,
        )?;
        Ok((dir, app))
    }

    /// UT for `dx init`/`dx new` OHOS scaffold snapshot: all required scaffold
    /// markers exist and a second adapt is byte-identical (idempotent).
    #[test]
    fn ohos_scaffold_template_snapshot() -> Result<()> {
        let (_root, app) = scaffold_dirs()?;

        adapt_ohos_scaffold(&app)?;

        let cargo_toml = fs::read_to_string(app.join("Cargo.toml"))?;
        assert!(cargo_toml.contains(r#"crate-type = ["cdylib"]"#));
        assert!(cargo_toml.contains(r#"mobile = ["dioxus/mobile"]"#));

        let parsed = cargo_toml.parse::<toml_edit::DocumentMut>()?;
        let deps = ohos_dependencies(&parsed).expect("ohos target dependencies table");
        let ability = inline_dep(deps, "openharmony-ability").expect("openharmony-ability table");
        assert_eq!(
            ability.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO)
        );
        let derive = inline_dep(deps, "openharmony-ability-derive")
            .expect("openharmony-ability-derive table");
        assert_eq!(
            derive.get("git").and_then(|v| v.as_str()),
            Some(OHOS_ABILITY_REPO)
        );
        for (name, version) in [
            ("napi-ohos", OHOS_NAPI_VERSION),
            ("napi-derive-ohos", OHOS_NAPI_VERSION),
            ("log", "0.4"),
        ] {
            assert_eq!(
                deps.get(name)
                    .and_then(|item| item.as_value())
                    .and_then(|value| value.as_str()),
                Some(version),
                "missing or wrong OHOS dependency {name}"
            );
        }
        let build_deps = parsed["build-dependencies"]
            .as_table()
            .expect("build-dependencies table");
        assert_eq!(
            build_deps
                .get("napi-build-ohos")
                .and_then(|item| item.as_value())
                .and_then(|value| value.as_str()),
            Some(OHOS_NAPI_VERSION)
        );

        let main_rs = fs::read_to_string(app.join("src").join("main.rs"))?;
        assert!(main_rs.contains("pub fn App("));

        let lib_rs = fs::read_to_string(app.join("src").join("lib.rs"))?;
        assert!(lib_rs.contains(r#"#[path = "main.rs"]"#));
        assert!(lib_rs.contains("with_openharmony_app"));
        assert!(lib_rs.contains("#[ability]"));

        let build_rs = fs::read_to_string(app.join("build.rs"))?;
        assert!(build_rs.contains("napi_build_ohos::setup();"));

        let readme = fs::read_to_string(app.join("README.md"))?;
        assert_eq!(readme.matches("dx serve --ohos").count(), 1);

        let before = snapshot_files(&app)?;
        adapt_ohos_scaffold(&app)?;
        let after = snapshot_files(&app)?;
        assert_eq!(before, after, "second adapt must be byte-identical");

        let readme = fs::read_to_string(app.join("README.md"))?;
        assert_eq!(readme.matches("dx serve --ohos").count(), 1);

        Ok(())
    }

    /// UT for OHOS scaffold idempotence across all scaffolded files.
    #[test]
    fn ohos_scaffold_is_idempotent() -> Result<()> {
        let (_root, app) = scaffold_dirs()?;

        adapt_ohos_scaffold(&app)?;
        let before = snapshot_files(&app)?;
        adapt_ohos_scaffold(&app)?;
        let after = snapshot_files(&app)?;

        assert_eq!(before, after);
        Ok(())
    }

    /// UT for the missing-App branch: `src/lib.rs` gets a cfg-gated
    /// `compile_error!` and `main.rs` is left without `pub fn App`.
    #[test]
    fn ohos_scaffold_without_app_writes_compile_error() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let app = dir.path().join("app");
        write_scaffold_fixture(&app, SCAFFOLD_CARGO_TOML, "fn main() {}\n")?;

        adapt_ohos_scaffold(&app)?;

        let lib_rs = fs::read_to_string(app.join("src").join("lib.rs"))?;
        assert!(lib_rs.contains("compile_error!"));
        assert!(lib_rs.contains(r#"target_env = "ohos""#));
        let main_rs = fs::read_to_string(app.join("src").join("main.rs"))?;
        assert!(!main_rs.contains("pub fn App"));
        Ok(())
    }

    #[test]
    fn adapt_ohos_scaffold_adds_required_files_and_dependencies() -> Result<()> {
        let (_root, app) = scaffold_dirs()?;

        adapt_ohos_scaffold(&app)?;

        let cargo_toml = fs::read_to_string(app.join("Cargo.toml"))?;
        assert!(cargo_toml.contains("crate-type = [\"cdylib\"]"));
        assert!(cargo_toml.contains("mobile = [\"dioxus/mobile\"]"));
        assert!(cargo_toml.contains("openharmony-ability"));
        assert!(cargo_toml.contains("napi-build-ohos"));

        let parsed = cargo_toml.parse::<toml_edit::DocumentMut>()?;
        assert!(
            parsed["target"][r#"cfg(target_env = "ohos")"#]["dependencies"]
                .as_table()
                .is_some()
        );

        let main_rs = std::fs::read_to_string(app.join("src").join("main.rs"))?;
        assert!(main_rs.contains("pub fn App()"));

        let lib_rs = std::fs::read_to_string(app.join("src").join("lib.rs"))?;
        assert!(lib_rs.contains(r#"#[path = "main.rs"]"#));
        assert!(lib_rs.contains("with_openharmony_app"));

        let build_rs = std::fs::read_to_string(app.join("build.rs"))?;
        assert!(build_rs.contains("napi_build_ohos::setup();"));

        let readme = std::fs::read_to_string(app.join("README.md"))?;
        assert!(readme.contains("dx serve --ohos"));

        Ok(())
    }

    /// UT for `check_init_path`: non-empty directory is rejected with a sorted
    /// conflict list (including hidden entries) and existing files are untouched.
    #[test]
    fn check_init_path_rejects_non_empty_directory_listing_entries() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("notes"))?;
        fs::write(project.join("Cargo.toml"), "original cargo")?;
        fs::write(project.join(".env"), "secret=1")?;

        let err = check_init_path(&project)
            .expect_err("non-empty directory must be rejected")
            .to_string();

        assert!(err.contains("Cargo.toml"), "{err}");
        assert!(err.contains("notes"), "{err}");
        assert!(err.contains(".env, Cargo.toml, notes"), "{err}");
        assert_eq!(
            fs::read_to_string(project.join("Cargo.toml"))?,
            "original cargo"
        );
        assert_eq!(fs::read_to_string(project.join(".env"))?, "secret=1");
        Ok(())
    }

    /// UT for `check_init_path`: missing/empty/VCS-only directories are accepted.
    #[test]
    fn check_init_path_allows_empty_and_vcs_only_directory() -> Result<()> {
        let dir = tempfile::tempdir()?;

        assert!(check_init_path(&dir.path().join("missing")).is_ok());

        let empty = dir.path().join("empty");
        fs::create_dir_all(&empty)?;
        assert!(check_init_path(&empty).is_ok());

        let git_only = dir.path().join("git-only");
        fs::create_dir_all(git_only.join(".git"))?;
        assert!(check_init_path(&git_only).is_ok());

        let all_vcs = dir.path().join("all-vcs");
        for name in [".git", ".hg", ".svn", ".jj"] {
            fs::create_dir_all(all_vcs.join(name))?;
        }
        assert!(check_init_path(&all_vcs).is_ok());

        let hidden = dir.path().join("hidden");
        fs::create_dir_all(&hidden)?;
        fs::write(hidden.join(".env"), "x")?;
        assert!(check_init_path(&hidden).is_err());

        let other = dir.path().join("other");
        fs::create_dir_all(&other)?;
        fs::write(other.join("notes.txt"), "x")?;
        assert!(check_init_path(&other).is_err());

        Ok(())
    }

    /// UT for `check_init_path`: an existing file path is rejected without modification.
    #[test]
    fn check_init_path_rejects_existing_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("file.txt");
        fs::write(&file, "keep me")?;

        let err = check_init_path(&file)
            .expect_err("existing file must be rejected")
            .to_string();
        assert!(err.contains("path exists and is not a directory"), "{err}");
        assert_eq!(fs::read_to_string(&file)?, "keep me");
        Ok(())
    }

    /// UT for `--dioxus-path`: rewrites dependency to path and preserves
    /// features/default-features while dropping version.
    #[test]
    fn scaffold_dioxus_path_rewrites_dependency_and_preserves_features() -> Result<()> {
        let (root, app) = fixture_with_features()?;
        let dioxus = default_dioxus_crate(&root.path().join("local-dioxus"))?;
        let options = OhosScaffoldOptions {
            dioxus_path: Some(dioxus.clone()),
        };

        adapt_ohos_scaffold_with_options(&app, &options)?;

        let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
        let deps = doc["dependencies"].as_table().expect("dependencies table");
        let dioxus_dep = inline_dep(deps, "dioxus").expect("dioxus inline table");
        assert_eq!(
            dioxus_dep.get("path").and_then(|v| v.as_str()),
            Some(toml_path_string(&dioxus).as_str())
        );
        assert!(dioxus_dep.get("version").is_none());
        let features = dioxus_dep
            .get("features")
            .and_then(|v| v.as_array())
            .expect("features array");
        let features: Vec<&str> = features.iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(features, vec!["router"]);
        assert_eq!(
            dioxus_dep.get("default-features").and_then(|v| v.as_bool()),
            Some(false)
        );
        Ok(())
    }

    /// UT for `--dioxus-path` validation: non-dioxus crates, missing paths and
    /// files are rejected with both error tokens.
    #[test]
    fn scaffold_dioxus_path_rejects_non_dioxus_crate() -> Result<()> {
        let dir = tempfile::tempdir()?;

        let missing = dir.path().join("missing");
        let file = dir.path().join("file");
        fs::write(&file, "not a crate")?;
        let other = dir.path().join("other");
        write_dioxus_crate(
            &other,
            r#"[package]
name = "other"
version = "0.1.0"
"#,
        )?;
        let no_manifest = dir.path().join("no-manifest");
        fs::create_dir_all(&no_manifest)?;

        for (label, path) in [
            ("missing", missing),
            ("file", file),
            ("other", other),
            ("no-manifest", no_manifest),
        ] {
            let err = resolve_dioxus_path(&path)
                .expect_err("invalid dioxus path must fail")
                .to_string();
            assert!(err.contains("--dioxus-path"), "{label}: {err}");
            assert!(err.contains(r#"package.name = "dioxus""#), "{label}: {err}");
        }
        Ok(())
    }

    /// UT for `resolve_dioxus_path`: a valid dioxus crate is canonicalized.
    #[test]
    fn check_dioxus_path_accepts_dioxus_crate_and_canonicalizes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let dioxus_dir = dir.path().join("packages").join("dioxus");
        fs::create_dir_all(&dioxus_dir)?;
        fs::write(
            dioxus_dir.join("Cargo.toml"),
            "[package]\nname = \"dioxus\"\nversion = \"0.7.10\"\n",
        )?;
        let expected = dunce::canonicalize(&dioxus_dir)?;

        let resolved = resolve_dioxus_path(&dioxus_dir)?;

        assert_eq!(resolved, expected);
        Ok(())
    }

    /// UT for `--dioxus-path`: `[workspace]`-style `version.workspace = true`
    /// still only requires `[package].name = "dioxus"`.
    #[test]
    fn check_dioxus_path_accepts_workspace_inherited_dioxus() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let dioxus_dir = dir.path().join("packages").join("dioxus");
        let resolved = write_dioxus_crate(
            &dioxus_dir,
            r#"[package]
name = "dioxus"
version.workspace = true
edition.workspace = true
"#,
        )?;

        assert_eq!(resolve_dioxus_path(&dioxus_dir)?, resolved);
        Ok(())
    }

    /// UT for `--dioxus-path`: a plain string dependency becomes a path table
    /// without `version`.
    #[test]
    fn scaffold_dioxus_path_string_dependency_converted_to_table() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let app = dir.path().join("app");
        write_scaffold_fixture(
            &app,
            r#"[package]
name = "hello-ohos"
version = "0.1.0"
edition = "2021"

[dependencies]
dioxus = "0.7.0"
"#,
            SCAFFOLD_MAIN_RS,
        )?;
        let dioxus = default_dioxus_crate(&dir.path().join("dioxus-crate"))?;
        let options = OhosScaffoldOptions {
            dioxus_path: Some(dioxus.clone()),
        };

        adapt_ohos_scaffold_with_options(&app, &options)?;

        let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
        let deps = doc["dependencies"].as_table().expect("dependencies table");
        let dioxus_dep = inline_dep(deps, "dioxus").expect("dioxus inline table");
        assert_eq!(
            dioxus_dep.get("path").and_then(|v| v.as_str()),
            Some(toml_path_string(&dioxus).as_str())
        );
        assert!(dioxus_dep.get("version").is_none());
        Ok(())
    }

    /// UT for `--dioxus-path`: a missing dioxus dependency is inserted as a
    /// path table.
    #[test]
    fn scaffold_dioxus_path_inserts_dependency_when_missing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let app = dir.path().join("app");
        write_scaffold_fixture(
            &app,
            r#"[package]
name = "hello-ohos"
version = "0.1.0"
edition = "2021"
"#,
            SCAFFOLD_MAIN_RS,
        )?;
        let dioxus = default_dioxus_crate(&dir.path().join("dioxus-crate"))?;
        let options = OhosScaffoldOptions {
            dioxus_path: Some(dioxus.clone()),
        };

        adapt_ohos_scaffold_with_options(&app, &options)?;

        let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
        let deps = doc["dependencies"].as_table().expect("dependencies table");
        let dioxus_dep = inline_dep(deps, "dioxus").expect("dioxus inline table");
        assert_eq!(
            dioxus_dep.get("path").and_then(|v| v.as_str()),
            Some(toml_path_string(&dioxus).as_str())
        );
        assert!(dioxus_dep.get("version").is_none());
        Ok(())
    }

    /// UT for `--dioxus-path` in a fork layout: sibling ability crates are
    /// preferred over the git dependency.
    #[test]
    fn scaffold_prefers_sibling_ability_path_over_git() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let dioxus_dir = root.join("dioxus").join("packages").join("dioxus");
        let dioxus = default_dioxus_crate(&dioxus_dir)?;
        let ability_dir = root
            .join("deps-tauri3")
            .join("openharmony-ability")
            .join("crates")
            .join("ability");
        let derive_dir = root
            .join("deps-tauri3")
            .join("openharmony-ability")
            .join("crates")
            .join("derive");
        for crate_dir in [&ability_dir, &derive_dir] {
            fs::create_dir_all(crate_dir)?;
            fs::write(
                crate_dir.join("Cargo.toml"),
                "[package]\nname = \"stub\"\nversion = \"0.1.0\"\n",
            )?;
        }
        let app = root.join("app");
        write_scaffold_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
        let options = OhosScaffoldOptions {
            dioxus_path: Some(dioxus.clone()),
        };

        adapt_ohos_scaffold_with_options(&app, &options)?;

        let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
        let deps = ohos_dependencies(&doc).expect("ohos target dependencies table");
        let ability = inline_dep(deps, "openharmony-ability").expect("ability table");
        assert_eq!(
            ability.get("path").and_then(|v| v.as_str()),
            Some(toml_path_string(&dunce::canonicalize(&ability_dir)?).as_str())
        );
        assert!(ability.get("git").is_none());
        let derive = inline_dep(deps, "openharmony-ability-derive").expect("derive table");
        assert_eq!(
            derive.get("path").and_then(|v| v.as_str()),
            Some(toml_path_string(&dunce::canonicalize(&derive_dir)?).as_str())
        );
        assert!(derive.get("git").is_none());
        Ok(())
    }

    /// UT for `--dioxus-path` without a sibling fork layout: falls back to the
    /// git ability repository.
    #[test]
    fn scaffold_keeps_git_ability_dependency_without_sibling() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let dioxus = default_dioxus_crate(&dir.path().join("dioxus-crate"))?;
        let app = dir.path().join("app");
        write_scaffold_fixture(&app, SCAFFOLD_CARGO_TOML, SCAFFOLD_MAIN_RS)?;
        let options = OhosScaffoldOptions {
            dioxus_path: Some(dioxus),
        };

        adapt_ohos_scaffold_with_options(&app, &options)?;

        let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
        let deps = ohos_dependencies(&doc).expect("ohos target dependencies table");
        for name in ["openharmony-ability", "openharmony-ability-derive"] {
            let dep = inline_dep(deps, name).expect("ability inline table");
            assert_eq!(
                dep.get("git").and_then(|v| v.as_str()),
                Some(OHOS_ABILITY_REPO),
                "{name}"
            );
            assert!(dep.get("path").is_none(), "{name}");
        }
        assert!(find_sibling_ability_crates(&dir.path().join("dioxus-crate")).is_none());
        Ok(())
    }

    /// UT for default scaffold options: the template's dioxus dependency stays
    /// untouched while the OHOS scaffold is still written.
    #[test]
    fn scaffold_keeps_template_dependency_without_dioxus_path() -> Result<()> {
        let (_root, app) = scaffold_dirs()?;

        adapt_ohos_scaffold_with_options(&app, &OhosScaffoldOptions::default())?;

        let doc = fs::read_to_string(app.join("Cargo.toml"))?.parse::<toml_edit::DocumentMut>()?;
        let deps = doc["dependencies"].as_table().expect("dependencies table");
        let dioxus_dep = inline_dep(deps, "dioxus").expect("dioxus inline table");
        assert_eq!(
            dioxus_dep.get("version").and_then(|v| v.as_str()),
            Some("0.7.0")
        );
        assert!(dioxus_dep.get("path").is_none());
        let features = dioxus_dep
            .get("features")
            .and_then(|v| v.as_array())
            .expect("features array");
        assert_eq!(features.len(), 0);
        let doc_has_ohos = ohos_dependencies(&doc).is_some();
        assert!(doc_has_ohos);
        assert!(doc["lib"]["crate-type"].is_array());
        Ok(())
    }

    /// UT for `toml_path_string`: always uses forward slashes.
    #[test]
    fn toml_path_string_uses_forward_slashes() {
        let path = Path::new(r"C:\work\dioxus\packages\dioxus");
        assert_eq!(toml_path_string(path), "C:/work/dioxus/packages/dioxus");
    }
}

// todo: re-enable these tests with better parallelization
//
// #[cfg(test)]
// pub(crate) mod tests {
//     use escargot::{CargoBuild, CargoRun};
//     use std::sync::LazyLock;
//     use std::fs::{create_dir_all, read_to_string};
//     use std::path::{Path, PathBuf};
//     use std::process::Command;
//     use tempfile::tempdir;
//     use toml::Value;

//     static BINARY: LazyLock<CargoRun> = LazyLock::new(|| {
//         CargoBuild::new()
//             .bin(env!("CARGO_BIN_NAME"))
//             .current_release()
//             .run()
//             .expect("Couldn't build the binary for tests.")
//     });

//     // Note: tests below (at least 6 of them) were written to mainly test
//     // correctness of project's directory and its name, because previously it
//     // was broken and tests bring a peace of mind. And also so that I don't have
//     // to run my local hand-made tests every time.

//     pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

//     pub(crate) fn subcommand(name: &str) -> Command {
//         let mut command = BINARY.command();
//         command.arg(name).arg("--yes"); // Skip any questions by choosing default answers.
//         command
//     }

//     pub(crate) fn get_cargo_toml_path(project_path: &Path) -> PathBuf {
//         project_path.join("Cargo.toml")
//     }

//     pub(crate) fn get_project_name(cargo_toml_path: &Path) -> Result<String> {
//         Ok(toml::from_str::<Value>(&read_to_string(cargo_toml_path)?)?
//             .get("package")
//             .unwrap()
//             .get("name")
//             .unwrap()
//             .as_str()
//             .unwrap()
//             .to_string())
//     }

//     fn subcommand_new() -> Command {
//         subcommand("new")
//     }

//     #[test]
//     fn test_subcommand_new_with_dot_path() -> Result<()> {
//         let project_dir = "dir";
//         let project_name = project_dir;

//         let temp_dir = tempdir()?;
//         // Make current dir's name deterministic.
//         let current_dir = temp_dir.path().join(project_dir);
//         create_dir_all(&current_dir)?;
//         let project_path = &current_dir;
//         assert!(project_path.exists());

//         assert!(subcommand_new()
//             .arg(".")
//             .current_dir(&current_dir)
//             .status()
//             .is_ok());

//         let cargo_toml_path = get_cargo_toml_path(project_path);
//         assert!(cargo_toml_path.exists());
//         assert_eq!(get_project_name(&cargo_toml_path)?, project_name);
//         Ok(())
//     }

//     #[test]
//     fn test_subcommand_new_with_1_dir_path() -> Result<()> {
//         let project_dir = "dir";
//         let project_name = project_dir;

//         let current_dir = tempdir()?;

//         assert!(subcommand_new()
//             .arg(project_dir)
//             .current_dir(&current_dir)
//             .status()
//             .is_ok());

//         let project_path = current_dir.path().join(project_dir);
//         let cargo_toml_path = get_cargo_toml_path(&project_path);
//         assert!(project_path.exists());
//         assert!(cargo_toml_path.exists());
//         assert_eq!(get_project_name(&cargo_toml_path)?, project_name);
//         Ok(())
//     }

//     #[test]
//     fn test_subcommand_new_with_2_dir_path() -> Result<()> {
//         let project_dir = "a/b";
//         let project_name = "b";

//         let current_dir = tempdir()?;

//         assert!(subcommand_new()
//             .arg(project_dir)
//             .current_dir(&current_dir)
//             .status()
//             .is_ok());

//         let project_path = current_dir.path().join(project_dir);
//         let cargo_toml_path = get_cargo_toml_path(&project_path);
//         assert!(project_path.exists());
//         assert!(cargo_toml_path.exists());
//         assert_eq!(get_project_name(&cargo_toml_path)?, project_name);
//         Ok(())
//     }

//     #[test]
//     fn test_subcommand_new_with_dot_path_and_custom_name() -> Result<()> {
//         let project_dir = "dir";
//         let project_name = "project";

//         let temp_dir = tempdir()?;
//         // Make current dir's name deterministic.
//         let current_dir = temp_dir.path().join(project_dir);
//         create_dir_all(&current_dir)?;
//         let project_path = &current_dir;
//         assert!(project_path.exists());

//         assert!(subcommand_new()
//             .arg("--name")
//             .arg(project_name)
//             .arg(".")
//             .current_dir(&current_dir)
//             .status()
//             .is_ok());

//         let cargo_toml_path = get_cargo_toml_path(project_path);
//         assert!(cargo_toml_path.exists());
//         assert_eq!(get_project_name(&cargo_toml_path)?, project_name);
//         Ok(())
//     }

//     #[test]
//     fn test_subcommand_new_with_1_dir_path_and_custom_name() -> Result<()> {
//         let project_dir = "dir";
//         let project_name = "project";

//         let current_dir = tempdir()?;

//         assert!(subcommand_new()
//             .arg(project_dir)
//             .arg("--name")
//             .arg(project_name)
//             .current_dir(&current_dir)
//             .status()
//             .is_ok());

//         let project_path = current_dir.path().join(project_dir);
//         let cargo_toml_path = get_cargo_toml_path(&project_path);
//         assert!(project_path.exists());
//         assert!(cargo_toml_path.exists());
//         assert_eq!(get_project_name(&cargo_toml_path)?, project_name);
//         Ok(())
//     }

//     #[test]
//     fn test_subcommand_new_with_2_dir_path_and_custom_name() -> Result<()> {
//         let project_dir = "a/b";
//         let project_name = "project";

//         let current_dir = tempdir()?;

//         assert!(subcommand_new()
//             .arg(project_dir)
//             .arg("--name")
//             .arg(project_name)
//             .current_dir(&current_dir)
//             .status()
//             .is_ok());

//         let project_path = current_dir.path().join(project_dir);
//         let cargo_toml_path = get_cargo_toml_path(&project_path);
//         assert!(project_path.exists());
//         assert!(cargo_toml_path.exists());
//         assert_eq!(get_project_name(&cargo_toml_path)?, project_name);
//         Ok(())
//     }
// }
