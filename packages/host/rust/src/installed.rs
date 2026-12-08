//! Provides the plugins installed in the configuration folder to the page and finds their sidecars (the provision of
//! installed plugins in docs/spec/installation.md). A file is read only from the folder that the installation recorded
//! in installed.json. The installation state is read at every request, so a page loaded after a change sees that
//! change. The format check uses the implementation of the command line sok.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::Serialize;
use serde_json::value::RawValue;
use soksak_sok::install::{InstalledState, PluginFiles};

use crate::application_log::log_error;
use crate::platform::{CoreRootHost, CoreRootResolver};
use crate::sidecars::{Owner, SidecarDeclaration, Sidecars};

/// The path through which the page reads the list of installed plugins.
pub const INSTALLED_PLUGINS_PATH: &str = "/installed-plugins.json";

/// One enabled installed plugin, its file folder and its plugin.json in compact form.
struct InstalledPlugin {
    id: String,
    package: String,
    version: String,
    dir: PathBuf,
    manifest: Box<RawValue>,
}

/// Returns the enabled installed plugins in id order. The installation folder is recorded as a path relative to the
/// configuration folder, and the conversion report of a format 1 file is written to the standard error, which is the
/// application log (docs/spec/installation.md).
fn enabled_plugins(config_dir: &Path) -> Result<(Vec<InstalledPlugin>, InstalledState), String> {
    let (state, mut manifests) = soksak_sok::plugins::read_installed_manifests(config_dir)?;
    let mut plugins = vec![];
    for (id, plugin) in &state.plugins {
        if !plugin.enabled {
            continue;
        }
        let manifest = manifests
            .remove(id)
            .ok_or_else(|| format!("plugin {id} has no installed manifest"))?;
        plugins.push(InstalledPlugin {
            id: id.clone(),
            package: soksak_sok::plugins::installed_name(config_dir, plugin)?,
            version: plugin.version.clone(),
            dir: soksak_sok::install::join_stored_path(config_dir, &plugin.path),
            manifest: manifest.compact,
        });
    }
    plugins.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((plugins, state))
}

/// The folder of the enabled installed plugin, which the document regions of its surfaces serve at
/// soksak://<plugin>/ (docs/spec/native-surfaces.md#document-regions).
pub fn plugin_folder(config_dir: &Path, plugin: &str) -> Result<PathBuf, String> {
    let state = soksak_sok::plugins::read_installed_record(config_dir)?;
    let Some(entry) = state.plugins.get(plugin).filter(|entry| entry.enabled) else {
        return Err(format!("plugin {plugin} is not installed and enabled"));
    };
    soksak_sok::plugins::read_installed_manifest(config_dir, plugin, entry)?;
    Ok(soksak_sok::install::join_stored_path(
        config_dir,
        &entry.path,
    ))
}

/// The sidecar facts of the installed plugins: plugin id, then sidecar name, then the kept fields of sidecar.json.
type SidecarFacts = BTreeMap<String, BTreeMap<String, serde_json::Map<String, serde_json::Value>>>;

/// The sidecar facts of each installed plugin, by plugin id and then by sidecar name: the message form and the host read
/// operations of the sidecar.json of each sidecar dependency (docs/spec/sidecars.md#messages). Only those two fields are
/// kept; the page validates them. A plugin without sidecar dependencies has no entry.
fn sidecar_facts(config_dir: &Path) -> Result<SidecarFacts, String> {
    let mut facts: SidecarFacts = BTreeMap::new();
    for declaration in installed_sidecars(config_dir)? {
        // A sidecar that the installation cannot read has no facts; the host refuses it and a send to it fails with the
        // error.
        if declaration.error.is_some() {
            continue;
        }
        let file = declaration.folder.join("sidecar.json");
        let value: serde_json::Value = serde_json::from_slice(&declaration.data)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let serde_json::Value::Object(object) = value else {
            return Err(format!("{}: expected an object", file.display()));
        };
        let kept: serde_json::Map<String, serde_json::Value> = object
            .into_iter()
            .filter(|(key, _)| key == "message")
            .collect();
        for plugin in &declaration.dependents {
            facts
                .entry(plugin.clone())
                .or_default()
                .insert(declaration.name.clone(), kept.clone());
        }
    }
    Ok(facts)
}

