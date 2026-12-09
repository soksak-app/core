//! `sok open <url>` (docs/spec/cli.md#opening-an-address): runs `core.url.open` with the address and `BROWSER_TARGET` in the window of
//! the surface that `agent.surface` answers for the process of sok, so a program opens an address only in its own window. Before it
//! connects it checks the address and the grammar of `BROWSER_TARGET` by the rules of the command. The Go sok
//! (packages/sok/go/src/open.go) implements the same command with the same rules and texts.

use std::io::Write;

use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use crate::Error;
use crate::agent_window::{OwnSurface, own_surface, surface_window};
use crate::endpoint::{Client, read_running_endpoint};

/// The longest address that sok open accepts, in characters.
const URL_LIMIT: usize = 8192;

/// The sides of a split place, in the order that the refusal names them.
const SIDES: [&str; 4] = ["right", "left", "bottom", "top"];

/// The failure to parse a place: a text that is no place, or a split place whose side is none of the four.
enum PlaceError {
    NotPlace,
    Side(String),
}

fn side_reason(side: &str) -> String {
    format!("{side} is not right, left, bottom or top")
}

/// Checks `tab`, `card:<id>` or `split:<side>`.
fn check_place(text: &str) -> Result<(), PlaceError> {
    if text == "tab" || text.strip_prefix("card:").is_some_and(|id| !id.is_empty()) {
        return Ok(());
    }
    if let Some(side) = text.strip_prefix("split:") {
        if SIDES.contains(&side) {
            return Ok(());
        }
        return Err(PlaceError::Side(side.to_string()));
    }
    Err(PlaceError::NotPlace)
}

/// Checks the value of `BROWSER_TARGET` by the grammar of docs/spec/cli.md#opening-an-address. An empty value is modal.
fn parse_target(value: &str) -> Result<(), Error> {
    let refuse = |reason: String| Error::Usage(format!("open: BROWSER_TARGET {value}: {reason}"));
    if value.is_empty() {
        return Ok(());
    }
    let mut parts = value.split(',');
    // default: split yields at least one part.
    let first = parts.next().unwrap_or_default();
    let modal = first == "modal";
    if !modal {
        match check_place(first) {
            Ok(()) => {}
            Err(PlaceError::Side(side)) => return Err(refuse(side_reason(&side))),
            Err(PlaceError::NotPlace) => {
                return Err(refuse(format!(
                    "{first} is not modal, tab, card:<id> or split:<side>"
                )));
            }
        }
    }
    let not_option = |part: &str| format!("option {part} is not tab=<place> or plugin=<id>");
    let (mut tab, mut plugin) = (false, false);
    for part in parts {
        if let Some(rest) = part.strip_prefix("tab=") {
            if tab {
                return Err(refuse("option tab is given twice".into()));
            }
            match check_place(rest) {
                Ok(()) => tab = true,
                Err(PlaceError::Side(side)) => return Err(refuse(side_reason(&side))),
                Err(PlaceError::NotPlace) => return Err(refuse(not_option(part))),
            }
        } else if part
            .strip_prefix("plugin=")
            .is_some_and(|id| !id.is_empty())
        {
            if plugin {
                return Err(refuse("option plugin is given twice".into()));
            }
            plugin = true;
        } else {
            return Err(refuse(not_option(part)));
        }
    }
    if tab && !modal {
        return Err(refuse("tab= applies to modal only".into()));
    }
    Ok(())
}

/// Accepts one absolute http or https address of at most URL_LIMIT characters with a host and no space or control character.
fn check_url(text: &str) -> bool {
    if text.chars().count() > URL_LIMIT {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    let rest = if lower.starts_with("http://") {
        &text["http://".len()..]
    } else if lower.starts_with("https://") {
        &text["https://".len()..]
    } else {
        return false;
    };
    if text.chars().any(|c| c <= ' ' || c == '\u{7f}') {
        return false;
    }
    // default: split always yields a first item; an empty one is an address without a host, refused by the check below.
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty()
}

/// Runs `sok open <url>`; `args` are the arguments after the word `open`.
pub(crate) fn run(
    args: &[String],
    stdout: &mut dyn Write,
    options: &crate::Options,
) -> Result<(), Error> {
    let parsed = crate::parse_scoped_arguments(args, &["help"], &["config-dir"])?;
    if parsed.flags.contains_key("help") {
        writeln!(stdout, "{}", crate::USAGE).map_err(|error| error.to_string())?;
        return Ok(());
    }
    let [url] = parsed.positionals.as_slice() else {
        return Err(Error::Usage("open takes one http or https address".into()));
    };
    if !check_url(url) {
        return Err(Error::Usage(format!(
            "open: {url} is not an http or https address"
        )));
    }
    // default: an unset BROWSER_TARGET is the empty target, which the command takes as modal.
    let target = std::env::var("BROWSER_TARGET").unwrap_or_default();
    parse_target(&target)?;
    let config_dir = crate::config_dir_of(&parsed.values, options)?;
    let endpoint = match read_running_endpoint(&config_dir)? {
        Ok(endpoint) => endpoint,
        Err(_) => {
            return Err(Error::Failed(
                "open requires a running application, which answers the surface of this process"
                    .into(),
            ));
        }
    };
    let mut client = Client::dial(&endpoint)?;
    let opened = open_address(
        &mut |method: &str, params: Option<Value>| {
            client.request(method, params, &mut |_: &str, _: &RawValue| Ok(()))
        },
        url,
        &target,
        crate::agent_window::surface_process(options.config_dir_variable),
    );
    let closed = client.close();
    let result = opened?;
    closed?;
    let out = crate::indent(&result)?;
    stdout
        .write_all(out.as_bytes())
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Runs core.url.open with the address and the target in the window of the surface of the process; an empty target is omitted, which
/// the command takes as modal.
fn open_address(
    request: &mut crate::agent_window::Requester,
    url: &str,
    target: &str,
    surface_process: bool,
) -> Result<String, Error> {
    let surface = match own_surface(request, surface_process)? {
        OwnSurface::Surface(surface) => surface,
        OwnSurface::Refused(refusal) => return Err(Error::Failed(format!("open: {refusal}"))),
    };
    let home = surface_window(request, &surface)?;
    let mut params = Map::new();
    params.insert("url".into(), json!(url));
    if !target.is_empty() {
        params.insert("target".into(), json!(target));
    }
    Ok(request(
        "command.run",
        Some(json!({ "window": home.window, "name": "core.url.open", "params": params })),
    )?)
}

#[cfg(test)]
#[path = "text_lengths_test.rs"]
mod lengths_test;
