//! `sok session` relays the JSON-RPC messages of one endpoint connection over standard input and output, one JSON object per
//! line, for a program that sends many requests and holds subscriptions, such as a window check (docs/spec/cli.md#session).
//! `sok diagnostics` sends one diagnostic method of a diagnostic build.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;

use serde_json::Value;
use serde_json::value::RawValue;

use crate::endpoint::Client;
use crate::{
    Error, Options, USAGE, compact_line, config_dir_of, connect_to, indent, no_notify,
    parse_scoped_arguments,
};

/// The prefix of the methods that only a diagnostic build sends (docs/spec/endpoint.md#diagnostic-builds).
const DIAGNOSTIC_PREFIX: &str = "diagnostics.";

/// The notification that sok writes as the first line of a session once its connection is open.
const SESSION_CONNECTED: &str = "session.connected";

/// Whether this build sends a method of the prefix diagnostics.: only a diagnostic build does.
const DIAGNOSTIC_METHODS: bool = cfg!(feature = "diagnostics");

/// The text of the refusal of a diagnostic method by the sok of a regular build.
fn refused_diagnostic(method: &str) -> String {
    format!("{method} needs a diagnostic build of sok")
}

/// What the threads of a session send to the thread that writes the standard output.
enum Event {
    /// One line of the standard output, with its line end.
    Line(String),
    /// The end of the standard input, or the error of a line that ended it.
    InputEnded(Result<(), String>),
    /// The end of the connection with its error.
    ConnectionEnded(String),
    /// SIGINT or SIGTERM, which ends the session as the end of the input does.
    Interrupted,
}

/// Relays the requests of standard input to one endpoint connection and every answer and notification of the connection to
/// standard output. The end of standard input closes the connection and ends the command with status 0; the end of the
/// connection ends it with its error.
pub(crate) fn run(args: &[String], stdout: &mut dyn Write, options: &Options) -> Result<(), Error> {
    let a = parse_scoped_arguments(args, &["help"], &["config-dir"])?;
    if a.flag("help") {
        writeln!(stdout, "{USAGE}").map_err(|error| error.to_string())?;
        return Ok(());
    }
    if !a.positionals.is_empty() {
        return Err(Error::Usage(
            "session takes no argument besides --config-dir".into(),
        ));
    }
    let config_dir = config_dir_of(&a.values, options)?;
    let endpoint = crate::endpoint::read_endpoint(&config_dir)?;
    let client = Client::dial(&endpoint)?;
    // The first line tells that the connection is open and names the process that it reached, so the program sends its first
    // request after it and knows the application that answers.
    let connected = serde_json::json!({"jsonrpc": "2.0", "method": SESSION_CONNECTED,
        "params": {"pid": endpoint.pid, "address": endpoint.address}});
    if let Err(error) = writeln!(stdout, "{connected}").and_then(|()| stdout.flush()) {
        let closed = client.close();
        return Err(Error::Failed(match closed {
            Ok(()) => error.to_string(),
            Err(close) => format!("{error}; {close}"),
        }));
    }
    let close = client.closer()?;
    let mut reader = client.reader()?;
    let (events, received) = mpsc::channel::<Event>();
    let interrupted = events.clone();
    crate::platform::current()?
        .on_interrupt(Box::new(move |_signal| {
            match interrupted.send(Event::Interrupted) {
                // A session that already ended dropped the receiver, and the signal then ends nothing.
                Ok(()) | Err(mpsc::SendError(_)) => {}
            }
        }))
        .map_err(|error| Error::Failed(format!("session: {error}")))?;
    let answers = events.clone();
    crate::routine::spawn_named("session-answers", move || {
        loop {
            let line = match reader.next_frame() {
                Ok(body) => String::from_utf8(body)
                    .map_err(|error| format!("invalid frame from endpoint: {error}"))
                    .and_then(|text| compact_line(&text)),
                Err(error) => Err(error),
            };
            let ended = line.is_err();
            // A session that already ended dropped the receiver, and the answer then has no reader.
            let event = match line {
                Ok(line) => Event::Line(line),
                Err(error) => Event::ConnectionEnded(error),
            };
            if answers.send(event).is_err() || ended {
                return;
            }
        }
    });
    let requests = events;
    crate::routine::spawn_named("session-requests", move || {
        let mut client = client;
        let refusals = requests.clone();
        let ended = relay_requests(
            BufReader::new(std::io::stdin().lock()),
            &mut client,
            &mut |line| {
                refusals
                    .send(Event::Line(line))
                    .map_err(|_| "the session ended".to_string())
            },
        );
        match requests.send(Event::InputEnded(ended)) {
            // A session that the connection or a signal ended dropped the receiver, and the end of the input then ends nothing.
            Ok(()) | Err(mpsc::SendError(_)) => {}
        }
    });
    let result = loop {
        match received.recv() {
            Ok(Event::Line(line)) => {
                if let Err(error) = stdout
                    .write_all(line.as_bytes())
                    .and_then(|()| stdout.flush())
                {
                    break Err(error.to_string());
                }
            }
            Ok(Event::InputEnded(ended)) => break ended,
            Ok(Event::ConnectionEnded(error)) => break Err(error),
            Ok(Event::Interrupted) => break Ok(()),
            Err(_) => break Err("the session ended without a result".into()),
        }
    };
    let closed = close();
    result.map_err(Error::Failed)?;
    closed.map_err(Error::Failed)
}