/// The content of /installed-plugins.json. For each plugin it holds the installed plugin.json as the manifest, so that
/// the page registers the plugins before the first screen, and the facts of its sidecar dependencies. When the installation
/// state cannot be read, it is an { "error" } document.
pub fn installed_plugins_document(config_dir: &Path, diagnostics: bool) -> Vec<u8> {
    #[derive(Serialize)]
    struct Entry {
        id: String,
        package: String,
        version: String,
        folder: String,
        manifest: Box<RawValue>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sidecars: Option<BTreeMap<String, serde_json::Map<String, serde_json::Value>>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        diagnostics: Option<Box<RawValue>>,
    }
    let failure = |error: String| {
        serde_json::to_vec(&serde_json::json!({ "error": error }))
            // default: the serialization of one string does not fail, and when it fails, a fixed error document is
            // used.
            .unwrap_or_else(|_| br#"{"error":"the error text cannot be encoded"}"#.to_vec())
    };
    let plugins = match enabled_plugins(config_dir) {
        Ok((plugins, _)) => plugins,
        Err(error) => return failure(error),
    };
    let mut facts = match sidecar_facts(config_dir) {
        Ok(facts) => facts,
        Err(error) => return failure(error),
    };
    let mut entries = vec![];
    for plugin in plugins {
        let mut entry = Entry {
            sidecars: facts.remove(&plugin.id),
            id: plugin.id,
            package: plugin.package,
            version: plugin.version,
            folder: plugin.dir.display().to_string(),
            manifest: plugin.manifest,
            diagnostics: None,
        };
        if diagnostics {
            let file = plugin.dir.join("diagnostics.json");
            match std::fs::read_to_string(&file) {
                // default: a plugin without diagnostics.json has no diagnostic declaration.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return failure(format!("{}: {error}", file.display())),
                Ok(text) => match RawValue::from_string(soksak_sok::plugins::compact_json(&text)) {
                    Ok(raw) if serde_json::from_str::<serde_json::Value>(raw.get()).is_ok() => {
                        entry.diagnostics = Some(raw)
                    }
                    _ => return failure(format!("{} is not valid JSON", file.display())),
                },
            }
        }
        entries.push(entry);
    }
    #[derive(Serialize)]
    struct Document {
        plugins: Vec<Entry>,
    }
    match serde_json::to_vec(&Document { plugins: entries }) {
        Ok(data) => data,
        Err(error) => failure(error.to_string()),
    }
}

/// What /modules/<package>/<path> points to.
#[derive(Debug, PartialEq)]
pub enum Module {
    /// The package of the application frontend.
    Frontend,
    /// A package of an enabled installed plugin, but the file is missing or the path is wrong.
    Missing,
    /// A file of an enabled installed plugin.
    File(PathBuf),
}

/// The file at a relative path inside a package when every part of the path is a name and the file is a regular file.
fn inside_package(dir: &Path, parts: &[&str]) -> Module {
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return Module::Missing;
    }
    let file = parts
        .iter()
        .fold(dir.to_path_buf(), |path, part| path.join(part));
    if file.is_file() {
        Module::File(file)
    } else {
        Module::Missing
    }
}

/// The path prefix that serves the shared modules of extension points.
pub const SHARED_PREFIX: &str = "/shared/";

