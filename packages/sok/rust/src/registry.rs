//! Checks the registry folder and writes index.json (docs/spec/cli.md). The command changes index.json once and only when every check passes.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::Error;
use crate::install::{
    self, CoreRelease, Index, PluginVersion, RegistryPlugin, RegistrySidecar, Release,
    SidecarVersion,
};
use crate::manifest::PLUGIN_CATEGORIES;
use crate::output::{hex, print_json, read_json_file, replace_file};

type Validate = fn(&Value) -> Result<(), String>;
type FileName = fn(&Value) -> Result<String, String>;

/// Reads the *.json files of one folder of the registry in name order, checks the entries, and then checks that each file name matches its entry.
fn read_entries(
    dir: &Path,
    kind: &str,
    validate: Validate,
    file_name: FileName,
) -> Result<Vec<Value>, String> {
    let folder = dir.join(kind);
    let listing = match std::fs::read_dir(&folder) {
        Ok(listing) => listing,
        // default: a registry without the folder has no entries of that kind.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(crate::files::file_error(folder.display(), &error)),
    };
    let mut names = vec![];
    for item in listing {
        let item = item.map_err(|error| crate::files::file_error(folder.display(), &error))?;
        if let Some(name) = item
            .file_name()
            .to_str()
            .filter(|name| name.ends_with(".json"))
        {
            names.push(name.to_string());
        }
    }
    names.sort();
    let mut entries = vec![];
    for name in names {
        let value = read_json_file(&folder, &name)?;
        validate(&value).map_err(|error| format!("{kind}/{name}: {error}"))?;
        let want = file_name(&value)?;
        if name != format!("{want}.json") {
            return Err(format!(
                "{kind}/{name} holds {want}; its file name must be {want}.json"
            ));
        }
        entries.push(value);
    }
    Ok(entries)
}

/// The folder of every entry of a plugin or sidecar release, the layout that `npm pack` writes
/// (docs/spec/installation.md#plugin-release).
pub(crate) const PACKAGE_ROOT: &str = "package/";

/// The path segment that the binary store of a page reserves. The host answers that path before it looks up a file, so a
/// plugin release cannot hold a file under it (docs/spec/native-surfaces.md).
pub(crate) const BINARY_SEGMENT: &str = ".binary";

/// The modules that plugin.json loads and their names: the surface module, the page of a view composition, the page of
/// each dialog, in the sorted order of the dialog names, the page of the service, the page of each tab overlay, in its order,
/// and the files of ui.
pub(crate) fn manifest_modules(manifest: &Value) -> Vec<(String, String)> {
    let mut modules = vec![];
    let mut add = |what: String, value: &Value| {
        if let Some(module) = value.as_str() {
            modules.push((what, module.to_string()));
        }
    };
    add("surface module".into(), &manifest["surface"]["module"]);
    if manifest["surface"]["composition"]["kind"] == "view" {
        add(
            "view page".into(),
            &manifest["surface"]["composition"]["page"],
        );
    }
    if let Some(dialogs) = manifest["dialogs"].as_object() {
        for dialog in dialogs.values() {
            add("dialog page".into(), &dialog["page"]);
        }
    }
    add("service page".into(), &manifest["service"]["page"]);
    if let Some(overlays) = manifest["tabOverlays"].as_array() {
        for overlay in overlays {
            add("tab overlay page".into(), &overlay["composition"]["page"]);
        }
    }
    // The spec of each ui surface, in the sorted order of the surface names, and the components file of ui
    // (docs/spec/plugin-ui.md#declaration). A spec composition has no page.
    if let Some(surfaces) = manifest["ui"]["surfaces"].as_object() {
        for surface in surfaces.values() {
            add("ui spec".into(), &surface["spec"]);
        }
    }
    add("ui components".into(), &manifest["ui"]["components"]);
    modules
}

/// The paths of the files of a release under PACKAGE_ROOT, without that folder. extract refuses an entry outside it.
fn release_paths(data: &[u8]) -> Result<std::collections::BTreeSet<String>, String> {
    let mut reader = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut paths = std::collections::BTreeSet::new();
    for entry in reader.entries().map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry
            .path()
            .map_err(|error| error.to_string())?
            .display()
            .to_string();
        if let Some(name) = path.strip_prefix(PACKAGE_ROOT) {
            paths.insert(name.to_string());
        }
    }
    Ok(paths)
}

