//! The diagnostic settings of the window ([logging policy](../../../docs/spec/logging.md#policy),
//! [diagnostic switch](../../../docs/spec/settings.md#diagnostic-switch)): the window puts `diagnostics.log` and
//! `diagnostics.performance` in force through the host calls `log {action: "policy", classes}` and `performance {action}` when it
//! has read the stored settings and at each later change of either setting, and reports `core.diagnostics`, which is true while the
//! trace is on and every class of the log policy is at `trace`.

use serde_json::{Map, Value, json};
use soksak_host::log_policy::LogPolicy;

use crate::shell::Model;

/// Diagnostics is what the window told the host of the diagnostic settings: None before the window read the stored settings, and
/// else the policy and the switch of the trace that the host was told last, each None until it is told or after the host refused it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostics {
    told: Option<Told>,
}

/// Told holds the request of each diagnostic setting that the host was told last.
#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    policy: Option<Value>,
    trace: Option<Value>,
}

impl Model {
    /// settings_read records that the window read the stored settings, from which it tells the host the diagnostic settings.
    pub fn settings_read(&mut self) {
        self.diagnostics.told.get_or_insert_with(Told::default);
    }

    /// diagnostics_told keeps the requests of the diagnostic settings that the window applies and returns those that the host has
    /// not been told: the log policy of `diagnostics.log`, in which a class that the setting does not name takes the default
    /// policy, and the action of the trace of `diagnostics.performance`. It returns none before the window read the stored settings.
    pub fn diagnostics_told(&mut self) -> Vec<(&'static str, Value)> {
        let policy = json!({"action": "policy", "classes": self.log_classes()});
        let on = self.applied("diagnostics.performance").0 == Value::Bool(true);
        let trace = json!({"action": if on { "on" } else { "off" }});
        let Some(told) = self.diagnostics.told.as_mut() else {
            return Vec::new();
        };
        let mut tell = Vec::new();
        if told.policy.as_ref() != Some(&policy) {
            told.policy = Some(policy.clone());
            tell.push(("log", policy));
        }
        if told.trace.as_ref() != Some(&trace) {
            told.trace = Some(trace.clone());
            tell.push(("performance", trace));
        }
        tell
    }

    /// diagnostics_refused shows the error of a host call of the diagnostic settings that the host refused, and forgets what the
    /// host was told of it, so that the next change tells it again.
    pub fn diagnostics_refused(&mut self, call: &str, error: String) {
        if let Some(told) = self.diagnostics.told.as_mut() {
            match call {
                "log" => told.policy = None,
                _ => told.trace = None,
            }
        }
        self.fail("diagnostics", format!("{call}: {error}"));
    }

    /// log_classes returns the level of every class of the log policy: the level that `diagnostics.log` names, or else the level of
    /// the default policy.
    fn log_classes(&self) -> Map<String, Value> {
        let setting = self.applied("diagnostics.log").0;
        LogPolicy::default()
            .classes()
            .into_iter()
            .map(|(class, level)| {
                // default: a class that the setting does not name keeps its default level.
                let level = setting.get(&class).cloned().unwrap_or(level);
                (class, level)
            })
            .collect()
    }
}