/// Returns the file that extends.<point>.modules of the plugin.json of the enabled installed plugin maps the specifier
/// of /shared/<plugin id>.<point>/<specifier>.js to. The path ends in .js because the webview protocol takes the MIME
/// type of a module from its path. Another path is Frontend. A path without .js, a point that the plugin does not
/// declare, a specifier that the point does not map, a missing file and a path outside the package are Missing.
pub fn installed_shared(config_dir: &Path, url_path: &str) -> Result<Module, String> {
    #[derive(serde::Deserialize)]
    struct Point {
        // default: a point without shared modules has no modules.
        #[serde(default)]
        modules: std::collections::BTreeMap<String, String>,
    }
    #[derive(serde::Deserialize)]
    struct Manifest {
        // default: the plugin.json of a plugin that declares no extension point has no extends.
        #[serde(default)]
        extends: std::collections::BTreeMap<String, Point>,
    }
    let Some(rest) = url_path.strip_prefix(SHARED_PREFIX) else {
        return Ok(Module::Frontend);
    };
    let Some(((id, point), specifier)) = rest
        .split_once('/')
        .and_then(|(key, file)| Some((key.split_once('.')?, file.strip_suffix(".js")?)))
        .filter(|(_, specifier)| !specifier.is_empty())
    else {
        return Ok(Module::Missing);
    };
    let state = soksak_sok::plugins::read_installed_record(config_dir)?;
    let Some(plugin) = state.plugins.get(id).filter(|plugin| plugin.enabled) else {
        return Ok(Module::Missing);
    };
    let dir = soksak_sok::install::join_stored_path(config_dir, &plugin.path);
    let installed = soksak_sok::plugins::read_installed_manifest(config_dir, id, plugin)?;
    let manifest: Manifest = serde_json::from_str(installed.compact.get())
        .map_err(|error| format!("{}: {error}", dir.join("plugin.json").display()))?;
    let Some(target) = manifest
        .extends
        .get(point)
        .and_then(|point| point.modules.get(specifier))
    else {
        return Ok(Module::Missing);
    };
    let parts: Vec<&str> = target.split('/').collect();
    Ok(inside_package(&dir, &parts))
}

