// The protocol state of the persistent service: the owned sessions of docs/spec/persistent-services.md#owned-session-messages that the
// secret session window check needs, and nothing more. It takes one line of one connection at a time and returns the lines to write.
//
// Service operations (docs/spec/persistent-services.md#service-transport): hello, sessions, retain, close-owner and shutdown.
// Surface messages `{surface, root, cids, body}` of an owner surface, by the `operation` of the body:
//   open {session: {creation}, plugin, size, params: {variable}, env?, deferred?, input?}
//                    opens a session of the owner, keyed by owner and creation: a repeated open answers the first reply. The child
//                    process starts at once, or at `start` for a deferred open. Answer: {session, creation}.
//   env {session, env}
//                    adds the variables to the environment of a deferred session that has not started; a variable replaces one of
//                    the same name. Answer: {session}.
//   start {session}  starts the child process of a deferred session. Answer: {session}, after the process wrote its line, so a read
//                    after the answer reads that line.
//   read {session}   the screen of the session: the lines that its child process wrote. Answer: {from, rows, cells, cursor}.
//   resize {session, size}
//                    Answer: {session, size}; the screen has no grid, so the size changes nothing else.
//   watch {session, enabled}
//                    Answer: {session, watching}; the screen sends no notification, because the check reads it.
//   end {session}    ends the child process and the session. Answer: {session, ended: true}.
// Any other operation, a ranged read included, is answered with an error. The child process writes one line with a digest of the
// variable that `params.variable` names (main.rs), so no screen, reply or record of the service holds a value of the environment;
// the service keeps the variables in its memory only until the child process starts, and no error names a value.
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Map, Value, json};

/// A connection of the socket.
pub type Conn = u64;

/// The bytes of the screen that a session keeps; the child process writes one line.
const SCREEN_LIMIT: usize = 64 * 1024;

/// The result of one line: the lines to write and whether the connection closes after them.
#[derive(Debug, Default)]
pub struct Handled {
    pub lines: Vec<Value>,
    pub close: bool,
}

/// The running child process of a session: its input, which the end closes, and the output that it wrote.
struct Process {
    child: Child,
    input: Option<ChildStdin>,
    screen: Arc<Mutex<Vec<u8>>>,
}

struct Session {
    id: String,
    client: String,
    owner: String,
    root: String,
    creation: String,
    plugin: String,
    size: Value,
    params: Value,
    input: Option<Value>,
    variable: String,
    /// The variables of the open and of each env message, kept in memory until the child process starts.
    env: Vec<(String, String)>,
    deferred: bool,
    process: Option<Process>,
}

pub struct Service {
    version: String,
    token: String,
    pid: u32,
    /// The executable that each child process runs.
    executable: PathBuf,
    /// The client (configuration directory) of each authenticated connection.
    clients: HashMap<Conn, String>,
    sessions: Vec<Session>,
    owner_closed: Vec<String>,
    shutdown: bool,
    next_session: u64,
}

fn text<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

fn reply(operation: &str, request: &Value, result: Result<Map<String, Value>, String>) -> Value {
    let mut line = Map::new();
    line.insert("operation".into(), json!(operation));
    line.insert("request".into(), request.clone());
    match result {
        Ok(fields) => {
            line.insert("ok".into(), json!(true));
            line.extend(fields);
        }
        Err(error) => {
            line.insert("ok".into(), json!(false));
            line.insert("error".into(), json!(error));
        }
    }
    Value::Object(line)
}

fn envelope(surface: &str, cids: &[Value], body: Value) -> Value {
    let mut line = Map::new();
    line.insert("surface".into(), json!(surface));
    if !cids.is_empty() {
        line.insert("cids".into(), json!(cids));
    }
    line.insert("body".into(), body);
    Value::Object(line)
}

/// A name of the session environment: a non-empty text without = or NUL.
fn variable_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('=') && !name.contains('\0')
}

