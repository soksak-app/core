//! The core root and the view import map of the views (docs/spec/plugin-processes.md, rule 4). The application sets both at its
//! start. The core root answers only the requests of a view, with the plugin of its view configuration, and the import map goes
//! into the page of a view; Windows creates no view yet (create_document returns "not implemented on windows"), so the platform
//! stores both for the resource request handler of the WebView2 of a view.

use std::sync::{Mutex, OnceLock, PoisonError};

use super::super::CoreRootResolver;

/// The resolver of the core root. The application sets one at its start, and it stays for the process.
static CORE_ROOT: OnceLock<CoreRootResolver> = OnceLock::new();
/// The view import map of the application.
static VIEW_IMPORT_MAP: Mutex<Option<String>> = Mutex::new(None);

/// Registers the resolver of the core root; a second registration is refused.
pub fn set_core_root(resolve: CoreRootResolver) -> Result<(), String> {
    CORE_ROOT
        .set(resolve)
        .map_err(|_| "the core root resolver is already set".to_string())
}

/// Sets the view import map that the page of each view receives.
pub fn set_view_import_map(map: &str) -> Result<(), String> {
    *VIEW_IMPORT_MAP
        .lock()
        // default: a lock that a panicking thread poisoned still holds the map, which this call replaces; the panic hook records
        // the panic.
        .unwrap_or_else(PoisonError::into_inner) = Some(map.to_string());
    Ok(())
}

#[cfg(test)]
#[path = "document_test.rs"]
mod tests;