/// Returns the path when /modules/<package>/<path> is a file of an enabled installed plugin.
pub fn installed_module(config_dir: &Path, url_path: &str) -> Result<Module, String> {
    let Some(rest) = url_path.strip_prefix("/modules/") else {
        return Ok(Module::Frontend);
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let count = if parts[0].starts_with('@') { 2 } else { 1 };
    if parts.len() <= count {
        return Ok(Module::Frontend);
    }
    let name = parts[..count].join("/");
    // default: an installation that cannot be read has no installed plugin, so the bundled frontend serves the path and the
    // core modules load; /installed-plugins.json carries the error and the start records it
    // (docs/spec/installation.md#serving-installed-plugins).
    let Ok(Some(dir)) = installed_package(config_dir, &name) else {
        return Ok(Module::Frontend);
    };
    Ok(inside_package(&dir, &parts[count..]))
}

/// Returns the folder of the enabled installed plugin of the package `name`, or None when no enabled plugin has it. The
/// name of a plugin is in its package.json, so the request reads the names in id order up to that plugin, and the
/// manifest of that plugin alone. A package.json that cannot be read names no package; /installed-plugins.json carries
/// its error.
fn installed_package(config_dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let state = soksak_sok::plugins::read_installed_record(config_dir)?;
    for (id, plugin) in state.plugins.iter().filter(|(_, plugin)| plugin.enabled) {
        if soksak_sok::plugins::installed_name(config_dir, plugin).is_ok_and(|found| found == name)
        {
            soksak_sok::plugins::read_installed_manifest(config_dir, id, plugin)?;
            return Ok(Some(soksak_sok::install::join_stored_path(
                config_dir,
                &plugin.path,
            )));
        }
    }
    Ok(None)
}

/// A file that the core root serves to a view: its content and its content type.
#[derive(Debug, PartialEq)]
pub struct CoreRootFile {
    pub data: Vec<u8>,
    pub content_type: &'static str,
}

/// The file of the bundled frontend that lists the core targets of the view import map. The staging tool writes it from
/// viewCoreTargets of @soksak/plugin-api (CORE_ROOT_FILE), so the host holds no copy of the list.
const CORE_ROOT_FILE: &str = "core-root.json";

/// Reads the core targets of the view import map from core-root.json of the bundled frontend. A missing file, a file that
/// is not a JSON array of core target paths, or a path outside /modules is an error.
fn core_root_targets(frontend: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Vec<String>, String> {
    let data = frontend(CORE_ROOT_FILE).ok_or_else(|| {
        format!("{CORE_ROOT_FILE}: the core targets are missing from the bundled frontend")
    })?;
    let paths: Vec<String> = serde_json::from_slice(&data)
        .map_err(|_| format!("{CORE_ROOT_FILE}: expected a JSON array of core target paths"))?;
    if let Some(path) = paths.iter().find(|path| !path.starts_with("/modules/")) {
        return Err(format!(
            "{CORE_ROOT_FILE}: {path:?} is not a core target path"
        ));
    }
    Ok(paths)
}

/// Serves a core target of the view import map to a view of plugin. A page asks for each of its modules while it starts, so the
/// request reads the installation record and the manifest of plugin and no manifest of another plugin.
fn core_target(
    config_dir: &Path,
    plugin: &str,
    url_path: &str,
    frontend: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Option<CoreRootFile>, String> {
    let state = soksak_sok::plugins::read_installed_record(config_dir)?;
    let Some(entry) = state.plugins.get(plugin).filter(|entry| entry.enabled) else {
        return Ok(refuse_core_root(url_path, plugin));
    };
    soksak_sok::plugins::read_installed_manifest(config_dir, plugin, entry)?;
    let name = url_path.trim_start_matches('/');
    let data = frontend(name)
        .ok_or_else(|| format!("{url_path}: the core file is missing from the bundled frontend"))?;
    Ok(Some(CoreRootFile {
        data,
        content_type: core_content_type(url_path),
    }))
}

/// Returns the file at url_path of the core root for a view of plugin (docs/spec/plugin-processes.md, rule 4). A core
/// target is read from the bundled frontend, which frontend gives by its name without a leading slash. Any other path is
/// read from an installed plugin folder only when the granted item rule (granted_files) grants it to plugin; the rule
/// reads the installation record at each request. Ok(None) is a refused path, and the refusal is written as an error
/// record. An error is returned when the declarations are malformed, or when a core target or a granted file is missing
/// or unreadable.
pub fn core_root(
    config_dir: &Path,
    plugin: &str,
    url_path: &str,
    frontend: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Option<CoreRootFile>, String> {
    let targets = core_root_targets(frontend)?;
    if targets.iter().any(|target| target == url_path) {
        return core_target(config_dir, plugin, url_path, frontend);
    }
    let (plugins, state) = enabled_plugins(config_dir)?;
    if !plugins.iter().any(|entry| entry.id == plugin) {
        return Ok(refuse_core_root(url_path, plugin));
    }
    let mut files = BTreeMap::new();
    for entry in &plugins {
        let manifest_file = entry.dir.join("plugin.json");
        let text = std::fs::read_to_string(&manifest_file)
            .map_err(|error| format!("{}: {error}", manifest_file.display()))?;
        let manifest: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("{}: {error}", manifest_file.display()))?;
        files.insert(
            entry.id.clone(),
            PluginFiles {
                package: entry.package.clone(),
                manifest,
            },
        );
    }
    let granted = soksak_sok::install::granted_files(&state, &files, plugin)?;
    if !granted.iter().any(|path| path == url_path) {
        return Ok(refuse_core_root(url_path, plugin));
    }
    let module = if url_path.starts_with(SHARED_PREFIX) {
        installed_shared(config_dir, url_path)?
    } else {
        installed_module(config_dir, url_path)?
    };
    let Module::File(file) = module else {
        return Err(format!(
            "{url_path} is granted to {plugin}, but its file is missing"
        ));
    };
    let data = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(Some(CoreRootFile {
        data,
        content_type: core_content_type(url_path),
    }))
}

/// The bundled frontend as the core root reads it: the bytes of a file by its name without a leading slash.
pub type CoreFrontend = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Returns the core root resolver of the configuration folder. The resolver answers each request of a view with core_root,
/// and an error of core_root is written to the application log and answered not found. The inputs are data: the folder and
/// the bundled frontend, so the resolver is tested without a platform.
pub fn core_root_resolver(config_dir: PathBuf, frontend: CoreFrontend) -> CoreRootResolver {
    Box::new(
        move |plugin, url_path| match core_root(&config_dir, plugin, url_path, &*frontend) {
            Ok(file) => file,
            Err(error) => {
                log_error("core root", error);
                None
            }
        },
    )
}

/// Registers the core root resolver of the configuration folder with the platform (core_root_resolver).
pub fn register_core_root(
    platform: &dyn CoreRootHost,
    config_dir: PathBuf,
    frontend: CoreFrontend,
) -> Result<(), String> {
    platform.set_core_root(core_root_resolver(config_dir, frontend))
}

/// Writes the refusal of url_path for plugin as an error record and returns the not found result.
fn refuse_core_root(url_path: &str, plugin: &str) -> Option<CoreRootFile> {
    log_error(
        "core root",
        format!("{url_path} is not granted to {plugin}"),
    );
    None
}

/// Returns the content type of a core root file by its extension. The table is fixed, so that both hosts give a file the
/// same type.
fn core_content_type(url_path: &str) -> &'static str {
    match Path::new(url_path)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("js" | "mjs") => "text/javascript",
        Some("json") => "application/json",
        Some("css") => "text/css",
        Some("html") => "text/html",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

/// Creates the sidecar channel of a host start with the installed sidecars of config_dir. When the installation cannot be
/// read, it records the error at the place installed plugins and declares no sidecar, so the host starts;
/// /installed-plugins.json carries the same error to the page (docs/spec/sidecars.md#declaration-and-startup). It records
/// host.sidecar.path with the folder that the environment of every sidecar puts first on PATH.
pub fn new_installed_sidecars<O: Owner>(config_dir: PathBuf) -> Result<Sidecars<O>, String> {
    // default: an installation that cannot be read declares no sidecar; the error is recorded, and the page shows it.
    let declarations = installed_sidecars(&config_dir).unwrap_or_else(|error| {
        log_error("installed plugins", &error);
        Vec::new()
    });
    let sidecars = Sidecars::new(&declarations, config_dir.clone())?;
    // The start records the folder that the environment of every sidecar puts first on PATH (docs/spec/sidecars.md#processes-of-a-surface).
    let folder = crate::sidecars::sok_folder()?;
    crate::event_record::emit_host(
        crate::event_log::Level::Info,
        "host.sidecar.path",
        serde_json::json!({
            "folder": folder.display().to_string(),
            "sok": folder.join("sok").display().to_string(),
        }),
    );
    // The hook of a session in a tab runs <config_dir>/sok, so it runs the sok of this application wherever its bundle lies
    // (docs/spec/sidecars.md#processes-of-a-surface). A link that cannot be written is recorded, and the application starts.
    if !config_dir.as_os_str().is_empty() {
        let linked = crate::platform::current()
            .and_then(|platform| platform.link_sok(&config_dir.join("sok"), &folder.join("sok")));
        if let Err(error) = linked {
            log_error("sok link", error);
        }
    }
    Ok(sidecars)
}

/// One folder grant of a plugin.json: the dependency sidecar that reads the folder, and the global folder setting of the plugin
/// that names it (docs/spec/sidecars.md#folder-grant).
#[derive(Debug, PartialEq)]
pub struct PluginGrant {
    pub sidecar: String,
    pub setting: String,
}

/// The folder grants of one enabled plugin. A plugin whose grants are refused has `error`, and its grant requests fail with it.
#[derive(Debug, PartialEq)]
pub struct PluginGrants {
    pub plugin: String,
    pub grants: Vec<PluginGrant>,
    pub error: Option<String>,
}

/// Returns the folder grants of the enabled installed plugins that declare grants, in the order of their ids.
pub fn installed_grants(config_dir: &Path) -> Result<Vec<PluginGrants>, String> {
    let (plugins, state) = enabled_plugins(config_dir)?;
    let mut grants = vec![];
    for plugin in plugins {
        let file = plugin.dir.join("plugin.json");
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        match parse_plugin_grants(&plugin.id, &text)
            .map_err(|error| format!("{}: {error}", file.display()))?
        {
            Ok(list) => {
                if let Some(error) = grant_sidecar_refusal(config_dir, &state, &plugin.id, &list) {
                    grants.push(PluginGrants {
                        plugin: plugin.id.clone(),
                        grants: vec![],
                        error: Some(error),
                    });
                } else if !list.is_empty() {
                    grants.push(PluginGrants {
                        plugin: plugin.id.clone(),
                        grants: list,
                        error: None,
                    });
                }
            }
            Err(error) => grants.push(PluginGrants {
                plugin: plugin.id.clone(),
                grants: vec![],
                error: Some(error),
            }),
        }
    }
    Ok(grants)
}

/// The refusal of the first grant whose installed sidecar does not declare `grant: true` in its sidecar.json, or `None` when every
/// sidecar of the grants serves folder grant requests (docs/spec/sidecars.md#refusals).
fn grant_sidecar_refusal(
    config_dir: &Path,
    state: &InstalledState,
    plugin: &str,
    grants: &[PluginGrant],
) -> Option<String> {
    for grant in grants {
        let Some(sidecar) = state.sidecars.get(&grant.sidecar) else {
            return Some(format!(
                "plugin {plugin}: grant sidecar {} has no installed version",
                grant.sidecar
            ));
        };
        let declaration =
            soksak_sok::install::join_stored_path(config_dir, &sidecar.path).join("sidecar.json");
        let declared = std::fs::read(&declaration)
            // default: a declaration that cannot be read refuses the grant below and names the sidecar.
            .ok()
            // default: a declaration that cannot be parsed refuses the grant below and names the sidecar.
            .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok());
        let Some(declared) = declared else {
            return Some(format!(
                "plugin {plugin}: grant sidecar {} declaration is not readable",
                grant.sidecar
            ));
        };
        if declared.get("grant") != Some(&serde_json::Value::Bool(true)) {
            return Some(format!(
                "sidecar {}: does not serve folder grant requests",
                grant.sidecar
            ));
        }
    }
    None
}

/// Checks the grants of the plugin.json text of plugin the way the plugin API checks them (checkGrants in
/// packages/plugin-api/index.js). The outer error is a text that does not parse; the inner error refuses the grants of the plugin:
/// each grant holds the sidecar and setting only, names a dependency, names a global folder setting of the plugin, and appears once
/// per pair.
fn parse_plugin_grants(
    plugin: &str,
    text: &str,
) -> Result<Result<Vec<PluginGrant>, String>, String> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        #[serde(default)]
        dependencies: std::collections::BTreeMap<String, serde_json::Value>,
        #[serde(default)]
        settings: Vec<Page>,
        // A present member is kept as read, so that null is a value that is not an array of grants, while an absent member is None.
        #[serde(default, deserialize_with = "present_value")]
        grants: Option<serde_json::Value>,
    }
    #[derive(serde::Deserialize)]
    struct Page {
        #[serde(default)]
        sections: Vec<Section>,
    }
    #[derive(serde::Deserialize)]
    struct Section {
        #[serde(default)]
        items: Vec<Item>,
    }
    #[derive(serde::Deserialize)]
    struct Item {
        #[serde(default)]
        key: String,
        #[serde(default)]
        component: String,
        #[serde(default)]
        scope: String,
    }
    let manifest: Manifest = serde_json::from_str(text)
        .map_err(|error| format!("plugin.json does not parse: {error}"))?;
    let items = match manifest.grants {
        None => return Ok(Ok(vec![])),
        Some(serde_json::Value::Array(items)) => items,
        Some(_) => return Ok(Err(format!("plugin {plugin}: grants must be an array"))),
    };
    // The first item of each key, as the plugin API reads the settings.
    let mut global = std::collections::BTreeMap::<String, bool>::new();
    for page in &manifest.settings {
        for section in &page.sections {
            for item in &section.items {
                if item.key.is_empty() {
                    continue;
                }
                global
                    .entry(item.key.clone())
                    .or_insert(item.component == "Folder" && item.scope == "global");
            }
        }
    }
    let mut grants = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for item in items {
        let serde_json::Value::Object(fields) = item else {
            return Ok(Err(format!("plugin {plugin}: grant must be an object")));
        };
        let mut keys: Vec<&String> = fields.keys().collect();
        keys.sort();
        for key in keys {
            if key != "sidecar" && key != "setting" {
                return Ok(Err(format!("plugin {plugin} grant: unknown field {key}")));
            }
        }
        let name = |field: &str| -> Result<String, String> {
            match fields.get(field) {
                None => Ok(String::new()),
                Some(serde_json::Value::String(value)) => Ok(value.clone()),
                Some(_) => Err(format!("plugin {plugin}: grant {field} is not a name")),
            }
        };
        let grant = match (name("sidecar"), name("setting")) {
            (Ok(sidecar), Ok(setting)) => PluginGrant { sidecar, setting },
            (Err(error), _) | (_, Err(error)) => return Ok(Err(error)),
        };
        if !manifest.dependencies.contains_key(&grant.sidecar) {
            return Ok(Err(format!(
                "plugin {plugin}: grant sidecar {} is not a dependency",
                grant.sidecar
            )));
        }
        // default: an absent setting is not a global folder setting, which the refusal below reports.
        if !global.get(&grant.setting).copied().unwrap_or(false) {
            return Ok(Err(format!(
                "plugin {plugin}: grant setting {} is not a global folder setting",
                grant.setting
            )));
        }
        if !seen.insert((grant.sidecar.clone(), grant.setting.clone())) {
            return Ok(Err(format!(
                "plugin {plugin}: grant {} {} is repeated",
                grant.sidecar, grant.setting
            )));
        }
        grants.push(grant);
    }
    Ok(Ok(grants))
}

