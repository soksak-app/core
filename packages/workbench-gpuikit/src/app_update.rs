//! The application update of a window ([application update](../../../docs/spec/installation.md#application-update)): the candidate
//! that the host reads from the registry index, the operation of `core.app.update`, and the value of the status `core.app`.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};
use soksak_sok::install::{Index, InstalledState, parse_version, satisfies};

/// PUBLISHED_RELEASE matches the URL of a file of a published release, `<repository>/releases/download/<tag>/<file>`.
static PUBLISHED_RELEASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(https://[^/]+/[^/]+/[^/]+)/releases/download/([^/]+)/[^/]+$")
        // invariant: a constant pattern, which the tests of this module compile.
        .expect("the release pattern")
});

/// release_page returns the page of a published release for the URL of its file, and None for any other URL, which names no page.
pub fn release_page(url: &str) -> Option<String> {
    PUBLISHED_RELEASE
        .captures(url)
        .map(|found| format!("{}/releases/tag/{}", &found[1], &found[2]))
}

/// Candidate is the read of the host call `appUpdateState`: the version of the running core and the candidate with the URL of its
/// release, or None when no update is available.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub version: String,
    pub available: Option<(String, String)>,
}

impl Candidate {
    /// read reads the answer of `appUpdateState`, `{version, available: {version, release: {url}} | null}`, and refuses another form.
    pub fn read(answer: &Value) -> Result<Self, String> {
        let refused =
            || format!("appUpdateState answered {answer}, which is no application update state");
        let version = answer["version"].as_str().ok_or_else(refused)?.to_string();
        let available = match &answer["available"] {
            Value::Null => None,
            available => Some((
                available["version"]
                    .as_str()
                    .ok_or_else(refused)?
                    .to_string(),
                available["release"]["url"]
                    .as_str()
                    .ok_or_else(refused)?
                    .to_string(),
            )),
        };
        Ok(Self { version, available })
    }
}

/// Plugins is the part of the answer of the host call `pluginsState` that judges the plugins against a candidate: the checked index,
/// None when no registry is set or the index could not be read, and the installed plugins.
#[derive(Clone, Debug)]
pub struct Plugins {
    pub index: Option<Index>,
    pub installed: InstalledState,
}

impl Plugins {
    /// read reads the answer of `pluginsState`, whose `index` is null without a registry, `{error}` for an index that could not be
    /// read, or the checked index, and refuses another form.
    pub fn read(answer: &Value) -> Result<Self, String> {
        let installed = serde_json::from_value(answer["installed"].clone())
            .map_err(|error| format!("pluginsState answered no installed state: {error}"))?;
        let index = match &answer["index"] {
            Value::Null => None,
            index if index.get("error").is_some() => None,
            index => Some(
                serde_json::from_value(index.clone())
                    .map_err(|error| format!("pluginsState answered no index: {error}"))?,
            ),
        };
        Ok(Self { index, installed })
    }
}

/// Operation is the step of `core.app.update`: `staging`, `applying` or `failed`, with the version and the error of a failed step.
#[derive(Clone, Debug, PartialEq)]
pub struct Operation {
    pub state: &'static str,
    pub version: String,
    pub error: Option<String>,
}

/// AppUpdates is the application update of a window: the last read of the candidate, the installed plugins that do not take the
/// candidate, the error of the last read, and the operation of `core.app.update`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppUpdates {
    pub candidate: Option<Candidate>,
    pub incompatible: Vec<Value>,
    pub failure: Option<String>,
    pub operation: Option<Operation>,
}

impl AppUpdates {
    /// take takes the read of the candidate and of the plugins that judge it: a failed read, or plugins that cannot be judged, is the
    /// error of the status, and a failed read leaves no candidate. It returns whether the read changed what the window holds.
    pub fn take(&mut self, read: Result<(Candidate, Option<Plugins>), String>) -> bool {
        let held = self.clone();
        let judged = read.map(|(candidate, plugins)| {
            let judged = match (&candidate.available, plugins) {
                (Some((version, _)), Some(plugins)) => incompatible(&plugins, version),
                _ => Ok(Vec::new()),
            };
            (candidate, judged)
        });
        (self.candidate, self.incompatible, self.failure) = match judged {
            Ok((candidate, Ok(incompatible))) => (Some(candidate), incompatible, None),
            Ok((candidate, Err(error))) => (Some(candidate), Vec::new(), Some(error)),
            Err(error) => (None, Vec::new(), Some(error)),
        };
        *self != held
    }

    /// step takes the end of a step of `core.app.update`: the state of the next step, or the error of the failed step, which the
    /// operation keeps as `failed` and step returns.
    pub fn step(&mut self, ended: Result<&'static str, String>) -> Result<(), String> {
        let Some(operation) = self.operation.as_mut() else {
            return Err("a step of core.app.update ended without its operation".to_string());
        };
        match ended {
            Ok(state) => {
                operation.state = state;
                Ok(())
            }
            Err(error) => {
                operation.state = "failed";
                operation.error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// available returns the version of the candidate and the URL of its release, and refuses an update without a candidate.
    pub fn available(&self) -> Result<(String, String), String> {
        self.candidate
            .as_ref()
            .and_then(|candidate| candidate.available.clone())
            .ok_or_else(|| "no application update is available".to_string())
    }

    /// release returns the release page of the candidate, and refuses a candidate without one.
    pub fn release(&self) -> Result<String, String> {
        let (_, url) = self.available()?;
        release_page(&url).ok_or_else(|| "the application update has no release page".to_string())
    }

    /// status returns the value of the status `core.app`.
    pub fn status(&self) -> Value {
        let operation = self.operation.as_ref().map(|operation| {
            json!({"state": operation.state, "version": operation.version, "error": operation.error})
        });
        let mut status = json!({
            "version": self.candidate.as_ref().map(|candidate| candidate.version.clone()),
            "available": null,
            "operation": operation,
            "error": self.failure,
            "incompatible": self.incompatible,
        });
        if let Some((version, url)) = self
            .candidate
            .as_ref()
            .and_then(|candidate| candidate.available.as_ref())
        {
            status["available"] = json!({"version": version, "release": release_page(url)});
        }
        status
    }
}

/// incompatible returns the installed plugins whose installed version has a range that does not contain the candidate, by id, each
/// with the newest version of the plugin that is not revoked and whose range contains the candidate, or null. A plugin whose installed
/// version the index does not list is not judged, and none is judged without an index.
fn incompatible(plugins: &Plugins, candidate: &str) -> Result<Vec<Value>, String> {
    let (Some(index), installed) = (&plugins.index, &plugins.installed) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in &index.plugins {
        let Some(record) = installed.plugins.get(&entry.id) else {
            continue;
        };
        let Some(listed) = entry
            .versions
            .iter()
            .find(|item| item.version == record.version)
        else {
            continue;
        };
        if satisfies(candidate, &listed.engines.soksak) {
            continue;
        }
        let mut compatible: Option<&str> = None;
        for item in &entry.versions {
            let revoked = index
                .revoked
                .plugins
                .iter()
                .any(|revoked| revoked.id == entry.id && revoked.version == item.version);
            if revoked || !satisfies(candidate, &item.engines.soksak) {
                continue;
            }
            if match compatible {
                None => true,
                Some(selected) => parse_version(&item.version)? > parse_version(selected)?,
            } {
                compatible = Some(&item.version);
            }
        }
        found.push(json!({
            "id": entry.id,
            "installed": record.version,
            "range": listed.engines.soksak,
            "compatible": compatible,
        }));
    }
    found.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    Ok(found)
}
