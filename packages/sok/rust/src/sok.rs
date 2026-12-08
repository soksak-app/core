//! The command line of the soksak application (docs/spec/cli.md). It sends a request to the endpoint of the running application and prints the result as
//! JSON.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::value::RawValue;
use serde_json::{Map, Value};

mod absolute_path;
mod agent_window;
pub mod agents;
pub mod appupdate;
mod command;
mod conversation;
mod debug;
#[cfg(feature = "diagnostics")]
mod diagnostics;
pub mod endpoint;
pub mod event_bounds;
pub mod event_classes;
pub mod event_log;
pub mod fetch;
mod files;
mod hook;
pub mod identity;
pub mod install;
pub mod log_index;
pub mod log_policy;
pub mod log_query;
mod logged;
mod manifest;
mod mcp_server;
mod message;
mod open;
mod output;
mod ownership;
#[path = "platform/platform.rs"]
pub mod platform;
pub mod plugin_catalog;
pub mod plugins;
mod process;
pub mod registration;
mod registry;
#[cfg(feature = "release-server-fixture")]
pub mod release_server;
pub mod replay;
pub mod replay_inputs;
pub mod routine;
pub mod service_hold;
mod session;
pub mod setup;
pub mod skill;
mod user_path;
mod user_path_variable;
pub mod version;
pub use agent_window::CONFIG_DIR_VARIABLE;
pub use logged::{Command, logged, run_logged, start_tool_event_log};
pub use manifest::{matches_schema, validate_manifest};
pub use output::current_platform;
pub use registry::check_declared_executable;
pub use routine::PANIC_STATUS;

use endpoint::{Client, Failure};

/// The usage text.
pub const USAGE: &str = "usage: sok <command> [options]

commands:
  <declared command> [window] [--surface S] [--<parameter> VALUE]... [--params JSON]
                            A declared send command sends its text as one paste, which the sidecar brackets when the program enabled bracketed paste mode, and then the steer input of the session, Enter unless its open declared another, as a separate input after the reply of the paste; a declared sendnow command sends the paste and then the sendNow input that the open of the session declared, and refuses a session that declares none. Both refuse text that contains CR or LF and return only that the sidecar answered both inputs; confirm acceptance from the status of the input line and of the agent busy state, never by waiting with a timer.
  commands [window]
  windows
  exposures [window]
  describe [window] [--surface S] [--full] [--after KEY] [--limit N]
                            prints the description of the window in pages; --after takes the next key of a page
                            web pages: When a plugin of the window opens web addresses, such as browser, every web page that you open, test, play or check, a local server too, goes into a tab of that plugin first: open it with core.layout.open {card, plugin, params?}, go to the address with its navigate command, such as browser.navigate {url}, and read and act through its declared commands, statuses and elements. Use an outside browser, a headless browser or a browser automation library only when no such plugin is installed or the person asks for one, and state which case applies.
  status NAME [window] [--surface S] [--watch [--until JSON]]
                            --until ends the watch with status 0 after it printed a value equal to JSON
  element rect|click|input|dispatch NAME [window] [--surface S] [--index N] [--value V] [--event JSON]
  input pointer [window] [--pointer NAME] --x X --y Y --phase move|down|drag|up|scroll [--button left|right] [--delta-x N] [--delta-y N] [--clicks N] [--activate]
  input gesture [window] [--pointer NAME] [--button left|right] [--clicks N] --points X,Y[;X,Y]...
                            sends down at the first point, a drag to each later point and up at the last on one connection
  input key [window] --key K --phase down|up [--text T] [--modifiers shift,control,option,command]
  input virtual-end [window] --reason R
                            ends the virtual key window of the window with the reason R, so a check ends the input state that it made
  input text [window] --phase mark|insert|unmark [--text T] [--selection START,LENGTH] [--replacement START,LENGTH]
                            gives one step of a composition to the text input client of the key responder, as an input method does
  debug query [--channel C] [--level L] [--class C] [--layer L] [--event E] [--event-prefix P] [--surface S] [--session S] [--cid C] [--run R] [--text T] [--from T] [--to T] [--order asc|desc] [--limit N] [--after CURSOR]
                            prints one page of the events of the event files that pass the filter
  debug replay SESSION [--until SEQUENCE]
                            replays the session with the replay executable of its sidecar and compares every stored screen hash
  capture [window] [--covered]
                            (diagnostic builds) writes a still image of the window without focusing it; --covered first makes its image regions draw while it is covered and waits until each visible region presented a frame
  session                   relays JSON-RPC requests, one JSON object per line of standard input, to one endpoint connection, and writes
                            every answer and notification of the connection as one line of standard output
  diagnostics METHOD [--params JSON]
                            (diagnostic builds) sends the diagnostic method METHOD and prints its result
  context                   prints the configuration directory, the surface of this process and its window
  open URL                  opens the http or https address URL in a web plugin of the window of this process, as a modal or a tab that BROWSER_TARGET chooses
  skill print|install       writes the agent skill to standard output or into the skill folder of each agent folder
  mcp install               registers sok mcp with the claude command in its user scope
  setup check               prints each setup part with its state and its install step
  setup install [skill|mcp|hook]...
                            installs each missing setup part of the named kinds
  setup environment         prints HOME, PATH, CLAUDE_CONFIG_DIR and every variable of the environment as one JSON line
  app update --wait PID --bundle PATH --target PATH [-- ARGUMENT...]
                            replaces the application bundle TARGET with BUNDLE after the process PID ended
  app relaunch --wait PID --target PATH [-- ARGUMENT...]
                            starts the application bundle TARGET again in the background after the process PID ended
  process wait PID
                            waits for the operating system to report that PID ended
  conversation read --agent claude-code|codex --cwd PATH
                            prints the messages of the agent conversation of the working directory, read from its session file
  message send [--reply [--answers TOKEN]] FOLDER TEXT
                            writes TEXT as a message of the surface of this process into the folder FOLDER, and prints its file name and the hold of the receiver; sok message send FOLDER TEXT adds to TEXT the request to report the result with sok message send --reply to the folder of the sender, so a sender writes no request; a report is sent with --reply, which adds none, and a report is never answered.
  registry build DIRECTORY  checks a registry and writes its index.json
  registry use INDEX        sets the registry index that installation reads
  plugin install|update|remove|enable|disable ID
                            changes the installed plugins of the configuration directory
  plugin list               prints plugins/installed.json