/// Checks the files of a plugin release against its plugin.json: no file is under a BINARY_SEGMENT folder, and every module
/// that plugin.json loads is a file of the release.
pub(crate) fn check_release_modules(data: &[u8], manifest: &Value) -> Result<(), String> {
    let paths = release_paths(data)?;
    if let Some(name) = paths
        .iter()
        .find(|name| name.split('/').any(|segment| segment == BINARY_SEGMENT))
    {
        return Err(format!(
            "plugin release holds {name}: the {BINARY_SEGMENT} path is reserved for the binary store"
        ));
    }
    for (what, module) in manifest_modules(manifest) {
        if !paths.contains(&module) {
            return Err(format!(
                "plugin.json: {what} {module} is not in the release"
            ));
        }
    }
    Ok(())
}

/// Refuses a declared executable path of sidecar.json whose last segment ends with `.exe` in any letter case: the path names
/// the program without the extension of Windows, which the file of the path on Windows adds
/// (docs/spec/sidecars.md#executable-file). field is the member of sidecar.json that holds the path.
pub fn check_declared_executable(field: &str, path: &str) -> Result<(), String> {
    if path.to_ascii_lowercase().ends_with(".exe") {
        return Err(format!(
            "{field} {path} names the extension .exe, which Windows adds"
        ));
    }
    Ok(())
}

/// The file of a declared executable path in a release of platform: the path with `.exe` in a release of Windows, and the path
/// itself otherwise (docs/spec/sidecars.md#executable-file).
fn release_executable(path: &str, platform: &str) -> String {
    if platform.starts_with("windows-") {
        format!("{path}.exe")
    } else {
        path.to_string()
    }
}

/// Checks the files of a sidecar release of platform against its sidecar.json: no declared executable path names the
/// extension `.exe`, and the files of the executable and the replay executable that it names are files of the release
/// (docs/spec/installation.md#sidecar-release).
pub(crate) fn check_sidecar_release(data: &[u8], platform: &str) -> Result<(), String> {
    let files = release_files(data, &["sidecar.json"])?;
    let declaration: Value = serde_json::from_slice(&files["sidecar.json"])
        .map_err(|error| format!("sidecar.json is not valid JSON: {error}"))?;
    let paths = release_paths(data)?;
    let mut declared = vec![("executable", &declaration["executable"])];
    if declaration.get("replay").is_some() {
        declared.push(("replay.executable", &declaration["replay"]["executable"]));
    }
    if let Some(helpers) = declaration["helpers"].as_array() {
        for (index, helper) in helpers.iter().enumerate() {
            if let Some(path) = helper["executable"].as_str() {
                check_declared_executable(&format!("helpers[{index}].executable"), path)
                    .map_err(|error| format!("sidecar.json: {error}"))?;
            }
        }
    }
    for (what, value) in declared {
        let path = value
            .as_str()
            .ok_or_else(|| format!("sidecar.json: {what} must be a path"))?;
        check_declared_executable(what, path).map_err(|error| format!("sidecar.json: {error}"))?;
        let file = release_executable(path, platform);
        if !paths.contains(&file) {
            return Err(format!("sidecar.json: {what} {file} is not in the release"));
        }
    }
    Ok(())
}

/// Reads the contents of the files of a release that are listed in names, each from `package/<name>`.
pub(crate) fn release_files(
    data: &[u8],
    names: &[&str],
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut reader = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut found = BTreeMap::new();
    for entry in reader.entries().map_err(|error| error.to_string())? {
        let mut entry = entry.map_err(|error| error.to_string())?;
        let path = entry
            .path()
            .map_err(|error| error.to_string())?
            .display()
            .to_string();
        let Some(name) = path.strip_prefix(PACKAGE_ROOT) else {
            continue;
        };
        if names.contains(&name) {
            let mut content = vec![];
            entry
                .read_to_end(&mut content)
                .map_err(|error| error.to_string())?;
            found.insert(name.to_string(), content);
        }
    }
    if let Some(name) = names.iter().find(|name| !found.contains_key(**name)) {
        return Err(format!("the release holds no {name}"));
    }
    Ok(found)
}