/// Reads a present member as its JSON value, including null.
fn present_value<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<serde_json::Value>, D::Error> {
    serde::Deserialize::deserialize(deserializer).map(Some)
}

/// Returns the sidecars that the plugin.json dependencies of an enabled installed plugin specify, together with the
/// folder that the installation recorded.
/// A dependency that names the package of an installed plugin is not a sidecar.
pub fn installed_sidecars(config_dir: &Path) -> Result<Vec<SidecarDeclaration>, String> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        // default: the plugin.json of a plugin that uses no sidecar has no dependencies.
        // They are read in name order so that both hosts declare the sidecars in the same order.
        #[serde(default)]
        dependencies: std::collections::BTreeMap<String, String>,
    }
    let (plugins, state) = enabled_plugins(config_dir)?;
    let mut names = std::collections::BTreeSet::new();
    for plugin in state.plugins.values() {
        names.insert(soksak_sok::plugins::installed_name(config_dir, plugin)?);
    }
    let mut declarations: Vec<SidecarDeclaration> = vec![];
    for plugin in plugins {
        let file = plugin.dir.join("plugin.json");
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let manifest: Manifest =
            serde_json::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))?;
        for name in manifest.dependencies.into_keys() {
            // The package of an installed plugin is a plugin dependency, so it is not declared as a sidecar.
            if names.contains(&name) {
                continue;
            }
            // A sidecar that several plugins list is declared once, and each of them is one of its dependents.
            if let Some(item) = declarations.iter_mut().find(|item| item.name == name) {
                item.dependents.push(plugin.id.clone());
                continue;
            }
            // A sidecar that the installation cannot read is declared with its error, so the host refuses that sidecar
            // alone (docs/spec/sidecars.md#declaration-and-startup).
            let refused = |error: String| SidecarDeclaration {
                name: name.clone(),
                folder: PathBuf::new(),
                data: Vec::new(),
                error: Some(error),
                version: String::new(),
                dependents: vec![plugin.id.clone()],
            };
            let Some(sidecar) = state.sidecars.get(&name) else {
                declarations.push(refused(format!(
                    "{}: sidecar {name} has no installed version",
                    file.display()
                )));
                continue;
            };
            let folder = soksak_sok::install::join_stored_path(config_dir, &sidecar.path);
            let declaration = folder.join("sidecar.json");
            match std::fs::read(&declaration) {
                Ok(data) => declarations.push(SidecarDeclaration {
                    name,
                    folder,
                    data,
                    error: None,
                    version: sidecar.version.clone(),
                    dependents: vec![plugin.id.clone()],
                }),
                Err(error) => {
                    declarations.push(refused(format!("{}: {error}", declaration.display())))
                }
            }
        }
    }
    Ok(declarations)
}

