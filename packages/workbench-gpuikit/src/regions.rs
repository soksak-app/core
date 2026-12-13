//! The regions of the workbench on gpuikit ([regions](../../../docs/spec/spec-renderer.md#regions-of-the-workbench), F2190): a region is a
//! surface spec of core, drawn by the renderer of the spec surfaces and placed by the layout engine, whose state the workbench gives and
//! whose events run commands of core. Its elements are elements of core.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;

use crate::{
    accounts::{CLAUDE_ALIASES, Declared, NewFields, account_id_line, instant_text, usage_line},
    spec_surface::SpecSurface,
};

/// REGION_SPECS are the region trees of docs/spec/regions by their names.
const REGION_SPECS: [(&str, &str); 1] = [(
    "settings-accounts",
    include_str!("../../../docs/spec/regions/settings-accounts.json"),
)];

/// Region is a mounted region: its surface, the JSON of its last state with its revision, and the problems of its tree that a report
/// named.
struct Region {
    surface: SpecSurface,
    state: Value,
    revision: u64,
    reported: BTreeSet<String>,
}

/// Regions holds the mounted regions of a window by their ids.
#[derive(Default)]
pub struct Regions(BTreeMap<String, Region>);

impl Regions {
    /// give mounts the region tree name under id on its first call and gives it state; the typed texts of its fields stay over a new
    /// state. It returns the problems of its tree that no earlier call returned.
    pub fn give(&mut self, id: &str, name: &str, state: Value) -> Result<Vec<String>, String> {
        if !self.0.contains_key(id) {
            let (_, spec) = REGION_SPECS
                .iter()
                .find(|(declared, _)| *declared == name)
                .ok_or_else(|| format!("region {name} is not declared"))?;
            let region = Region {
                surface: SpecSurface::new("core", id, spec, DEFAULT_UI_CAPS)?,
                state: Value::Null,
                revision: 0,
                reported: BTreeSet::new(),
            };
            self.0.insert(id.to_string(), region);
        }
        let Some(region) = self.0.get_mut(id) else {
            return Err(format!("region {id} is not mounted"));
        };
        if region.state != state {
            let refused = std::rc::Rc::new(std::cell::RefCell::new(None));
            let answer = refused.clone();
            region.surface.offer(
                "ui.state",
                json!({"surface": id, "revision": region.revision + 1, "state": state, "lists": {}}),
                Box::new(move |reply| *answer.borrow_mut() = reply.err()),
            );
            region.surface.frame();
            if let Some(error) = refused.borrow_mut().take() {
                return Err(error);
            }
            region.state = state;
            region.revision += 1;
        }
        region.surface.tree();
        let mut problems = region.surface.problems();
        problems.retain(|problem| region.reported.insert(problem.clone()));
        Ok(problems)
    }

    /// holds returns whether id is a mounted region.
    pub fn holds(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }

    /// surface_mut returns the surface of the mounted region id.
    pub fn surface_mut(&mut self, id: &str) -> Option<&mut SpecSurface> {
        self.0.get_mut(id).map(|region| &mut region.surface)
    }
}

/// accounts_region returns the id of the region settings-accounts of plugin.
pub fn accounts_region(plugin: &str) -> String {
    format!("region:settings-accounts:{plugin}")
}

/// account_region_state returns the state of the region settings-accounts for accounts, the accounts of plugin as core.accounts lists
/// them, its declaration declared and fields, the draft of the new account row, whose instants are written in zone. The shared cases
/// docs/spec/cases/account-region-state.json give the same state on every workbench
/// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
pub fn account_region_state(
    plugin: &str,
    accounts: &[Value],
    declared: &Declared,
    fields: &NewFields,
    zone: &jiff::tz::TimeZone,
) -> Value {
    let rows: Vec<Value> = accounts
        .iter()
        .map(|account| {
            // default: account records passed the record check, which requires a text kind.
            let kind = account["kind"].as_str().unwrap_or_default();
            let provider = declared.provider(kind);
            let until = account["until"]
                .as_str()
                .filter(|_| account["login"] == true)
                .map(|until| instant_text(until, zone));
            // default: account records passed the record check, which requires a text id.
            let id = account["id"].as_str().unwrap_or_default();
            let usage: Vec<Value> = account["usage"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, usage)| {
                    json!({"key": format!("{id}:usage:{}", index + 1), "text": usage_line(usage, zone)})
                })
                .collect();
            json!({
                "plugin": plugin, "id": account["id"], "kind": kind, "kindLabel": declared.label(kind),
                "state": account_state(account, provider.is_some()), "until": until, "source": account["source"],
                "error": account["error"], "usage": usage,
                "provider": provider.map(|provider| provider.interface.as_str()),
                "models": provider.map_or_else(Vec::new, |provider| model_lines(plugin, account, &provider.interface)),
            })
        })
        .collect();
    // default: the new account row selects the first declared kind until the person chooses one (docs/spec/settings.md#plugins).
    let kind = fields
        .kind
        .as_deref()
        .unwrap_or_else(|| declared.kinds[0].0.as_str());
    let kinds: Vec<Value> = declared
        .kinds
        .iter()
        .map(|(value, label)| (value, label))
        .chain(
            declared
                .providers
                .iter()
                .map(|provider| (&provider.id, &provider.label)),
        )
        .map(|(value, label)| json!({"value": value, "text": label}))
        .collect();
    let error = account_id_line(&fields.id, accounts);
    json!({
        "plugin": plugin, "accounts": rows,
        "fresh": {
            "id": fields.id, "kind": kind, "provider": declared.provider(kind).is_some(),
            "blocked": fields.id.is_empty() || error.is_some(), "error": error, "kinds": kinds,
        },
    })
}

/// account_state returns the state word of account: the key of an account of a provider, else its login
/// ([accounts](../../../docs/spec/plugins.md#accounts)).
fn account_state(account: &Value, provided: bool) -> &'static str {
    match (provided, account["login"].as_bool()) {
        (true, _) if account["key"] == "set" => "key",
        (true, _) => "no-key",
        _ if account["running"] == true => "running",
        (_, None) => "unknown",
        (_, Some(true)) => "in",
        (_, Some(false)) => "out",
    }
}

/// model_lines returns the lines of the model mapping of account: each row, and its error as a line of its own after it.
fn model_lines(plugin: &str, account: &Value, interface: &str) -> Vec<Value> {
    // default: account records passed the record check, which requires a text id.
    let id = account["id"].as_str().unwrap_or_default();
    let mut lines = Vec::new();
    for (index, model) in account["models"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let (row, key) = (index + 1, format!("{id}:{}", index + 1));
        // default: a row of a mapping passed the record check, which requires a text alias.
        let mut alias = model["alias"].as_str().unwrap_or_default();
        let mut options: Vec<Value> = Vec::new();
        if interface == "claude" {
            // A row of a claude provider without an alias shows the first alias, and an alias that is not one of the declared four is
            // an option of its own, so its error line names it.
            if alias.is_empty() {
                alias = CLAUDE_ALIASES[0];
            }
            let own = Some(alias).filter(|alias| !CLAUDE_ALIASES.contains(alias));
            options = CLAUDE_ALIASES
                .into_iter()
                .chain(own)
                .map(|value| json!({"value": value, "text": value}))
                .collect();
        }
        lines.push(json!({
            "line": "model", "key": key, "plugin": plugin, "id": id, "row": row, "interface": interface, "alias": alias,
            "options": options, "model": model["model"],
        }));
        if !model["error"].is_null() {
            lines.push(
                json!({"line": "error", "key": format!("{key}:error"), "error": model["error"]}),
            );
        }
    }
    lines
}
