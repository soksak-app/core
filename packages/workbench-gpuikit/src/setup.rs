//! The setup parts of the agents of the machine in a window, the status `core.setup` and the commands `core.setup.check`,
//! `core.setup.install` and `core.setup.change` ([agents](../../../docs/spec/settings.md#agents)), as the page has them in
//! `setup-parts.js` and the mygo workbench in `setup_parts.go`. The host reads, installs and changes the parts; the window keeps the
//! parts of the last answer and the kinds of the operation that runs.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{
    components_setup::{SetupPart, setup_status},
    shell::Model,
};

/// KINDS are the kinds of parts that the application installs on request.
pub const KINDS: [&str; 2] = ["skill", "mcp"];

/// PLACE is the place of the errors of the setup parts, so the application log receives `error: setup: <text>`.
pub const PLACE: &str = "setup";

/// RUNNING is the error of an operation that starts while another runs; the host runs one setup operation at a time.
pub const RUNNING: &str = "another setup operation is running";

/// Setup is the setup state of a window: the parts of the last read or operation, the kinds of the operation that runs, and the
/// number of the last read or operation that started, so a read that ends after a later one started does not replace its parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    pub parts: Vec<Value>,
    pub running: Option<Vec<String>>,
    last: u64,
    /// inline holds the missing-part line (`<part name>` followed by the absent label) of each absent part by its place `setup:<part>:<file>`, which the error display draws
    /// in its inline form and records once, when it appears ([agents](../../../docs/spec/settings.md#agents)).
    pub inline: BTreeMap<String, String>,
}

/// Call is a host call of a setup command: the name of the host call, its argument, and the number of its order among the reads
/// and operations of the window.
#[derive(Debug)]
pub struct Call {
    pub name: &'static str,
    pub argument: Value,
    pub order: u64,
    /// operation is whether the call is an install or a change, which holds `running` until it answers.
    pub operation: bool,
}

impl Setup {
    /// status returns the value of `core.setup`: the parts and the kinds of the operation that runs, null while none runs.
    pub fn status(&self) -> Value {
        json!({"parts": self.parts, "running": self.running})
    }

    /// warnings returns the number of the parts that are not ok, the count of the badge of the agents page in the settings menu
    /// ([menu](../../../docs/spec/settings.md#menu)).
    pub fn warnings(&self) -> usize {
        self.parts.iter().filter(|part| part["state"] != "ok").count()
    }

    /// shown_parts returns the parts of the last answer as the SetupStatus component reads them: each part an object with the texts
    /// part, file and state, the text reason and error of a part that has one and the boolean enabled of the path part. A part of
    /// another form is refused with an error that names it.
    pub fn shown_parts(&self) -> Result<Vec<SetupPart>, String> {
        self.parts
            .iter()
            .map(|part| {
                let required = |name: &str| {
                    part[name]
                        .as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("setupState: the part {part} has no text {name}"))
                };
                Ok(SetupPart {
                    part: required("part")?,
                    file: required("file")?,
                    state: required("state")?,
                    // default: a part that is not missing has no reason.
                    reason: part["reason"].as_str().unwrap_or_default().to_string(),
                    enabled: part["enabled"].as_bool(),
                    // default: a part that did not fail has no error text.
                    error: part["error"].as_str().unwrap_or_default().to_string(),
                })
            })
            .collect()
    }

    /// read starts a read of the parts through `setupState`.
    pub fn read(&mut self) -> Call {
        self.last += 1;
        Call {
            name: "setupState",
            argument: Value::Null,
            order: self.last,
            operation: false,
        }
    }

    /// operation starts the install or the change of command with params, whose params `check` accepted, or answers RUNNING while
    /// another operation runs.
    pub fn operation(&mut self, command: &str, params: &Value) -> Result<Call, String> {
        if self.running.is_some() {
            return Err(RUNNING.to_string());
        }
        let (name, argument, kinds) = match command {
            "core.setup.install" => {
                let kinds = install_kinds(&params["parts"])?;
                ("setupInstall", json!({"parts": kinds}), kinds)
            }
            // The host checks the part and the desired state of a change and refuses another part
            // ([agents](../../../docs/spec/settings.md#agents)).
            _ => (
                "setupChange",
                json!({"part": params["part"], "enabled": params["enabled"]}),
                // default: a change of no text part names no running kind, and the host refuses it.
                vec![params["part"].as_str().unwrap_or_default().to_string()],
            ),
        };
        self.running = Some(kinds);
        self.last += 1;
        Ok(Call {
            name,
            argument,
            order: self.last,
            operation: true,
        })
    }

    /// answered keeps the parts of the answer of call when no later read or operation started, ends the operation of call, and
    /// returns the answer, or the error of the host or of an answer without a list of parts.
    pub fn answered(
        &mut self,
        call: &Call,
        answer: Result<Value, String>,
    ) -> Result<Value, String> {
        if call.operation {
            self.running = None;
        }
        let answer = answer.and_then(|value| match value["parts"].as_array() {
            Some(parts) => Ok((parts.clone(), value)),
            None => Err("the host answered no setup parts".to_string()),
        });
        let (parts, value) = answer?;
        if call.order == self.last {
            self.parts = parts;
        }
        Ok(value)
    }
}

/// install_kinds returns the kinds of value, the parameter parts of `core.setup.install`, when it is a non-empty list of KINDS without
/// repetition, and the refusal of invalid params otherwise.
pub fn install_kinds(value: &Value) -> Result<Vec<String>, String> {
    let mut kinds: Vec<String> = Vec::new();
    let valid = value.as_array().is_some_and(|list| {
        !list.is_empty()
            && list.iter().all(|item| match item.as_str() {
                Some(kind) if KINDS.contains(&kind) && !kinds.iter().any(|seen| seen == kind) => {
                    kinds.push(kind.to_string());
                    true
                }
                _ => false,
            })
    });
    if valid {
        Ok(kinds)
    } else {
        Err(format!(
            "parts must be a non-empty list of skill and mcp without repetition: {value}"
        ))
    }
}

impl Model {
    /// show_part_errors shows the error lines of the setup parts of the last answer at the place `setup:<part>:<file>` of each: the
    /// error of a part in state error through the error display path, and the missing-part line (`<part name>` followed by the absent label) of an absent part in the inline
    /// form, whose record the application log receives once, when it appears, with no toast; a part without such a line withdraws the
    /// line of its place ([agents](../../../docs/spec/settings.md#agents)).
    pub fn show_part_errors(&mut self) {
        // silent: the agents page shows the error of parts of another form in place of their rows.
        let Ok(state) = self
            .setup
            .shown_parts()
            .and_then(|parts| setup_status(&parts))
        else {
            return;
        };
        let mut failed: Vec<(String, String)> = Vec::new();
        let mut inline = BTreeMap::new();
        for row in &state.rows {
            match (&row.error, row.absent) {
                (Some(error), _) => failed.push((row.key.clone(), error.clone())),
                (None, true) => {
                    inline.insert(row.key.clone(), format!("{} 없음", row.name));
                }
                (None, false) => {}
            }
        }
        self.withdraw(|failure| {
            failure.place.starts_with("setup:")
                && !failed
                    .iter()
                    .any(|(place, text)| *place == failure.place && *text == failure.text)
        });
        for (place, text) in failed {
            if !self
                .failures
                .iter()
                .any(|failure| failure.place == place && failure.text == text)
            {
                self.fail(&place, text);
            }
        }
        for (place, text) in &inline {
            if self.setup.inline.get(place) != Some(text) {
                self.record_error(place, text);
            }
        }
        self.setup.inline = inline;
    }
}
