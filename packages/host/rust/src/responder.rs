//! The first responder that the workbench of a window receives as the window event window-responder (docs/spec/exposure.md#keyboard-focus).

use std::sync::{Mutex, PoisonError};

/// Reads the first responder and emits it when it differs from the last emitted one. force is the ready of a workbench, which
/// has received none: it emits the current responder. Without force, a workbench that is not ready receives nothing, because
/// its ready sends the current responder. A read that fails is no error when closed reports that the window closed, because the
/// close removed the workbench. The lock of sent orders the reads and emits.
pub fn send_changed_responder(
    sent: &Mutex<Option<serde_json::Value>>,
    force: bool,
    workbench_ready: impl FnOnce() -> bool,
    read: impl FnOnce() -> Result<serde_json::Value, String>,
    emit: impl FnOnce(serde_json::Value) -> Result<(), String>,
    closed: impl FnOnce(&str) -> bool,
) -> Result<(), String> {
    let mut sent = sent
        .lock()
        // default: a lock that a panicking thread poisoned still holds the last sent responder, which this send replaces;
        // the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner);
    if force {
        *sent = None;
    } else if !workbench_ready() {
        return Ok(());
    }
    let responder = match read() {
        Ok(responder) => responder,
        // silent: the close removed the workbench of the window, so no workbench receives the responder.
        Err(error) if closed(&error) => return Ok(()),
        Err(error) => return Err(error),
    };
    if sent.as_ref() == Some(&responder) {
        return Ok(());
    }
    *sent = Some(responder.clone());
    emit(responder)
}

/// The first responder of a window `{owner, surface, document}` that the host keeps from the change events of the responder, so
/// the route of a key reads it without the state of the window (docs/spec/exposure.md#methods). It always has a value: the host
/// sets it from the initial responder when it creates the window.
pub struct ResponderOwner(Mutex<serde_json::Value>);

impl ResponderOwner {
    /// The owner of a new window. A new window holds no surface host and no document, so its first responder is the main web
    /// view in a window with a main page and the content of the window in a window without one.
    pub fn starting(main_page: bool) -> Self {
        let owner = if main_page { "workbench" } else { "native" };
        Self(Mutex::new(
            serde_json::json!({"owner": owner, "surface": null, "document": null}),
        ))
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, serde_json::Value> {
        // default: a lock that a panicking thread poisoned still holds the last read responder, which each update replaces; the
        // panic hook records the panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the responder and keeps it, and returns the read. The lock orders the reads, so a later change is never replaced by
    /// an earlier read. A read that fails keeps the earlier responder.
    pub fn update(
        &self,
        read: impl FnOnce() -> Result<serde_json::Value, String>,
    ) -> Result<serde_json::Value, String> {
        let mut kept = self.kept();
        let responder = read()?;
        *kept = responder.clone();
        Ok(responder)
    }

    /// The kept responder.
    pub fn current(&self) -> serde_json::Value {
        self.kept().clone()
    }
}

/// The records of a window that WindowData::default builds, outside the creation of a window, hold the owner of a window
/// without a main page.
impl Default for ResponderOwner {
    fn default() -> Self {
        Self::starting(false)
    }
}

#[cfg(test)]
#[path = "responder_test.rs"]
mod responder_test;
