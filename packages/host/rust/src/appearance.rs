//! The application appearance (docs/spec/hosts.md#application-appearance): the mode of the system appearance, which the page reads
//! with the call appearance, and the event appearance of each change.

use serde::Serialize;
use serde_json::{Value, json};

use crate::platform;

/// The function that each change of the dark flag of the application appearance calls.
pub type Changed = Box<dyn Fn(bool)>;

/// The answer of the call appearance and the payload of the event appearance: the mode, dark or light.
#[derive(Debug, Serialize, PartialEq)]
pub struct Reply {
    pub mode: &'static str,
}

/// Returns the reply of the dark flag.
pub fn reply(dark: bool) -> Reply {
    Reply {
        mode: if dark { "dark" } else { "light" },
    }
}

/// Answers the mode of the application appearance. The read is valid on the main thread only, so the caller runs it there. A host whose
/// application has not started refuses the call, as the Go host does, because the read needs the started application.
pub fn current() -> Result<Reply, String> {
    if !crate::framework::started() {
        return Err("appearance: the application is not started".into());
    }
    let dark = platform::current()
        .and_then(|platform| platform.application_appearance_dark())
        .map_err(|error| format!("appearance: {error}"))?;
    Ok(reply(dark))
}

/// Starts the one observer of the application appearance through watch_appearance, and emits each change as the event
/// `appearance` with `{mode}` through emit. The observer reports a change only, so the start emits nothing.
pub fn start(
    watch_appearance: impl FnOnce(Changed) -> Result<(), String>,
    emit: impl Fn(&str, Value) + 'static,
) -> Result<(), String> {
    watch_appearance(Box::new(move |dark| emit("appearance", json!(reply(dark)))))
}