/// Reads the body at the address of a release and compares the sha256.
pub(crate) fn read_release(at: &str, release: &Release) -> Result<Vec<u8>, String> {
    let fetcher = crate::fetch::Fetcher::default();
    let data = fetcher
        .read(&release.url, fetcher.release)
        .map_err(|error| format!("{at}: {error}"))?;
    // For file: the error names the path, and for https: it names the URL.
    let shown = if release.url.starts_with("file:") {
        install::file_path(&release.url).map_err(|error| format!("{at}: {error}"))?
    } else {
        release.url.clone()
    };
    let got = hex(&Sha256::digest(&data));
    if got != release.sha256 {
        return Err(format!(
            "{at}: {shown} has sha256 {got}, the entry says {}",
            release.sha256
        ));
    }
    Ok(data)
}

/// Checks that a plugin release holds the plugin.json id and the package.json of its entry, and that the sidecar
/// dependencies of plugin.json equal the sidecars of the entry. It returns the plugin dependencies of plugin.json.
/// The maker and the categories that the index holds for a plugin, read from the plugin.json of its newest version.
type IndexedFields = (String, Vec<String>);

/// The version of the plugin entry with the highest version number. The index checks each version as `x.y.z`.
fn newest_version(plugin: &RegistryPlugin) -> Result<&PluginVersion, String> {
    // A version that is not semver is refused, not skipped, so the newest version of the index is the one that the plugin lists.
    let mut newest: Option<(semver::Version, &PluginVersion)> = None;
    for version in &plugin.versions {
        let parsed = semver::Version::parse(&version.version).map_err(|error| {
            format!(
                "plugin {} version {} is not semver x.y.z: {error}",
                plugin.id, version.version
            )
        })?;
        if newest.as_ref().is_none_or(|(best, _)| parsed > *best) {
            newest = Some((parsed, version));
        }
    }
    newest
        .map(|(_, version)| version)
        .ok_or_else(|| format!("plugin {} has no version", plugin.id))
}

/// Reads maker and categories of the plugin.json of the newest version for the index. maker is required and 1 to 100 characters;
/// categories is optional and holds the plugin categories of core, and it is empty when plugin.json has none
/// (docs/spec/registry.md#build).
fn indexed_manifest_fields(manifest: &Value, at: &str) -> Result<IndexedFields, String> {
    let maker = manifest
        .get("maker")
        .ok_or_else(|| format!("{at}: plugin.json maker is required"))?
        .as_str()
        .filter(|maker| (1..=100).contains(&maker.chars().count()))
        .ok_or_else(|| format!("{at}: plugin.json maker must be 1 to 100 characters"))?;
    let mut categories: Vec<String> = Vec::new();
    if manifest.get("categories").is_some() {
        let names = crate::manifest::plugin_category_list(manifest, "categories")
            .map_err(|error| format!("{at} plugin.json: {error}"))?;
        for name in names {
            if !PLUGIN_CATEGORIES.iter().any(|category| category == &name) {
                return Err(format!(
                    "{at} plugin.json: categories category {name} is not a plugin category of core"
                ));
            }
            if categories.contains(&name) {
                return Err(format!(
                    "{at} plugin.json: categories category {name} repeats"
                ));
            }
            categories.push(name);
        }
    }
    Ok((maker.to_string(), categories))
}