window:
  --window NAME | --project DIRECTORY   without either, the window of the surface of this process, else the only window of the application

common options:
  --config-dir DIR          configuration directory of the running application (default: this application's)";

/// The reason a command failed. Usage is a command written wrongly and is reported with exit status 2 and the usage text.
enum Error {
    Usage(String),
    Failed(String),
    /// A request that the application refused for the request itself, with the reason of the refusal (Failure::refusal_reason).
    Refused(String, &'static str),
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure.refusal_reason() {
            Some(reason) => Error::Refused(failure.to_string(), reason),
            None => Error::Failed(failure.to_string()),
        }
    }
}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Error::Failed(message)
    }
}

macro_rules! usage {
    ($($arg:tt)*) => { Error::Usage(format!($($arg)*)) };
}

const BOOLEANS: &[&str] = &["watch", "activate", "help", "full", "covered"];
const OPTIONS: &[&str] = &[
    "wait",
    "bundle",
    "target",
    "config-dir",
    "previous",
    "window",
    "project",
    "surface",
    "index",
    "value",
    "event",
    "x",
    "y",
    "phase",
    "platform",
    "button",
    "pointer",
    "points",
    "delta-x",
    "clicks",
    "delta-y",
    "key",
    "text",
    "reason",
    "modifiers",
    "selection",
    "replacement",
    "level",
    "layer",
    "session",
    "cid",
    "from",
    "to",
    "channel",
    "class",
    "event-prefix",
    "kind",
    "query",
    "run",
    "order",
    "limit",
    "after",
    "around",
    "earlier",
    "later",
    "until",
];

struct Arguments {
    positionals: Vec<String>,
    values: HashMap<String, String>,
    flags: HashMap<String, bool>,
}

fn parse(args: &[String]) -> Result<Arguments, Error> {
    parse_with_options(args, BOOLEANS, OPTIONS)
}

fn parse_with_options(
    args: &[String],
    allowed_booleans: &[&str],
    allowed_options: &[&str],
) -> Result<Arguments, Error> {
    let mut parsed = Arguments {
        positionals: vec![],
        values: HashMap::new(),
        flags: HashMap::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let Some(option) = arg.strip_prefix("--") else {
            parsed.positionals.push(arg.clone());
            i += 1;
            continue;
        };
        let (name, inline) = match option.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (option, None),
        };
        if allowed_booleans.contains(&name) {
            if inline.is_some() {
                return Err(usage!("--{name} takes no value"));
            }
            parsed.flags.insert(name.into(), true);
        } else if allowed_options.contains(&name) {
            if parsed.values.contains_key(name) {
                return Err(usage!("--{name} is given twice"));
            }
            let value = match inline {
                Some(value) => value,
                None => {
                    i += 1;
                    args.get(i)
                        .cloned()
                        .ok_or_else(|| usage!("--{name} needs a value"))?
                }
            };
            parsed.values.insert(name.into(), value);
        } else {
            return Err(usage!("unknown option --{name}"));
        }
        i += 1;
    }
    Ok(parsed)
}

impl Arguments {
    fn flag(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }

    fn required(&self, name: &str) -> Result<String, Error> {
        self.values
            .get(name)
            .cloned()
            .ok_or_else(|| usage!("--{name} is required"))
    }

    fn positional(&self, index: usize, what: &str) -> Result<String, Error> {
        self.positionals
            .get(index)
            .cloned()
            .ok_or_else(|| usage!("{what} is required"))
    }

    fn number(&self, name: &str) -> Result<Option<Value>, Error> {
        let Some(text) = self.values.get(name) else {
            return Ok(None);
        };
        let value = text
            .trim()
            .parse::<f64>()
            // default: text that is not a finite number becomes the usage error below.
            .ok()
            .filter(|value| value.is_finite() && !text.trim().is_empty());
        let value = value.ok_or_else(|| usage!("--{name} must be a number"))?;
        Ok(Some(number_value(value)))
    }