/// The asset provider that provides the installed plugins. The application frontend provides the other paths. The setup
/// of the host decides the configuration folder.
pub struct InstalledAssets {
    pub frontend: Arc<dyn crate::assets::Assets>,
    pub config_dir: Arc<OnceLock<PathBuf>>,
    pub diagnostics: bool,
}

impl crate::assets::Assets for InstalledAssets {
    fn get(&self, key: &str) -> Option<Cow<'_, [u8]>> {
        let path = key;
        let Some(config_dir) = self.config_dir.get() else {
            log_error(path, "the configuration directory is not ready");
            return None;
        };
        if path == INSTALLED_PLUGINS_PATH {
            return Some(Cow::Owned(installed_plugins_document(
                config_dir,
                self.diagnostics,
            )));
        }
        // A file of the frontend reads nothing of the installation, so no plugin replaces it.
        if path.starts_with("/modules/")
            && let Some(file) = self.frontend.get(key)
        {
            return Some(file);
        }
        let module = if path.starts_with(SHARED_PREFIX) {
            installed_shared(config_dir, path)
        } else {
            installed_module(config_dir, path)
        };
        match module {
            Ok(Module::Frontend) => self.frontend.get(key),
            Ok(Module::Missing) => None,
            Ok(Module::File(file)) => match std::fs::read(&file) {
                Ok(data) => Some(Cow::Owned(data)),
                Err(error) => {
                    log_error(path, format!("{}: {error}", file.display()));
                    None
                }
            },
            Err(error) => {
                log_error(path, error);
                None
            }
        }
    }
}