/// The UTC date of the build as YYYY-MM-DD (docs/spec/registry.md#build).
fn utc_today() -> Result<String, String> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();
    // The civil date of the day count since 1970-01-01 in the proleptic Gregorian calendar.
    let z = (seconds / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

fn check_plugin_release(
    index: &Index,
    plugin: &RegistryPlugin,
    version: &PluginVersion,
    newest: bool,
) -> Result<(BTreeMap<String, String>, Option<IndexedFields>), String> {
    let at = format!("plugin {} {} package", plugin.id, version.version);
    let data = read_release(&at, &version.release)?;
    let files = release_files(&data, &["package.json", "plugin.json"])
        .map_err(|error| format!("{at}: {error}"))?;
    let manifest: Value = serde_json::from_slice(&files["plugin.json"])
        .map_err(|error| format!("{at}: plugin.json is not valid JSON: {error}"))?;
    if manifest["id"] != plugin.id.as_str() {
        return Err(format!("{at}: plugin.json id is not {}", plugin.id));
    }
    let pkg: Value = serde_json::from_slice(&files["package.json"])
        .map_err(|error| format!("{at}: package.json is not valid JSON: {error}"))?;
    install::validate_package_json(&pkg).map_err(|error| format!("{at}: {error}"))?;
    for (field, got, want) in [
        ("name", &pkg["name"], &plugin.package),
        ("version", &pkg["version"], &version.version),
        (
            "engines.soksak",
            &pkg["engines"]["soksak"],
            &version.engines.soksak,
        ),
    ] {
        let got = got
            .as_str()
            .ok_or_else(|| format!("{at}: package.json {field} is not text"))?;
        if got != want {
            return Err(format!(
                "{at}: package.json {field} is {got}, the entry says {want}"
            ));
        }
    }
    let dependencies =
        install::manifest_dependencies(&manifest).map_err(|error| format!("{at}: {error}"))?;
    let (plugins, sidecars) =
        install::classify_dependencies(index, &plugin.id, &version.version, &dependencies)?;
    if sidecars != version.sidecars {
        return Err(format!(
            "{at}: plugin.json dependencies {} differ from the entry {}",
            json!(sidecars),
            json!(version.sidecars)
        ));
    }
    let fields = if newest {
        Some(indexed_manifest_fields(&manifest, &at)?)
    } else {
        None
    };
    Ok((plugins, fields))
}

/// Checks the plugin dependencies that a plugin version records in the index: each names a listed plugin, and a listed version
/// of that plugin satisfies its range. A read version and a carried version are judged alike, so a carried version whose
/// dependency has no listed version fails the build.
fn check_plugin_dependencies(
    index: &Index,
    plugin: &RegistryPlugin,
    version: &PluginVersion,
) -> Result<(), String> {
    for (name, range) in &version.plugins {
        let Some(entry) = index.plugins.iter().find(|entry| &entry.package == name) else {
            return Err(format!(
                "{} {}: dependency {name} is neither a plugin nor a sidecar of the registry",
                plugin.id, version.version
            ));
        };
        let satisfied = entry
            .versions
            .iter()
            .any(|candidate| install::satisfies(&candidate.version, range));
        if !satisfied {
            return Err(format!(
                "{} {}: plugin dependency {name} {range} is satisfied by no listed version",
                plugin.id, version.version
            ));
        }
    }
    Ok(())
}

/// Reads the index that a previous publication wrote from location and checks it as a registry index. A failure names
/// location, and the caller writes nothing (docs/spec/registry.md#build).
pub(crate) fn read_previous_index(location: &str) -> Result<Index, String> {
    let fetcher = crate::fetch::Fetcher::default();
    let data = fetcher
        .read_index(location)
        .map_err(|error| format!("previous index {location}: {error}"))?;
    let value: Value = serde_json::from_slice(&data)
        .map_err(|error| format!("previous index {location} is not valid JSON: {error}"))?;
    install::validate_registry_index(&value)
        .map_err(|error| format!("previous index {location}: {error}"))
}

/// Returns the version of the previous index that has the same plugin identity and version record as version, or None when
/// the previous index does not list it. Such a release keeps the hash that the previous build checked, and its recorded
/// plugin dependencies are carried with it.
fn listed_plugin<'a>(
    previous: Option<&'a Index>,
    plugin: &RegistryPlugin,
    version: &PluginVersion,
) -> Option<&'a PluginVersion> {
    let previous = previous?;
    let old = previous
        .plugins
        .iter()
        .find(|entry| entry.id == plugin.id)?;
    if old.package != plugin.package
        || old.name != plugin.name
        || old.repository != plugin.repository
    {
        return None;
    }
    let listed = old
        .versions
        .iter()
        .find(|candidate| candidate.version == version.version)?;
    if listed.release != version.release
        || listed.engines.soksak != version.engines.soksak
        || listed.sidecars != version.sidecars
    {
        return None;
    }
    Some(listed)
}