    /// Reads `--name START,LENGTH` as the range `{start, length}` of `input.text`, or None when it is not given.
    fn text_range(&self, name: &str) -> Result<Option<Value>, Error> {
        let Some(given) = self.values.get(name) else {
            return Ok(None);
        };
        let parts: Vec<&str> = given.split(',').collect();
        if let [start, length] = parts.as_slice()
            && let (Ok(start), Ok(length)) =
                (start.trim().parse::<i64>(), length.trim().parse::<i64>())
        {
            return Ok(Some(serde_json::json!({"start": start, "length": length})));
        }
        Err(usage!("--{name} must be START,LENGTH"))
    }

    fn required_number(&self, name: &str) -> Result<Option<Value>, Error> {
        self.required(name)?;
        self.number(name)
    }

    fn optional(&self, name: &str) -> Option<Value> {
        self.values
            .get(name)
            .map(|value| Value::String(value.clone()))
    }
}

/// A number that is an integer is written as a JSON integer, like the float64 serialization of Go.
fn number_value(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// The request parameters without the fields that are None.
fn compact(fields: Vec<(&str, Option<Value>)>) -> Map<String, Value> {
    fields
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name.to_string(), value)))
        .collect()
}

/// How a planned request runs: one request, a watch of a status, or the steps of a gesture, each a request of
/// `method` with its params, on one connection.
pub(crate) enum Mode {
    Once,
    /// A watch, and the value of --until after whose print it ends.
    Watch(Option<Value>),
    Gesture(Vec<Map<String, Value>>),
    /// `capture --covered` of the window (diagnostics.rs), which runs its own requests on the connection.
    #[cfg(feature = "diagnostics")]
    Covered(String),
}

pub(crate) struct Request {
    method: &'static str,
    params: Option<Map<String, Value>>,
    mode: Mode,
    /// The field of the result object to print. When None, the whole result is printed.
    field: Option<&'static str>,
}