/// The variables of an `env` member: a non-empty array of {name, value} texts. The errors name the index only, never a value.
fn variables(env: &Value) -> Result<Vec<(String, String)>, String> {
    let Some(items) = env.as_array().filter(|items| !items.is_empty()) else {
        return Err("env must be a non-empty array of {name, value}".into());
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let name = item.get("name").and_then(Value::as_str);
            let value = item.get("value").and_then(Value::as_str);
            match (name, value) {
                (Some(name), _) if !variable_name(name) => Err(format!(
                    "env[{index}] name must be a non-empty text without = or NUL"
                )),
                (Some(name), Some(value)) if !value.contains('\0') => {
                    Ok((name.to_string(), value.to_string()))
                }
                (Some(_), _) => Err(format!("env[{index}] value must be a text without NUL")),
                (None, _) => Err(format!(
                    "env[{index}] name must be a non-empty text without = or NUL"
                )),
            }
        })
        .collect()
}

/// A size `{width, height, scale}` of positive numbers.
fn checked_size(size: Option<&Value>) -> Result<Value, String> {
    let positive = |member: &str| {
        size.and_then(|size| size.get(member))
            .and_then(Value::as_f64)
            .is_some_and(|number| number > 0.0)
    };
    match size {
        Some(size) if positive("width") && positive("height") && positive("scale") => {
            Ok(size.clone())
        }
        _ => Err("size width, height and scale must be positive numbers".into()),
    }
}

/// Adds the variables to the list; a variable replaces one of the same name.
fn merge(env: &mut Vec<(String, String)>, added: Vec<(String, String)>) {
    for (name, value) in added {
        env.retain(|(existing, _)| *existing != name);
        env.push((name, value));
    }
}

impl Process {
    /// Starts the child process of a session with the variables added to the environment of the service, and a thread that keeps
    /// what the process writes as the screen of the session.
    fn start(
        executable: &Path,
        session: &str,
        variable: &str,
        env: &[(String, String)],
    ) -> Result<Process, String> {
        let mut child = Command::new(executable)
            .arg("--child")
            .arg(variable)
            .envs(env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("start the process of session {session}: {error}"))?;
        let input = child.stdin.take();
        let Some(output) = child.stdout.take() else {
            return Err(Process::failed(
                child,
                session,
                "the process has no output".into(),
            ));
        };
        // The start answers after the process wrote its line, so a read after the start reads the line without a wait.
        let mut output = BufReader::new(output);
        let mut line = Vec::new();
        match output.read_until(b'\n', &mut line) {
            Ok(_) if line.ends_with(b"\n") => {}
            Ok(_) => {
                return Err(Process::failed(
                    child,
                    session,
                    "the process ended before its line".into(),
                ));
            }
            Err(error) => {
                return Err(Process::failed(
                    child,
                    session,
                    format!("read its line: {error}"),
                ));
            }
        }
        let screen = Arc::new(Mutex::new(line));
        let kept = Arc::clone(&screen);
        let name = session.to_string();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                match output.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(count) => {
                        // default: a lock that a panicking thread poisoned still holds whole bytes.
                        let mut screen = kept.lock().unwrap_or_else(PoisonError::into_inner);
                        let room = SCREEN_LIMIT.saturating_sub(screen.len());
                        screen.extend_from_slice(&buffer[..count.min(room)]);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        crate::record("error", "screen", &format!("session {name}: {error}"));
                        break;
                    }
                }
            }
        });
        Ok(Process {
            child,
            input,
            screen,
        })
    }

    /// Ends a process whose start failed, reaps it and returns the failure of the start.
    fn failed(mut child: Child, session: &str, cause: String) -> String {
        let ended = child.kill().and_then(|()| child.wait());
        match ended {
            Ok(_) => format!("start the process of session {session}: {cause}"),
            Err(error) => {
                format!("start the process of session {session}: {cause}; end the process: {error}")
            }
        }
    }

    /// Ends the process by the end of its input and reaps it.
    fn close(&mut self) -> Result<(), String> {
        drop(self.input.take());
        let pid = self.child.id();
        let status = self
            .child
            .wait()
            .map_err(|error| format!("wait for session process {pid}: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("session process {pid} ended with {status}"))
        }
    }

    /// The screen: the lines that the process wrote, the last one where the cursor stands.
    fn read(&self) -> Value {
        // default: a lock that a panicking thread poisoned still holds whole bytes.
        let bytes = self
            .screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let text = String::from_utf8_lossy(&bytes).replace('\r', "");
        let rows: Vec<&str> = text.split('\n').collect();
        let cells: Vec<Value> = rows
            .iter()
            .map(|row| {
                Value::Array(
                    row.chars()
                        .map(|ch| {
                            json!({"ch": ch.to_string(), "width": 1, "bold": false, "italic": false, "underline": false,
                                "inverse": false, "dim": false})
                        })
                        .collect(),
                )
            })
            .collect();
        let row = rows.len() - 1;
        let column = rows[row].chars().count();
        json!({"from": 0, "rows": rows, "cells": cells, "cursor": {"row": row, "column": column}})
    }
}

