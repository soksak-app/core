//! The controls of the settings tab as the page model lists them ([status](../../../docs/spec/settings.md#status)): each component
//! of a page states the controls that it shows from its own fields, and the status walks the controls of the page in document order.
//! The drawing names its elements from the same controls, so the tab reports the same controls in front and behind another tab, and
//! no drawn element is read.

use std::collections::HashMap;

use gpui_kit::SharedString;
use serde_json::{Value, json};

/// Command is a declared command and its params, which a control runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub name: SharedString,
    pub params: Value,
}

impl Command {
    /// new returns the command name with params.
    pub fn new(name: impl Into<SharedString>, params: Value) -> Self {
        Self {
            name: name.into(),
            params,
        }
    }
}

/// Gesture is a way a person acts on a part that runs a declared command: a press, a double press or a drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Press,
    DoublePress,
    Drag,
}

impl Gesture {
    /// name returns the name of the gesture in the components spec, the behavior that declares it.
    pub fn name(self) -> &'static str {
        match self {
            Gesture::Press => "press",
            Gesture::DoublePress => "doublePress",
            Gesture::Drag => "drag",
        }
    }
}

/// Gestures is the commands of a part as a list of named gestures, one command for each gesture that the part declares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gestures(Vec<(Gesture, Command)>);

impl Gestures {
    /// on returns the gestures with command for gesture, in place of the command that gesture had.
    pub fn on(mut self, gesture: Gesture, command: Command) -> Self {
        self.0.retain(|(held, _)| *held != gesture);
        self.0.push((gesture, command));
        self
    }

    /// get returns the command of gesture, or None while the part has none.
    pub fn get(&self, gesture: Gesture) -> Option<&Command> {
        self.0
            .iter()
            .find(|(held, _)| *held == gesture)
            .map(|(_, command)| command)
    }

    /// press returns the command of the press, which the control of the part reports.
    pub fn press(&self) -> Option<&Command> {
        self.get(Gesture::Press)
    }
}

/// Control is a control that a component of a settings page shows: the element name, its label, the command that it runs, whether
/// it is disabled or primary, and the value and the options that it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub name: SharedString,
    pub label: SharedString,
    pub command: Option<Command>,
    pub disabled: bool,
    pub primary: bool,
    pub value: Value,
    pub options: Value,
}

impl Control {
    /// new returns the enabled control of the element name name with label, which runs no command and shows no value.
    pub fn new(name: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            command: None,
            disabled: false,
            primary: false,
            value: Value::Null,
            options: Value::Null,
        }
    }

    /// command makes the control run command.
    pub fn command(mut self, command: Command) -> Self {
        self.command = Some(command);
        self
    }

    /// disabled marks the control disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// primary marks the control the primary action of its place.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// value makes the control show value.
    pub fn value(mut self, value: Value) -> Self {
        self.value = value;
        self
    }

    /// options makes the control offer options.
    pub fn options(mut self, options: Value) -> Self {
        self.options = options;
        self
    }

    /// key returns the setting that the control names: the key or the set of its command params, or null.
    fn key(&self) -> Value {
        self.command
            .as_ref()
            .and_then(|command| {
                command
                    .params
                    .get("key")
                    .or_else(|| command.params.get("set"))
            })
            .filter(|key| key.is_string())
            .cloned()
            // default: a command without a key or a set names no setting.
            .unwrap_or(Value::Null)
    }
}

/// status returns the controls of a page in document order as the status `controls` reports them, each with the index of its name
/// among the controls of that name before it.
pub fn status(controls: &[Control]) -> Vec<Value> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    controls
        .iter()
        .map(|control| {
            let index = seen.entry(control.name.as_ref()).or_insert(0);
            let at = *index;
            *index += 1;
            let command = control.command.as_ref().map_or(
                Value::Null,
                |command| json!({"name": command.name.to_string(), "params": command.params}),
            );
            json!({
                "name": control.name.to_string(),
                "index": at,
                "key": control.key(),
                "label": control.label.to_string(),
                "command": command,
                "value": control.value,
                "disabled": control.disabled,
                "primary": control.primary,
                "options": control.options,
            })
        })
        .collect()
}