/// Reports whether the previous index lists the release of one platform of the sidecar version with the same identity,
/// version and protocol.
fn carried_sidecar(
    previous: Option<&Index>,
    sidecar: &RegistrySidecar,
    version: &SidecarVersion,
    platform: &str,
    release: &Release,
) -> bool {
    let Some(previous) = previous else {
        return false;
    };
    let Some(old) = previous
        .sidecars
        .iter()
        .find(|entry| entry.name == sidecar.name)
    else {
        return false;
    };
    if old.repository != sidecar.repository {
        return false;
    }
    let Some(listed) = old
        .versions
        .iter()
        .find(|candidate| candidate.version == version.version)
    else {
        return false;
    };
    listed.protocol == version.protocol && listed.releases.get(platform) == Some(release)
}

/// Reports whether the previous index lists the release of one key of the core version.
fn carried_core(
    previous: Option<&Index>,
    version: &CoreRelease,
    key: &str,
    release: &Release,
) -> bool {
    let Some(old) = previous.and_then(|previous| previous.core.as_ref()) else {
        return false;
    };
    old.versions
        .iter()
        .find(|candidate| candidate.version == version.version)
        .and_then(|listed| listed.releases.get(key))
        == Some(release)
}

/// The GitHub API base that a registry build reads download counts from when SOK_GITHUB_API is not set.
const GITHUB_API_DEFAULT: &str = "https://api.github.com";

/// The most pages of the releases of one repository that a registry build reads.
const MAX_RELEASE_PAGES: u32 = 100;

#[derive(Deserialize)]
struct ReleaseFile {
    #[serde(default)]
    name: String,
    #[serde(default)]
    download_count: u64,
}

#[derive(Deserialize)]
struct ReleaseListed {
    #[serde(default)]
    assets: Vec<ReleaseFile>,
}

/// Returns the installs of a plugin: the sum of the download counts that GitHub reports for the file that each listed version
/// names by its release url, in the releases of the repository of the plugin (docs/spec/registry.md#build).
fn read_installs(plugin: &install::RegistryPlugin) -> Result<u64, String> {
    let (owner, repo) = github_repository(&plugin.repository)?;
    // default: an unset SOK_GITHUB_API selects the GitHub API address.
    let base = std::env::var("SOK_GITHUB_API").unwrap_or_else(|_| GITHUB_API_DEFAULT.to_string());
    let token = std::env::var("GITHUB_TOKEN")
        // default: an unset or empty GITHUB_TOKEN sends the requests without authorization.
        .ok()
        .filter(|token| !token.is_empty());
    let listing = release_downloads(&base, &owner, &repo, token.as_deref())?;
    let mut total: u64 = 0;
    for version in &plugin.versions {
        // default: a split always yields a last segment, so the name is never empty.
        let name = version.release.url.rsplit('/').next().unwrap_or_default();
        // The cause names the read and what it listed, so a reader sees which address answered and with how much.
        let count = listing.counts.get(name).ok_or_else(|| {
            format!(
                "no release of {} holds {name}: {} listed {} releases with {} files",
                plugin.repository,
                listing.address,
                listing.releases,
                listing.counts.len()
            )
        })?;
        total += count;
    }
    Ok(total)
}

/// Returns the owner and the repository of an address of the form https://github.com/<owner>/<repo>.
fn github_repository(address: &str) -> Result<(String, String), String> {
    let invalid = || format!("repository {address} is not https://github.com/<owner>/<repo>");
    let rest = address
        .strip_prefix("https://github.com/")
        .ok_or_else(invalid)?;
    let (owner, repo) = rest.split_once('/').ok_or_else(invalid)?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return Err(invalid());
    }
    Ok((owner.to_string(), repo.to_string()))
}

/// What the releases list of a repository held: the address read without its page query, the number of releases, and the
/// download count of each file.
struct ReleaseListing {
    address: String,
    releases: usize,
    counts: BTreeMap<String, u64>,
}