impl Session {
    fn started(&self) -> bool {
        self.process.is_some()
    }

    fn entry(&self) -> Value {
        let mut entry = json!({
            "session": self.id,
            "surface": self.owner,
            "root": self.root,
            "creation": self.creation,
            "size": self.size,
            "plugin": self.plugin,
            "program": null,
            "params": self.params,
            "deferred": self.deferred,
            "started": self.started(),
        });
        if let (Some(input), Some(object)) = (&self.input, entry.as_object_mut()) {
            object.insert("input".into(), input.clone());
        }
        entry
    }

    fn close(&mut self) -> Result<(), String> {
        self.env.clear();
        match self.process.take() {
            Some(mut process) => process.close(),
            None => Ok(()),
        }
    }
}

impl Service {
    pub fn new(version: String, token: String, pid: u32, executable: PathBuf) -> Service {
        Service {
            version,
            token,
            pid,
            executable,
            clients: HashMap::new(),
            sessions: Vec::new(),
            owner_closed: Vec::new(),
            shutdown: false,
            next_session: 0,
        }
    }

    /// Handles one line that the connection sent.
    pub fn line(&mut self, conn: Conn, line: &str) -> Handled {
        let value: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(error) => return refuse(format!("invalid message: {error}")),
        };
        let Some(object) = value.as_object() else {
            return refuse("invalid message: not a JSON object".into());
        };
        let Some(client) = self.clients.get(&conn).cloned() else {
            return self.hello(conn, object);
        };
        let request = object.get("request").cloned().unwrap_or(Value::Null);
        let lines = match text(object, "operation") {
            Some("sessions") => vec![reply("sessions", &request, Ok(self.list(&client)))],
            Some("retain") => vec![reply("retained", &request, self.retain(&client, object))],
            Some("close-owner") => vec![reply("closed-owner", &request, self.close_owner(&client))],
            Some("shutdown") => vec![reply("shutdown", &request, self.accept_shutdown(&client))],
            Some(other) => {
                return refuse(format!("operation {other} is not a service operation"));
            }
            None => vec![self.surface_message(&client, object)],
        };
        Handled {
            lines,
            close: false,
        }
    }

    fn hello(&mut self, conn: Conn, object: &Map<String, Value>) -> Handled {
        let refused = |error: &str| Handled {
            lines: vec![json!({"operation": "hello", "ok": false, "error": error})],
            close: true,
        };
        if text(object, "operation") != Some("hello") {
            return refused("the first message is hello");
        }
        if object.get("protocol").and_then(Value::as_u64) != Some(1) {
            return refused("protocol must be 1");
        }
        if text(object, "token") != Some(self.token.as_str()) {
            return refused("authentication failed");
        }
        let Some(client) = text(object, "client").filter(|client| !client.is_empty()) else {
            return refused("hello names no client");
        };
        self.clients.insert(conn, client.to_string());
        // A new client process of the configuration directory owns sessions again until its own owner close.
        self.owner_closed.retain(|closed| closed != client);
        crate::record(
            "info",
            "connection",
            &format!("service {} connection {conn} authenticated", self.pid),
        );
        Handled {
            lines: vec![
                json!({"operation": "hello", "protocol": 1, "version": self.version, "ok": true}),
            ],
            close: false,
        }
    }

    /// The end of a connection detaches it and keeps its sessions. The value tells whether the service exits now.
    pub fn connection_closed(&mut self, conn: Conn) -> bool {
        self.clients.remove(&conn);
        self.shutdown && self.clients.is_empty()
    }

    fn list(&self, client: &str) -> Map<String, Value> {
        let sessions: Vec<Value> = self
            .sessions
            .iter()
            .filter(|session| session.client == client)
            .map(Session::entry)
            .collect();
        let mut fields = Map::new();
        fields.insert("sessions".into(), Value::Array(sessions));
        fields
    }

    /// Closes the sessions of the client that keep does not keep, every one even when another fails, and returns the number closed
    /// or the failures.
    fn close_where(
        &mut self,
        client: Option<&str>,
        keep: impl Fn(&Session) -> bool,
    ) -> Result<usize, String> {
        let mut closed = 0;
        let mut failures = Vec::new();
        let mut kept = Vec::new();
        for mut session in std::mem::take(&mut self.sessions) {
            if client.is_some_and(|client| session.client != client) || keep(&session) {
                kept.push(session);
                continue;
            }
            match session.close() {
                Ok(()) => closed += 1,
                Err(error) => failures.push(format!("{}: {error}", session.id)),
            }
        }
        self.sessions = kept;
        if failures.is_empty() {
            Ok(closed)
        } else {
            Err(failures.join("; "))
        }
    }

    fn retain(
        &mut self,
        client: &str,
        object: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let Some(entries) = object.get("surfaces").and_then(Value::as_array) else {
            return Err("retain has no surfaces".into());
        };
        let mut listed = Vec::new();
        for entry in entries {
            match (
                entry.get("surface").and_then(Value::as_str),
                entry.get("root").and_then(Value::as_str),
            ) {
                (Some(surface), Some(root)) => listed.push((surface.to_string(), root.to_string())),
                _ => return Err(format!("retain entry {entry} has no surface and root")),
            }
        }
        let closed = self.close_where(Some(client), |session| {
            listed
                .iter()
                .any(|(surface, root)| *surface == session.owner && *root == session.root)
        })?;
        let mut fields = Map::new();
        fields.insert("closed".into(), json!(closed));
        Ok(fields)
    }

    fn close_owner(&mut self, client: &str) -> Result<Map<String, Value>, String> {
        let result = self.close_where(Some(client), |_| false);
        if !self.owner_closed.iter().any(|closed| closed == client) {
            self.owner_closed.push(client.to_string());
        }
        result.map(|_| Map::new())
    }

    fn accept_shutdown(&mut self, client: &str) -> Result<Map<String, Value>, String> {
        if !self.owner_closed.iter().any(|closed| closed == client) {
            return Err("shutdown is accepted only after close-owner".into());
        }
        self.shutdown = true;
        Ok(Map::new())
    }

    /// Closes every session at the exit of the service and returns the failures.
    pub fn close_all(&mut self) -> Vec<String> {
        match self.close_where(None, |_| false) {
            Ok(_) => Vec::new(),
            Err(failures) => vec![failures],
        }
    }

    fn surface_message(&mut self, client: &str, object: &Map<String, Value>) -> Value {
        let Some(surface) = text(object, "surface").filter(|surface| !surface.is_empty()) else {
            return json!({"surface": "", "body": {"error": "a surface message has no surface"}});
        };
        let surface = surface.to_string();
        let cids: Vec<Value> = object
            .get("cids")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if object.get("closed") == Some(&Value::Bool(true)) {
            return match self.close_where(Some(client), |session| session.owner != surface) {
                Ok(_) => json!({"surface": surface, "closed": true}),
                Err(error) => json!({"surface": surface, "closed": true, "error": error}),
            };
        }
        let root = text(object, "root").unwrap_or_default().to_string();
        let body = match object.get("body").and_then(Value::as_object) {
            Some(body) => match self.request(client, &surface, &root, body) {
                Ok(reply) => reply,
                Err(error) => json!({"error": error}),
            },
            None => json!({"error": "the body is not an object"}),
        };
        envelope(&surface, &cids, body)
    }

    /// The index of the session that the body names, refused for a session that is not open or of another owner.
    fn owned(
        &self,
        client: &str,
        surface: &str,
        body: &Map<String, Value>,
    ) -> Result<usize, String> {
        let Some(id) = text(body, "session").filter(|id| !id.is_empty()) else {
            return Err("the request names no session".into());
        };
        let Some(index) = self
            .sessions
            .iter()
            .position(|session| session.client == client && session.id == id)
        else {
            return Err(format!("session {id} is not open"));
        };
        if self.sessions[index].owner != surface {
            return Err(format!("surface {surface} does not own session {id}"));
        }
        Ok(index)
    }

    fn request(
        &mut self,
        client: &str,
        surface: &str,
        root: &str,
        body: &Map<String, Value>,
    ) -> Result<Value, String> {
        let operation = text(body, "operation").unwrap_or_default();
        if operation == "open" {
            return self.open(client, surface, root, body);
        }
        let index = self.owned(client, surface, body)?;
        let session = &mut self.sessions[index];
        let id = session.id.clone();
        match operation {
            "env" => {
                if !session.deferred {
                    return Err(format!("session {id} is not deferred"));
                }
                if session.started() {
                    return Err(format!("session {id} has started"));
                }
                let added = variables(body.get("env").unwrap_or(&Value::Null))?;
                merge(&mut session.env, added);
                Ok(json!({"session": id}))
            }
            "start" => {
                if !session.deferred {
                    return Err(format!("session {id} is not deferred"));
                }
                if session.started() {
                    return Err(format!("session {id} has started"));
                }
                let process =
                    Process::start(&self.executable, &id, &session.variable, &session.env)?;
                session.env.clear();
                session.process = Some(process);
                Ok(json!({"session": id}))
            }
            "read" => {
                if body.contains_key("from") || body.contains_key("count") {
                    return Err("secretprobe answers no ranged read".into());
                }
                match &session.process {
                    Some(process) => Ok(process.read()),
                    None => Err(format!("session {id} has not started")),
                }
            }
            "resize" => {
                session.size = checked_size(body.get("size"))?;
                Ok(json!({"session": id, "size": session.size}))
            }
            "watch" => match body.get("enabled").and_then(Value::as_bool) {
                Some(enabled) => Ok(json!({"session": id, "watching": enabled})),
                None => Err("watch requires boolean enabled".into()),
            },
            "end" => {
                let mut session = self.sessions.remove(index);
                session.close()?;
                Ok(json!({"session": id, "ended": true}))
            }
            other => Err(format!("secretprobe answers no operation {other:?}")),
        }
    }

    fn open(
        &mut self,
        client: &str,
        surface: &str,
        root: &str,
        body: &Map<String, Value>,
    ) -> Result<Value, String> {
        let Some(creation) = body
            .get("session")
            .and_then(|session| session.get("creation"))
            .and_then(Value::as_str)
            .filter(|creation| !creation.is_empty())
        else {
            return Err("open requires session.creation, a non-empty text".into());
        };
        if let Some(session) = self.sessions.iter().find(|session| {
            session.client == client && session.owner == surface && session.creation == creation
        }) {
            return Ok(json!({"session": session.id, "creation": creation}));
        }
        let Some(plugin) = text(body, "plugin").filter(|plugin| !plugin.is_empty()) else {
            return Err("open requires plugin, a non-empty text".into());
        };
        let size = checked_size(body.get("size"))?;
        let params = body.get("params").cloned().unwrap_or(Value::Null);
        let Some(variable) = params
            .get("variable")
            .and_then(Value::as_str)
            .filter(|variable| variable_name(variable))
        else {
            return Err("open requires params.variable, a name of the session environment".into());
        };
        let variable = variable.to_string();
        let env = match body.get("env") {
            Some(env) => variables(env)?,
            None => Vec::new(),
        };
        let deferred = match body.get("deferred") {
            None => false,
            Some(Value::Bool(deferred)) => *deferred,
            Some(_) => return Err("deferred must be a boolean".into()),
        };
        self.next_session += 1;
        let id = format!("secretprobe-{}-{}", self.pid, self.next_session);
        let mut session = Session {
            id: id.clone(),
            client: client.to_string(),
            owner: surface.to_string(),
            root: root.to_string(),
            creation: creation.to_string(),
            plugin: plugin.to_string(),
            size,
            params,
            input: body.get("input").cloned(),
            variable,
            env,
            deferred,
            process: None,
        };
        if !deferred {
            session.process = Some(Process::start(
                &self.executable,
                &id,
                &session.variable,
                &session.env,
            )?);
            session.env.clear();
        }
        self.sessions.push(session);
        Ok(json!({"session": id, "creation": creation}))
    }
}

fn refuse(error: String) -> Handled {
    crate::record("error", "connection", &error);
    Handled {
        lines: vec![json!({"operation": "error", "ok": false, "error": error})],
        close: true,
    }
}