/// Reads the lines of input and writes each request as one frame of the connection, until the input ends. A line is a JSON object
/// with an id and a method; an empty line is skipped. A method of the prefix diagnostics. that a regular build of sok does not
/// send is answered by sok with an error of the code -32601 and is not written to the connection.
fn relay_requests(
    mut input: impl BufRead,
    client: &mut Client,
    write_line: &mut dyn FnMut(String) -> Result<(), String>,
) -> Result<(), String> {
    let mut line = Vec::new();
    for number in 1.. {
        line.clear();
        let read = input
            .read_until(b'\n', &mut line)
            .map_err(|error| format!("session input: {error}"))?;
        if read == 0 {
            return Ok(());
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        relay_line(number, &line, client, write_line)?;
    }
    Ok(())
}

fn relay_line(
    number: usize,
    line: &[u8],
    client: &mut Client,
    write_line: &mut dyn FnMut(String) -> Result<(), String>,
) -> Result<(), String> {
    let text = std::str::from_utf8(line)
        .map_err(|error| format!("session line {number} is not JSON: {error}"))?;
    let raw: &RawValue = serde_json::from_str(text)
        .map_err(|error| format!("session line {number} is not JSON: {error}"))?;
    let members: HashMap<String, &RawValue> = serde_json::from_str(raw.get())
        .map_err(|error| format!("session line {number} is not a JSON object: {error}"))?;
    let id = match members.get("id") {
        Some(id) if id.get() != "null" => *id,
        _ => return Err(format!("session line {number} has no id")),
    };
    let method = match members
        .get("method")
        .map(|method| serde_json::from_str::<String>(method.get()))
    {
        Some(Ok(method)) if !method.is_empty() => method,
        _ => return Err(format!("session line {number} has no method")),
    };
    if method.starts_with(DIAGNOSTIC_PREFIX) && !DIAGNOSTIC_METHODS {
        let id: Value = serde_json::from_str(id.get()).map_err(|error| error.to_string())?;
        let refusal = serde_json::json!({"jsonrpc": "2.0", "id": id,
            "error": {"code": -32601, "message": refused_diagnostic(&method)}});
        return write_line(format!("{refusal}\n"));
    }
    let body = compact_line(raw.get())?;
    client.write_frame(body.trim_end_matches('\n').as_bytes())
}

/// Sends one diagnostic method with the parameters of --params and prints its result as a command does.
pub(crate) fn run_diagnostics(
    args: &[String],
    stdout: &mut dyn Write,
    options: &Options,
) -> Result<(), Error> {
    let a = parse_scoped_arguments(args, &["help"], &["config-dir", "params"])?;
    if a.flag("help") {
        writeln!(stdout, "{USAGE}").map_err(|error| error.to_string())?;
        return Ok(());
    }
    let method = a.positional(0, "METHOD")?;
    if a.positionals.len() > 1 {
        return Err(Error::Usage("diagnostics takes one METHOD".into()));
    }
    if !method.starts_with(DIAGNOSTIC_PREFIX) || method == DIAGNOSTIC_PREFIX {
        return Err(Error::Usage(format!(
            "METHOD must be a method of the prefix {DIAGNOSTIC_PREFIX}, not {method}"
        )));
    }
    if !DIAGNOSTIC_METHODS {
        return Err(Error::Usage(refused_diagnostic(&method)));
    }
    let params = match a.values.get("params") {
        None => None,
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(object @ Value::Object(_)) => Some(object),
            _ => return Err(Error::Usage("--params must be a JSON object".into())),
        },
    };
    let mut client = connect_to(&a.values, options)?;
    let sent = client.request(&method, params, &mut no_notify);
    let closed = client.close();
    let result = sent?;
    let out = indent(&result)?;
    stdout
        .write_all(out.as_bytes())
        .map_err(|error| error.to_string())?;
    closed.map_err(Error::Failed)
}