/// Returns the download count of each file that the releases of a repository hold. It reads the releases list of the GitHub
/// API page by page until a page is empty, and fails on any response that is not a list of releases; each failure names the
/// address that it read.
fn release_downloads(
    base: &str,
    owner: &str,
    repo: &str,
    token: Option<&str>,
) -> Result<ReleaseListing, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();
    let mut listing = ReleaseListing {
        address: format!(
            "{}/repos/{owner}/{repo}/releases",
            base.trim_end_matches('/')
        ),
        releases: 0,
        counts: BTreeMap::new(),
    };
    for page in 1..=MAX_RELEASE_PAGES {
        let address = format!("{}?per_page=100&page={page}", listing.address);
        let mut request = agent
            .get(&address)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "sok");
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let mut response = request
            .call()
            .map_err(|err| format!("{address}: the request failed: {err}"))?;
        let status = response.status().as_u16();
        if status != 200 {
            return Err(format!("{address} answered {status}"));
        }
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|err| format!("{address}: the response could not be read: {err}"))?;
        let releases: Vec<ReleaseListed> = serde_json::from_str(&body).map_err(|err| {
            format!("{address}: the releases response is not a JSON list of releases: {err}")
        })?;
        if releases.is_empty() {
            return Ok(listing);
        }
        listing.releases += releases.len();
        for release in releases {
            for asset in release.assets {
                *listing.counts.entry(asset.name).or_insert(0) += asset.download_count;
            }
        }
    }
    Err(format!(
        "the releases of {} run past {MAX_RELEASE_PAGES} pages",
        listing.address
    ))
}

