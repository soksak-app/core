//! The one entrance of the observers of the platform code (docs/spec/logging.md#entrances). Windows has no native library, so this
//! entrance stores the registration records of the native entrance of the other systems in the host event log, with their names
//! and fields: `native.observe.registered` for each registration and `native.observe.failed` for one that the system refused.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use serde_json::json;

use crate::event_log::Level;
use crate::event_record::emit_native;

/// The registrations of each source, by its name.
static REGISTRATIONS: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

/// Stores the registration of an observer of source: kind is the mechanism of the system, target what it observes, and mode how its
/// deliveries are recorded (`stored`: the receiver stores an event of its own for each delivery).
pub(super) fn record_registration(source: &str, kind: &str, target: &str, mode: &str) {
    let registrations = {
        // default: a panic while the counts are held changes no count, so the counts stay valid.
        let mut counts = REGISTRATIONS.lock().unwrap_or_else(PoisonError::into_inner);
        let count = counts.entry(source.to_string()).or_default();
        *count += 1;
        *count
    };
    emit_native(
        Level::Info,
        "native.observe.registered",
        json!({"source": source, "kind": kind, "target": target, "mode": mode, "registrations": registrations}),
    );
}

/// Stores a registration of source that the system refused, with the reason.
pub(super) fn record_observe_failure(source: &str, kind: &str, reason: &str) {
    emit_native(
        Level::Error,
        "native.observe.failed",
        json!({"source": source, "kind": kind, "reason": reason}),
    );
}