/// Gives the writer the catalogs of the enabled installed plugins, which declare the classes of their events, and records each
/// catalog that it cannot use as an error of the place plugin catalog (docs/spec/logging.md#plugin-catalogs). The host applies it
/// when it starts and after each change of the installed plugins; the writer keeps the catalog of a plugin that a change removed,
/// because a page that loaded the plugin runs its code until it reloads, and it records the catalogs it holds.
pub fn apply_plugin_event_classes(log: &crate::event_log::EventLog, config_dir: &Path) {
    let (catalogs, errors) = soksak_sok::plugin_catalog::plugin_catalogs(config_dir);
    log.add_plugin_catalogs(catalogs);
    for error in errors {
        log_error("plugin catalog", error);
    }
}

/// The file of the bundled frontend that holds the view import map. The staging tool writes it from VIEW_IMPORTS of
/// @soksak/plugin-api (VIEW_IMPORTS_FILE), so the host holds no copy of the map.
const VIEW_IMPORTS_FILE: &str = "view-imports.json";

/// Returns the view import map text of the application: view-imports.json of the bundled frontend. A missing file, or a file
/// that is not UTF-8, is an error.
pub fn view_import_map_text(frontend: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<String, String> {
    let data = frontend(VIEW_IMPORTS_FILE).ok_or_else(|| {
        format!("{VIEW_IMPORTS_FILE}: the view import map is missing from the bundled frontend")
    })?;
    String::from_utf8(data).map_err(|error| {
        format!(
            "{VIEW_IMPORTS_FILE}: the view import map is not UTF-8 at byte {}",
            error.utf8_error().valid_up_to()
        )
    })
}

/// Sets the view import map of the application from view-imports.json of the bundled frontend. The native view handler inserts the
/// map into each view page (docs/spec/plugin-processes.md, rule 4). A missing file is an error.
pub fn register_view_import_map(
    platform: &dyn CoreRootHost,
    frontend: CoreFrontend,
) -> Result<(), String> {
    platform.set_view_import_map(&view_import_map_text(&*frontend)?)
}

#[cfg(test)]
#[path = "installed_reads_test.rs"]
mod reads_test;
