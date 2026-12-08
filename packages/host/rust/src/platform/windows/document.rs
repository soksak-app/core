//! The core root and the view import map of the views (docs/spec/plugin-processes.md, rule 4), and the addresses of the web views
//! of the regions and the views (docs/spec/native-host.md#application-addresses). The application sets the core root and the map at
//! its start. The core root answers only the requests of a view, with the plugin of its view configuration, and the import map goes
//! into the page of a view; Windows creates no view yet (create_document returns "not implemented on windows"), so the platform
//! stores both for the resource request handler of the WebView2 of a view.
//!
//! WebView2 refuses a cross-origin request of a scheme other than http and https, so a web view takes each address
//! soksak://<owner>/<path> that the host names at http://soksak.<owner>.localhost/<path>, which keeps one origin for each owner on a
//! loopback name.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use super::super::CoreRootResolver;

/// The resolver of the core root. The application sets one at its start, and it stays for the process.
static CORE_ROOT: OnceLock<CoreRootResolver> = OnceLock::new();
/// The view import map of the application, with each specifier at the address that a web view takes for it.
static VIEW_IMPORT_MAP: Mutex<Option<String>> = Mutex::new(None);

/// The scheme of the addresses that the host names.
const SOKSAK_SCHEME: &str = "soksak://";
/// The scheme, the start and the end of the host at which a web view takes them.
const LOCAL_HOST_SCHEME: &str = "http://";
const LOCAL_HOST_START: &str = "soksak.";
const LOCAL_HOST_END: &str = ".localhost";

/// Registers the resolver of the core root; a second registration is refused.
pub fn set_core_root(resolve: CoreRootResolver) -> Result<(), String> {
    CORE_ROOT
        .set(resolve)
        .map_err(|_| "the core root resolver is already set".to_string())
}

/// The form of the view import map: a JSON object whose imports map each specifier to an address.
#[derive(serde::Deserialize, serde::Serialize)]
struct ImportMap {
    imports: BTreeMap<String, String>,
}

/// Sets the view import map that the page of each view receives, with each specifier at the address that a web view takes for it.
pub fn set_view_import_map(map: &str) -> Result<(), String> {
    let refused = || "the view import map is not a JSON object of string imports".to_string();
    let mut read: ImportMap = serde_json::from_str(map).map_err(|_| refused())?;
    for address in read.imports.values_mut() {
        *address = web_address(address);
    }
    let given = serde_json::to_string(&read).map_err(|err| err.to_string())?;
    *VIEW_IMPORT_MAP
        .lock()
        // default: a lock that a panicking thread poisoned still holds the map, which this call replaces; the panic hook records
        // the panic.
        .unwrap_or_else(PoisonError::into_inner) = Some(given);
    Ok(())
}

/// The address that a web view takes for address: http://soksak.<owner>.localhost/<path> for soksak://<owner>/<path>, with its
/// path, its query and its fragment unchanged, and every other address unchanged.
pub fn web_address(address: &str) -> String {
    let Some(rest) = address.strip_prefix(SOKSAK_SCHEME) else {
        return address.to_string();
    };
    // default: an address with no path, query or fragment holds its host up to its end.
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (owner, tail) = rest.split_at(end);
    let slash = if tail.starts_with('/') { "" } else { "/" };
    format!("{LOCAL_HOST_SCHEME}{LOCAL_HOST_START}{owner}{LOCAL_HOST_END}{slash}{tail}")
}

/// The owner and the path of a request of a web view at http://soksak.<owner>.localhost/<path>, without its query and its
/// fragment. A request of another scheme or another host names no owner and gives two empty texts.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the resource request handler of the web views of Windows reads it (F1798-90-8-3-3)"
    )
)]
pub fn owner_of_request(address: &str) -> (String, String) {
    let none = || (String::new(), String::new());
    let Some(rest) = address.strip_prefix(LOCAL_HOST_SCHEME) else {
        return none();
    };
    // default: an address with no path, query or fragment holds its host up to its end.
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(end);
    let Some(owner) = host
        .strip_prefix(LOCAL_HOST_START)
        .and_then(|name| name.strip_suffix(LOCAL_HOST_END))
        .filter(|owner| !owner.is_empty())
    else {
        return none();
    };
    // default: a tail with no query or fragment is its path whole.
    let path = &tail[..tail.find(['?', '#']).unwrap_or(tail.len())];
    let path = if path.is_empty() { "/" } else { path };
    (owner.to_string(), path.to_string())
}

#[cfg(test)]
#[path = "document_test.rs"]
mod tests;