fn plan(
    a: &Arguments,
    window: &mut dyn FnMut() -> Result<String, Error>,
) -> Result<Request, Error> {
    let command = a.positional(0, "command")?;
    let text = |value: String| Some(Value::String(value));
    match command.as_str() {
        "windows" => Ok(Request {
            method: "windows.list",
            params: None,
            mode: Mode::Once,
            field: None,
        }),
        "commands" => Ok(Request {
            method: "exposure.list",
            params: Some(compact(vec![("window", text(window()?))])),
            mode: Mode::Once,
            field: Some("commands"),
        }),
        "exposures" => Ok(Request {
            method: "exposure.list",
            params: Some(compact(vec![("window", text(window()?))])),
            mode: Mode::Once,
            field: None,
        }),
        // Only the diagnostic build has the capture request (diagnostics.rs). The sok of a regular build has no diagnostic methods.
        #[cfg(feature = "diagnostics")]
        "capture" => Ok(if a.flag("covered") {
            Request {
                method: "diagnostics.capture.still",
                params: None,
                mode: Mode::Covered(window()?),
                field: None,
            }
        } else {
            diagnostics::capture(window()?)
        }),
        #[cfg(not(feature = "diagnostics"))]
        "capture" => Err(Error::Usage(
            "capture needs a diagnostic build of sok".into(),
        )),
        "status" => {
            let name = a.positional(1, "NAME")?;
            let watch = a.flag("watch");
            let until = until_of(a, watch)?;
            let window = window()?;
            Ok(Request {
                method: if watch { "status.watch" } else { "status.get" },
                params: Some(compact(vec![
                    ("window", text(window)),
                    ("name", text(name)),
                    ("surface", a.optional("surface")),
                ])),
                mode: if watch {
                    Mode::Watch(until)
                } else {
                    Mode::Once
                },
                field: None,
            })
        }
        "element" => {
            let action = a.positional(1, "element action")?;
            let name = a.positional(2, "NAME")?;
            let index = a.number("index")?;
            let window = window()?;
            let mut base = vec![
                ("window", text(window)),
                ("name", text(name)),
                ("surface", a.optional("surface")),
                ("index", index),
            ];
            match action.as_str() {
                "rect" => Ok(Request {
                    method: "element.rect",
                    params: Some(compact(base)),
                    mode: Mode::Once,
                    field: None,
                }),
                "click" => {
                    base.push(("action", text("click".into())));
                    Ok(Request {
                        method: "element.act",
                        params: Some(compact(base)),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                "input" => {
                    let value = a.required("value")?;
                    base.push(("action", text("input".into())));
                    base.push(("value", text(value)));
                    Ok(Request {
                        method: "element.act",
                        params: Some(compact(base)),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                "dispatch" => {
                    let event_text = a.required("event")?;
                    let event: Value = serde_json::from_str(&event_text)
                        .map_err(|_| usage!("--event must be a JSON object with a type"))?;
                    if !event.is_object() || !event["type"].is_string() {
                        return Err(usage!("--event must be a JSON object with a type"));
                    }
                    base.push(("action", text("dispatch".into())));
                    base.push(("event", Some(event)));
                    Ok(Request {
                        method: "element.act",
                        params: Some(compact(base)),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                _ => Err(usage!("unknown element action: {action}")),
            }
        }
        "input" => {
            let kind = a.positional(1, "input kind")?;
            match kind.as_str() {
                "pointer" => {
                    let phase = a.required("phase")?;
                    if let Some(button) = a.values.get("button")
                        && button != "left"
                        && button != "right"
                    {
                        return Err(usage!("--button must be left or right"));
                    }
                    if a.flag("activate") && phase != "move" {
                        return Err(usage!("--activate applies to --phase move"));
                    }
                    let x = a.required_number("x")?;
                    let y = a.required_number("y")?;
                    let delta_x = a.number("delta-x")?;
                    let delta_y = a.number("delta-y")?;
                    let clicks = a.number("clicks")?;
                    let activate = a.flag("activate").then_some(Value::Bool(true));
                    let window = window()?;
                    Ok(Request {
                        method: "input.pointer",
                        params: Some(compact(vec![
                            ("window", text(window)),
                            ("pointer", a.optional("pointer")),
                            ("x", x),
                            ("y", y),
                            ("phase", text(phase)),
                            ("button", a.optional("button")),
                            ("deltaX", delta_x),
                            ("deltaY", delta_y),
                            ("clicks", clicks),
                            ("activate", activate),
                        ])),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                "gesture" => gesture(a, window),
                "key" => {
                    let key = a.required("key")?;
                    let phase = a.required("phase")?;
                    let modifiers = a.values.get("modifiers").map(|list| {
                        Value::Array(
                            list.split(',')
                                .filter(|item| !item.is_empty())
                                .map(|item| Value::String(item.into()))
                                .collect(),
                        )
                    });
                    let window = window()?;
                    Ok(Request {
                        method: "input.key",
                        params: Some(compact(vec![
                            ("window", text(window)),
                            ("key", text(key)),
                            ("phase", text(phase)),
                            ("text", a.optional("text")),
                            ("modifiers", modifiers),
                        ])),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                "virtual-end" => {
                    let reason = a.required("reason")?;
                    let window = window()?;
                    Ok(Request {
                        method: "input.virtual.end",
                        params: Some(compact(vec![
                            ("window", text(window)),
                            ("reason", text(reason)),
                        ])),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                "text" => {
                    let phase = a.required("phase")?;
                    let selection = a.text_range("selection")?;
                    let replacement = a.text_range("replacement")?;
                    let window = window()?;
                    Ok(Request {
                        method: "input.text",
                        params: Some(compact(vec![
                            ("window", text(window)),
                            ("phase", text(phase)),
                            ("text", a.optional("text")),
                            ("selection", selection),
                            ("replacement", replacement),
                        ])),
                        mode: Mode::Once,
                        field: None,
                    })
                }
                _ => Err(usage!("unknown input kind: {kind}")),
            }
        }
        _ => Err(usage!("unknown command: {command}")),
    }
}

/// Plans `input gesture`: `down` at the first point of `--points`, a `drag` to each later point and `up` at the last point,
/// each an `input.pointer` request of the same pointer and button (docs/spec/cli.md).
fn gesture(
    a: &Arguments,
    window: impl FnOnce() -> Result<String, Error>,
) -> Result<Request, Error> {
    if let Some(button) = a.values.get("button")
        && button != "left"
        && button != "right"
    {
        return Err(usage!("--button must be left or right"));
    }
    let clicks = a.number("clicks")?;
    let points = points(&a.required("points")?)?;
    // The window is asked for after the arguments are checked, so a usage error opens no connection.
    let window = window()?;
    let last = points.len() - 1;
    let step = |phase: &str, (x, y): (f64, f64), clicks: Option<Value>| {
        compact(vec![
            ("window", Some(Value::String(window.clone()))),
            ("pointer", a.optional("pointer")),
            ("x", Some(number_value(x))),
            ("y", Some(number_value(y))),
            ("phase", Some(Value::String(phase.into()))),
            ("button", a.optional("button")),
            ("clicks", clicks),
        ])
    };
    let mut steps = vec![step("down", points[0], clicks.clone())];
    for point in &points[1..] {
        steps.push(step("drag", *point, None));
    }
    steps.push(step("up", points[last], clicks));
    Ok(Request {
        method: "input.pointer",
        params: None,
        mode: Mode::Gesture(steps),
        field: None,
    })
}

/// Reads the points of `--points`: `x,y` pairs separated by `;`, at least one.
fn points(text: &str) -> Result<Vec<(f64, f64)>, Error> {
    let wrong = || usage!("--points must be x,y pairs separated by ;");
    let coordinate = |text: &str| -> Result<f64, Error> {
        let text = text.trim();
        text.parse::<f64>()
            // default: text that is not a finite number becomes the usage error.
            .ok()
            .filter(|value| value.is_finite() && !text.is_empty())
            .ok_or_else(wrong)
    };
    text.split(';')
        .map(|pair| {
            let (x, y) = pair.split_once(',').ok_or_else(wrong)?;
            Ok((coordinate(x)?, coordinate(y)?))
        })
        .collect()
}

fn no_notify(_: &str, _: &RawValue) -> Result<(), String> {
    Ok(())
}

/// Chooses the window to request from --window, --project, the window of the surface that `agent.surface` answers for the process of
/// this sok, or the only window (docs/spec/cli.md#windows).
fn select_window(
    a: &Arguments,
    client: &mut Client,
    surface_process: bool,
) -> Result<String, Error> {
    Ok(select_window_home(a, client, surface_process)?.0)
}

/// select_window with the home of the surface of this process, None for a process of no surface, and whether it asked
/// `agent.surface`, which it does without --window and --project.
fn select_window_home(
    a: &Arguments,
    client: &mut Client,
    surface_process: bool,
) -> Result<(String, Option<agent_window::SurfaceHome>, bool), Error> {
    let by_name = a.values.get("window");
    let by_project = a.values.get("project");
    if by_name.is_some() && by_project.is_some() {
        return Err(usage!(
            "--window and --project select the window in two ways; give one"
        ));
    }
    if let Some(name) = by_name {
        return Ok((name.clone(), None, false));
    }
    let mut request =
        |method: &str, params: Option<Value>| client.request(method, params, &mut no_notify);
    if by_project.is_none()
        && let Some(home) = agent_window::agent_home(&mut request, surface_process)?
    {
        return Ok((home.window.clone(), Some(home), true));
    }
    let windows = agent_window::read_windows(&mut request)?;
    if let Some(project) = by_project {
        return Ok((
            agent_window::project_window(&windows, project)?,
            None,
            false,
        ));
    }
    if windows.len() != 1 {
        return Err(usage!(
            "the application has {} windows ({}); select one with --window or --project",
            windows.len(),
            agent_window::window_names(&windows).join(", ")
        ));
    }
    Ok((windows[0].window.clone(), None, true))
}

/// Writes JSON with two-space indentation and keeps the key order. The result equals json.Indent of Go.
pub fn indent(raw: &str) -> Result<String, String> {
    serde_json::from_str::<&RawValue>(raw)
        .map_err(|error| format!("endpoint returned invalid JSON: {error}"))?;
    let mut out = String::with_capacity(raw.len() * 2);
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        for _ in 0..depth {
            out.push_str("  ");
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '{' | '[' => {
                let close = if c == '{' { '}' } else { ']' };
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == close {
                    out.push(c);
                    out.push(close);
                    i = j;
                } else {
                    out.push(c);
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
        i += 1;
    }
    out.push('\n');
    Ok(out)
}

/// The JSON on one line without whitespace.
fn compact_line(raw: &str) -> Result<String, String> {
    let value: &RawValue = serde_json::from_str(raw)
        .map_err(|error| format!("endpoint returned invalid JSON: {error}"))?;
    let mut out = String::with_capacity(raw.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in value.get().chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out.push('\n');
    Ok(out)
}

/// Prints the status value and each later change on its own line. `status.ended` of the watch ends it with the error
/// `status <name> ended: <reason>`. On SIGINT or SIGTERM the routine of the signal closes the connection, stores the command with
/// the result of the close and ends the process, also while this thread waits in a write to its standard output.
/// Stores one status read that the command line tool sent with status.get, as sok.status.read. The record names the window, the
/// status and the surface that the command named (null when it named none). A failed read is stored at the level warn with its
/// error text cut to CALL_TEXT_BYTES.
fn record_status_read(
    params: &Map<String, Value>,
    started: std::time::Instant,
    sent: &Result<String, Failure>,
) {
    let mut fields = serde_json::json!({
        "window": params.get("window").cloned().unwrap_or(Value::Null), // default: null when the command names none, per docs/spec/events.json sok.status.read: "(null when it named none)".
        "name": params.get("name").cloned().unwrap_or(Value::Null), // default: null when the command names none, per docs/spec/events.json sok.status.read: "(null when it named none)".
        "surface": params.get("surface").cloned().unwrap_or(Value::Null), // default: null when the command names none, per docs/spec/events.json sok.status.read: "(null when it named none)".
        "micros": started.elapsed().as_micros() as u64,
        "ok": sent.is_ok(),
    });
    let mut level = crate::event_log::Level::Debug;
    if let Err(failure) = sent {
        level = crate::event_log::Level::Warn;
        // A read that the application refused for the request itself is the answer to the requester, at info with its reason.
        if let Some(reason) = failure.refusal_reason() {
            level = crate::event_log::Level::Info;
            fields["reason"] = serde_json::json!(reason);
        }
        let (text, cut) =
            crate::event_bounds::cut_text(&failure.to_string(), crate::logged::CALL_TEXT_BYTES);
        fields["error"] = serde_json::json!(text);
        if cut {
            fields["truncated"] = serde_json::json!(true);
        }
    }
    crate::replay::emit_run_event(level, "sok.status.read", &fields);
}

fn watch(
    client: &mut Client,
    params: Map<String, Value>,
    until: Option<Value>,
    stdout: &mut dyn Write,
) -> Result<(), Error> {
    let stopped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let closer = WatchCloser(std::sync::Arc::new(std::sync::Mutex::new(Some(
        client.closer()?,
    ))));
    {
        let shared = closer.0.clone();
        let flag = stopped.clone();
        platform::current()?.on_interrupt(Box::new(move |_signal| {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            let close = shared
                .lock()
                // default: a lock that a panicking thread poisoned still holds the closer.
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            // default: a watch that ended dropped its closer after it closed its connection.
            crate::routine::interrupted(close.map_or(Ok(()), |close| close()));
        }))?;
    }
    let finish = |error: Error| -> Result<(), Error> {
        if stopped.load(std::sync::atomic::Ordering::SeqCst) {
            // The close of the routine of the signal ended this read, and that routine ends the process with the result
            // of the close.
            loop {
                std::thread::park();
            }
        }
        Err(error)
    };
    let surface = params.get("surface").cloned();
    let window = params.get("window").cloned();
    let name = params.get("name").cloned();
    let out = std::cell::RefCell::new(stdout);
    // reached is true once the watch printed the value of --until; the notifications that arrive after it are not printed.
    let reached = std::cell::Cell::new(false);
    // listening is true while the watch reads with listen, which only an error of notify ends; a request reads to its own answer.
    let listening = std::cell::Cell::new(false);
    let print = |raw: &str| -> Result<(), String> {
        if reached.get() {
            return Ok(());
        }
        let line = compact_line(raw)?;
        out.borrow_mut()
            .write_all(line.as_bytes())
            .map_err(|error| error.to_string())?;
        if let Some(until) = &until {
            let value: Value = serde_json::from_str(raw).map_err(|error| error.to_string())?;
            reached.set(json_equal(&value, until));
        }
        Ok(())
    };
    let mut notify = |method: &str, raw: &RawValue| -> Result<(), String> {
        if method != "status.changed" && method != "status.ended" {
            return Ok(());
        }
        let notice: Value = serde_json::from_str(raw.get())
            .map_err(|error| format!("{method} has unexpected params: {error}"))?;
        // default: a notification without a surface is a page status, and its surface is none (None).
        let notice_surface = notice
            .get("surface")
            .filter(|value| !value.is_null())
            .cloned();
        if notice.get("window") != window.as_ref()
            || notice.get("name") != name.as_ref()
            || notice_surface != surface
        {
            return Ok(());
        }
        if method == "status.ended" {
            // default: the name was sent as a string and a reason that is not one is printed as its JSON.
            let shown = name.as_ref().and_then(Value::as_str).unwrap_or_default();
            let reason = match &notice["reason"] {
                Value::String(reason) => reason.clone(),
                other => other.to_string(),
            };
            return Err(format!("status {shown} ended: {reason}"));
        }
        print(&notice["value"].to_string())?;
        if reached.get() && listening.get() {
            return Err(UNTIL_REACHED.into());
        }
        Ok(())
    };
    if let Err(failure) = client.request(
        "status.watch",
        Some(Value::Object(params.clone())),
        &mut notify,
    ) {
        return finish(failure.into());
    }
    let mut target = Map::new();
    for key in ["window", "name", "surface"] {
        if let Some(value) = params.get(key) {
            target.insert(key.into(), value.clone());
        }
    }
    let started = std::time::Instant::now();
    let sent = client.request(
        "status.get",
        Some(Value::Object(target.clone())),
        &mut notify,
    );
    record_status_read(&target, started, &sent);
    let value = match sent {
        Ok(value) => value,
        Err(failure) => return finish(failure.into()),
    };
    if let Err(error) = print(&value) {
        return finish(Error::Failed(error));
    }
    // A change that arrived before the answer of status.get was printed first, and it can be the value of --until too.
    if !reached.get() {
        listening.set(true);
        let reason = client.listen(&mut notify);
        if reason != UNTIL_REACHED {
            return finish(Error::Failed(reason));
        }
    }
    // The watch printed the value of --until: the status.unwatch tells the application that the watch ended, and the connection
    // closes after its answer (docs/spec/cli.md).
    if let Err(failure) = client.request("status.unwatch", Some(Value::Object(params)), &mut notify)
    {
        return finish(failure.into());
    }
    client.closer()?().map_err(Error::Failed)
}

/// The closer of the connection of a watch, which the routine of an interrupt signal shares with the watch. The closer holds a
/// handle of the connection, and on Windows a pipe end closes only when its last handle closes, so the watch drops the closer
/// when it ends: a closer that the routine kept for the life of the process would hold the connection open after the command
/// ended. The routine takes the closer while the watch runs.
struct WatchCloser(std::sync::Arc<std::sync::Mutex<Option<Closer>>>);

/// The function that closes a connection, which `Client::closer` returns.
type Closer = Box<dyn Fn() -> Result<(), String> + Send>;

impl Drop for WatchCloser {
    fn drop(&mut self) {
        self.0
            .lock()
            // default: a lock that a panicking thread poisoned still holds the closer.
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
    }
}

/// The reason with which notify ends the reading of a watch that printed the value of --until.
const UNTIL_REACHED: &str = "the watch printed the value of --until";

/// Reads --until of a status command, which needs --watch and a JSON value.
fn until_of(a: &Arguments, watch: bool) -> Result<Option<Value>, Error> {
    let Some(text) = a.values.get("until") else {
        return Ok(None);
    };
    if !watch {
        return Err(Error::Usage("--until needs --watch".into()));
    }
    serde_json::from_str(text)
        .map(Some)
        .map_err(|error| Error::Usage(format!("--until must be a JSON value: {error}")))
}

/// Tells whether two JSON values are equal: objects by their members, whatever their order, and numbers by their value, as the
/// Go sok compares them.
fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| json_equal(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, x)| y.get(key).is_some_and(|y| json_equal(x, y)))
        }
        _ => a == b,
    }
}

/// The application and the operating system that this command line belongs to.
pub struct Options<'a> {
    /// The identifier of the application. It is the configuration folder name when --config-dir is absent.
    pub identifier: &'a str,
    /// The core version used to choose plugins. The executable supplies the version of this crate.
    pub core_version: &'a str,
    /// `SOKSAK_CONFIG_DIR` of the environment: the configuration directory when `--config-dir` is not given and it is not empty
    /// (docs/spec/cli.md#the-window-of-an-agent).
    pub config_dir_variable: Option<&'a str>,
}

/// Runs one command and returns the exit status.
pub fn run(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    options: &Options,
) -> i32 {
    let wait_process_end = Box::new(|pid| {
        let platform = platform::current().map_err(process::WaitError::Platform)?;
        platform
            .wait_process_end(pid)
            .map_err(process::WaitError::Operation)
    });
    run_with_process_wait(args, stdout, stderr, options, wait_process_end)
}

fn run_with_process_wait(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    options: &Options,
    wait_process_end: Box<process::Wait>,
) -> i32 {
    let result = execute(args, stdout, stderr, options, wait_process_end);
    // When the error cannot be written to standard error, there is nowhere to report it, so the code reports it with exit status 3 (docs/spec/cli.md).
    let (written, status) = match result {
        Ok(()) => return 0,
        Err(Error::Usage(message)) => (writeln!(stderr, "sok: {message}\n{USAGE}"), 2),
        Err(Error::Failed(message)) => (writeln!(stderr, "sok: {message}"), 1),
        Err(Error::Refused(message, reason)) => {
            // The record of the command is at info with the reason (logged.rs).
            crate::logged::set_run_refusal(Some(reason));
            (writeln!(stderr, "sok: {message}"), 1)
        }
    };
    match written {
        Ok(()) => status,
        Err(_) => 3,
    }
}

/// Finds the endpoint in config-dir or the configuration folder of this application and connects to it.
/// config-dir or the configuration folder of this application.
pub(crate) fn config_dir_of(
    values: &HashMap<String, String>,
    options: &Options,
) -> Result<PathBuf, Error> {
    if let Some(dir) = values.get("config-dir") {
        return Ok(PathBuf::from(dir));
    }
    if let Some(dir) = options.config_dir_variable.filter(|dir| !dir.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let base = platform::current()?
        .config_dir()
        .map_err(|error| format!("the default configuration directory is unknown: {error}"))?;
    Ok(base.join(options.identifier))
}

fn connect_to(values: &HashMap<String, String>, options: &Options) -> Result<Client, Error> {
    let config_dir = config_dir_of(values, options)?;
    let endpoint = endpoint::read_endpoint(Path::new(&config_dir))?;
    Ok(Client::dial(&endpoint)?)
}

/// Parses the options of a command that does its own parsing.
pub(crate) fn parse_arguments(args: &[String]) -> Result<Arguments, Error> {
    parse(args)
}

pub(crate) fn parse_scoped_arguments(
    args: &[String],
    allowed_booleans: &[&str],
    allowed_options: &[&str],
) -> Result<Arguments, Error> {
    parse_with_options(args, allowed_booleans, allowed_options)
}

fn execute(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    options: &Options,
    wait_process_end: Box<process::Wait>,
) -> Result<(), Error> {
    // The arguments after -- are those of the application that starts again, so the command parses its own.
    if args.first().map(String::as_str) == Some("app") {
        return appupdate::run_app(&args[1..], stdout);
    }
    if args.first().map(String::as_str) == Some("process") {
        return process::run(&args[1..], stdout, wait_process_end);
    }
    // `sok session` relays the lines of its standard input to one connection (docs/spec/cli.md#session).
    if args.first().map(String::as_str) == Some("session") {
        return session::run(&args[1..], stdout, options);
    }
    if args.first().map(String::as_str) == Some("diagnostics") {
        return session::run_diagnostics(&args[1..], stdout, options);
    }
    // The arguments after the word are parsed by the command, which takes its own options (docs/spec/agent-conversation.md).
    if args.first().map(String::as_str) == Some("conversation") {
        return conversation::run(&args[1..], stdout);
    }
    // `sok role identity` is the command of the session restart hook (docs/spec/agent-roles.md#session-restart-hook).
    if args.first().map(String::as_str) == Some("role") {
        return hook::run_role(&args[1..], stdout, options);
    }
    // The arguments after the word `message` are parsed by the message commands (docs/spec/cli.md#commands).
    if args.first().map(String::as_str) == Some("message") {
        return message::run(&args[1..], stdout, options);
    }
    // `sok open <url>` takes its window from the process and no window option (docs/spec/cli.md#opening-an-address).
    if args.first().map(String::as_str) == Some("open") {
        return open::run(&args[1..], stdout, options);
    }
    // A command word with a dot is a declared command (docs/spec/cli.md).
    if command::command_word(args).is_some_and(|word| word.contains('.')) {
        return command::run_command(args, stdout, options);
    }
    let a = parse(args)?;
    if a.flag("help") {
        writeln!(stdout, "{USAGE}").map_err(|error| error.to_string())?;
        return Ok(());
    }
    let first_two = (
        a.positionals.first().map(String::as_str),
        a.positionals.get(1).map(String::as_str),
    );
    if matches!(first_two, (Some("plugin"), Some(_)))
        || first_two == (Some("registry"), Some("use"))
    {
        return plugins::run_plugins(&a.positionals, &a.values, stdout, options);
    }
    if a.positionals.first().map(String::as_str) == Some("registry") {
        return registry::run_registry(&a.positionals, &a.values, stdout);
    }
    if first_two == (Some("plugin"), None) {
        return Err(Error::Usage("plugin action is required".into()));
    }
    if a.positionals.first().map(String::as_str) == Some("debug") {
        return debug::run_debug(&a, stdout, stderr, options);
    }
    match first_two {
        (Some("skill" | "setup"), _) | (Some("mcp"), Some("install")) => {
            return setup::run_agent_setup(&a.positionals, stdout, options);
        }
        (Some("context"), _) => return context(&a, stdout, options),
        // `sok mcp [window]` serves MCP on standard input and output (docs/spec/cli.md#mcp-server).
        (Some("mcp"), _) => return mcp_server::run(&a, stderr, options),
        _ => {}
    }
    if let Some(viewed) = agent_window::run_agent_view(
        &a,
        stdout,
        &mut || connect_to(&a.values, options),
        agent_window::surface_process(options.config_dir_variable),
    ) {
        return viewed;
    }
    let mut client: Option<Client> = None;
    let connect = |client: &mut Option<Client>| -> Result<(), Error> {
        if client.is_none() {
            *client = Some(connect_to(&a.values, options)?);
        }
        Ok(())
    };
    let request = {
        let mut choose = || -> Result<String, Error> {
            connect(&mut client)?;
            select_window(
                &a,
                client.as_mut().expect("connected above"),
                agent_window::surface_process(options.config_dir_variable),
            )
        };
        plan(&a, &mut choose)?
    };
    connect(&mut client)?;
    let mut client = client.expect("connected above");
    #[cfg(feature = "diagnostics")]
    if let Mode::Covered(window) = &request.mode {
        let config_dir = config_dir_of(&a.values, options)?;
        let outcome = diagnostics::capture_covered(&mut client, window, config_dir, stdout, stderr);
        let closed = client.close();
        outcome?;
        return closed.map_err(Error::Failed);
    }
    let outcome = send(&mut client, request, stdout);
    // When the command succeeded, the code also reports the result of closing the connection. When it failed, that failure is the result.
    let closed = client.close();
    outcome?;
    closed.map_err(Error::Failed)
}

/// Prints `{configDirectory, surface, window}`: the configuration directory that the command uses, the surface that `agent.surface`
/// answers for the process of this sok and the window of that surface through `surface.window`, or `null` for both when
/// `agent.surface` refuses with 1014.
fn context(a: &Arguments, stdout: &mut dyn Write, options: &Options) -> Result<(), Error> {
    if let Some(extra) = a.positionals.get(1) {
        return Err(usage!("context takes no argument: {extra}"));
    }
    if a.values.keys().any(|name| name != "config-dir") || a.flags.values().any(|given| *given) {
        return Err(usage!("context takes only --config-dir"));
    }
    let config_dir = config_dir_of(&a.values, options)?;
    let mut client = connect_to(&a.values, options)?;
    let outcome = agent_window::agent_context(
        &mut |method: &str, params: Option<Value>| client.request(method, params, &mut no_notify),
        &config_dir.display().to_string(),
        agent_window::surface_process(options.config_dir_variable),
    );
    let closed = client.close();
    let context = outcome?;
    closed.map_err(Error::Failed)?;
    write!(stdout, "{}", indent(&context)?).map_err(|error| Error::Failed(error.to_string()))
}

#[cfg(test)]
#[path = "process_wait_test.rs"]
mod process_wait_tests;

/// The crate under its name, so the platform files of the test support name it as the tests in `tests/` do.
#[cfg(test)]
extern crate self as soksak_sok;

/// The operations of the operating system that the tests of the sok use, the ones that the tests in `tests/` use.
#[cfg(test)]
#[path = "../tests/support/platform/system.rs"]
mod test_system;

/// Sends the planned request and prints the result.
fn send(client: &mut Client, request: Request, stdout: &mut dyn Write) -> Result<(), Error> {
    match request.mode {
        Mode::Once => {}
        Mode::Watch(until) => {
            return watch(
                client,
                request.params.expect("status has params"),
                until,
                stdout,
            );
        }
        #[cfg(feature = "diagnostics")]
        Mode::Covered(_) => {
            return Err(Error::Failed(
                "capture --covered runs its own requests".into(),
            ));
        }
        Mode::Gesture(steps) => {
            // The steps share the connection, so a step that fails leaves its press to the close of the connection, which
            // releases it (docs/spec/exposure.md#methods).
            for (index, step) in steps.into_iter().enumerate() {
                if let Err(failure) =
                    client.request(request.method, Some(Value::Object(step)), &mut no_notify)
                {
                    return Err(Error::Failed(format!(
                        "gesture step {}: {failure}",
                        index + 1
                    )));
                }
            }
            return Ok(());
        }
    }
    let status_params = (request.method == "status.get")
        .then(|| request.params.clone())
        .flatten();
    let started = std::time::Instant::now();
    let sent = client.request(
        request.method,
        request.params.map(Value::Object),
        &mut no_notify,
    );
    if let Some(params) = status_params {
        record_status_read(&params, started, &sent);
    }
    let mut result = sent?;
    if let Some(field) = request.field {
        let fields: HashMap<String, Box<RawValue>> = serde_json::from_str(&result)
            .map_err(|_| format!("{} returned no {field}", request.method))?;
        result = fields
            .get(field)
            .map(|value| value.get().to_string())
            .ok_or_else(|| format!("{} returned no {field}", request.method))?;
    }
    let out = indent(&result)?;
    stdout
        .write_all(out.as_bytes())
        .map_err(|error| error.to_string())?;
    Ok(())
}