/// Checks the registry folder, writes index.json, and returns its path, the number of entries, and the numbers of releases read
/// and carried. A None previous index is a first build that reads every release (docs/spec/registry.md#build).
pub fn build_registry(dir: &Path, previous: Option<&Index>) -> Result<Value, String> {
    let mut plugins = read_entries(dir, "plugins", install::validate_registry_plugin, |value| {
        value["id"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "id is required".into())
    })?;
    let sidecars = read_entries(
        dir,
        "sidecars",
        install::validate_registry_sidecar,
        |value| install::sidecar_file_name(value["name"].as_str().ok_or("name is required")?),
    )?;
    let packs = read_entries(dir, "packs", install::validate_registry_pack, |value| {
        value["name"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "name is required".into())
    })?;
    let revoked = read_json_file(dir, "revoked.json")?;
    // Each version records its plugin dependencies in the index, which an entry does not hold. The record is set below, after
    // the index is read: a carried version takes the record of the previous index, and a read version takes the dependencies
    // of its plugin.json. The placeholder only satisfies the index validation.
    for entry in plugins.iter_mut() {
        if let Some(versions) = entry["versions"].as_array_mut() {
            for version in versions {
                version["plugins"] = json!({});
            }
        }
        // maker, categories and updated are set below from the plugin.json of the newest version or the previous index; the
        // placeholders only satisfy the index validation.
        entry["maker"] = json!("placeholder");
        entry["categories"] = json!([]);
        entry["updated"] = json!("1970-01-01");
        // installs is set below from the releases of the repository; the placeholder only satisfies the index validation.
        entry["installs"] = json!(0);
    }
    let mut root = json!({"format": install::REGISTRY_INDEX_FORMAT, "plugins": plugins, "sidecars": sidecars, "packs": packs, "revoked": revoked});
    // A registry without core.json lists no core release.
    if dir.join("core.json").exists() {
        root["core"] = read_json_file(dir, "core.json")?;
    }
    let mut index = install::validate_registry_index(&root)?;
    // File name order differs from the order of @scope names, so the list is sorted again by id and name.
    index.plugins.sort_by(|a, b| a.id.cmp(&b.id));
    index.sidecars.sort_by(|a, b| a.name.cmp(&b.name));
    index.packs.sort_by(|a, b| a.name.cmp(&b.name));
    let (mut read, mut carried) = (0, 0);
    let today = utc_today()?;
    for i in 0..index.plugins.len() {
        let installs = read_installs(&index.plugins[i])
            .map_err(|cause| format!("plugin {}: installs: {cause}", index.plugins[i].id))?;
        index.plugins[i].installs = installs;
    }
    for i in 0..index.plugins.len() {
        // A newest version that the previous index lists keeps the fields of that index; one that is read takes maker and
        // categories from its plugin.json (check_plugin_release) and is dated by this build.
        let newest = newest_version(&index.plugins[i])?.clone();
        let old = previous.and_then(|old| {
            old.plugins
                .iter()
                .find(|entry| entry.id == index.plugins[i].id)
        });
        match old {
            Some(old) if listed_plugin(previous, &index.plugins[i], &newest).is_some() => {
                index.plugins[i].maker = old.maker.clone();
                index.plugins[i].categories = old.categories.clone();
                index.plugins[i].updated = old.updated.clone();
            }
            _ => index.plugins[i].updated = today.clone(),
        }
        for j in 0..index.plugins[i].versions.len() {
            let plugin = index.plugins[i].clone();
            let version = plugin.versions[j].clone();
            let dependencies = match listed_plugin(previous, &plugin, &version) {
                Some(listed) => {
                    carried += 1;
                    listed.plugins.clone()
                }
                None => {
                    read += 1;
                    let (dependencies, fields) = check_plugin_release(
                        &index,
                        &plugin,
                        &version,
                        version.version == newest.version,
                    )?;
                    if let Some((maker, categories)) = fields {
                        index.plugins[i].maker = maker;
                        index.plugins[i].categories = categories;
                    }
                    dependencies
                }
            };
            index.plugins[i].versions[j].plugins = dependencies;
            check_plugin_dependencies(&index, &plugin, &index.plugins[i].versions[j])?;
        }
    }
    for sidecar in &index.sidecars {
        for version in &sidecar.versions {
            for (platform, release) in &version.releases {
                if carried_sidecar(previous, sidecar, version, platform, release) {
                    carried += 1;
                    continue;
                }
                read += 1;
                read_release(
                    &format!("sidecar {} {} {platform}", sidecar.name, version.version),
                    release,
                )?;
            }
        }
    }
    if let Some(core) = index.core.as_mut() {
        core.versions.sort_by(|a, b| a.version.cmp(&b.version));
    }
    let mut cores = 0;
    if let Some(core) = &index.core {
        for version in &core.versions {
            cores += 1;
            for (key, release) in &version.releases {
                if carried_core(previous, version, key, release) {
                    carried += 1;
                    continue;
                }
                read += 1;
                read_release(&format!("core {} {key}", version.version), release)?;
            }
        }
    }
    let mut out = vec![];
    // The structure is written as it is, so the key order is the declaration order and the bytes match the Go implementation.
    print_json(&mut out, &index)?;
    let path = std::path::absolute(dir.join("index.json")).map_err(|error| error.to_string())?;
    replace_file(&path, &out)?;
    Ok(
        json!({"index": path.display().to_string(), "plugins": index.plugins.len(),
        "sidecars": index.sidecars.len(), "packs": index.packs.len(), "core": cores,
        "read": read, "carried": carried}),
    )
}

/// Runs `sok registry build <directory> [--previous <location>]`.
pub(crate) fn run_registry(
    positionals: &[String],
    values: &std::collections::HashMap<String, String>,
    stdout: &mut dyn Write,
) -> Result<(), Error> {
    let action = positionals
        .get(1)
        .ok_or_else(|| Error::Usage("registry action is required".into()))?;
    if action != "build" {
        return Err(Error::Usage(format!("unknown command: registry {action}")));
    }
    let dir = positionals
        .get(2)
        .ok_or_else(|| Error::Usage("directory is required".into()))?;
    if let Some(extra) = positionals.get(3) {
        return Err(Error::Usage(format!("unexpected argument {extra}")));
    }
    let previous = match values.get("previous") {
        Some(location) => Some(read_previous_index(location)?),
        None => None,
    };
    let result = build_registry(Path::new(dir), previous.as_ref())?;
    Ok(print_json(stdout, &result)?)
}

#[cfg(test)]
#[path = "registry_test.rs"]
mod registry_test;
