//! The records of the Windows platform. Windows has no native library, so the platform code of the host is the native layer of
//! Windows (docs/spec/logging.md#writers): it stores a failure or a note as the event `native.record.<level>` with `where` and
//! `text`, as the native library of macOS and Linux stores them (sp_log_error and sp_log_info), so the event log holds them with
//! the same name on every system.

use serde_json::json;

use crate::event_log::Level;
use crate::event_record::emit_native;

/// Stores a failure of the platform as `native.record.error` of place.
pub(super) fn log_error(place: &str, text: impl std::fmt::Display) {
    emit_native(
        Level::Error,
        "native.record.error",
        json!({"where": place, "text": text.to_string()}),
    );
}

/// Stores a note of the platform as `native.record.info` of place.
pub(super) fn log_info(place: &str, text: impl std::fmt::Display) {
    emit_native(
        Level::Info,
        "native.record.info",
        json!({"where": place, "text": text.to_string()}),
    );
}

#[cfg(test)]
#[path = "application_log_test.rs"]
mod tests;
