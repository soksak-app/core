//! Connects to the local endpoint of the running application (docs/spec/endpoint.md) and sends JSON-RPC requests. A frame is
//! a 4-byte big-endian length followed by a UTF-8 JSON body.

use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::platform;

/// The maximum length of a frame body.
pub const MAX_FRAME_LENGTH: usize = 16 * 1024 * 1024;

/// The endpoint.json of the configuration folder.
pub struct Endpoint {
    pub address: String,
    pub pid: i32,
}

/// The reason a request failed. A JSON-RPC error that the endpoint returned has a code.
#[derive(Clone, Debug)]
pub enum Failure {
    Endpoint { code: i64, message: String },
    Other(String),
}

impl Failure {
    /// The reason of a failure that refuses the request itself, or None: the answer that a requester receives for its own fault or
    /// for a request that came early, which is no failure of the application (docs/spec/logging.md#entrances): params that the
    /// method refuses (-32602), a name that nothing declares (1001), a declared name that no owner has registered yet (1002), and a
    /// process of no surface (1014).
    pub fn refusal_reason(&self) -> Option<&'static str> {
        match self {
            Failure::Endpoint { code: -32602, .. } => Some("invalid-params"),
            Failure::Endpoint { code: 1001, .. } => Some("unknown-name"),
            Failure::Endpoint { code: 1002, .. } => Some("not-registered"),
            Failure::Endpoint { code: 1014, .. } => Some("process-of-no-surface"),
            _ => None,
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Endpoint { code, message } => write!(f, "{message} ({code})"),
            Failure::Other(message) => f.write_str(message),
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Other(message)
    }
}

/// Reads endpoint.json of config_dir and checks that its transport belongs to this platform and that its process is running.
pub fn read_endpoint(config_dir: &Path) -> Result<Endpoint, String> {
    read_running_endpoint(config_dir)?
}

/// Reads endpoint.json of config_dir as read_endpoint does, and returns the inner error, the text that names the file, when the
/// directory names no running application: endpoint.json does not exist, or its process is not running.
pub fn read_running_endpoint(config_dir: &Path) -> Result<Result<Endpoint, String>, String> {
    let file = config_dir.join("endpoint.json");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(Err(format!(
                "{} does not exist; the application is not running",
                file.display()
            )));
        }
        Err(error) => return Err(crate::files::file_error(file.display(), &error)),
    };
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("{} is not valid JSON: {error}", file.display()))?;
    let address = value["address"]
        .as_str()
        .filter(|address| !address.is_empty());
    let pid = value["pid"].as_i64().filter(|pid| *pid > 0);
    let (Some(address), Some(pid)) = (address, pid) else {
        return Err(format!("{} has no address or pid", file.display()));
    };
    // default: a file without a transport reads as an empty transport and is rejected below. The text matches the Go implementation.
    let transport = value["transport"].as_str().unwrap_or("");
    let (expected, connections) = platform::current()?.endpoint_transport();
    if transport != expected {
        return Err(format!(
            "{} has transport {transport}; this command line connects to {connections}",
            file.display()
        ));
    }
    let pid =
        i32::try_from(pid).map_err(|_| format!("{} has no address or pid", file.display()))?;
    if platform::current()?.process_running(pid).is_err() {
        return Ok(Err(format!(
            "{} names process {pid}, which is not running",
            file.display()
        )));
    }
    Ok(Ok(Endpoint {
        address: address.to_string(),
        pid,
    }))
}

/// One connection to the endpoint. It sends requests one at a time, waits for each response, and passes notifications that arrive in between to notify.
pub struct Client {
    stream: Box<dyn platform::Connection>,
    next_id: u64,
}

/// One message that the endpoint sent.
pub struct Message {
    pub id: Option<u64>,
    pub method: Option<String>,
    pub params: Option<Box<RawValue>>,
    pub result: Option<Box<RawValue>>,
    pub error: Option<(i64, String)>,
}

impl Client {
    /// Connects to the address of the endpoint.
    pub fn dial(endpoint: &Endpoint) -> Result<Client, String> {
        let stream = platform::current()?.connect(&endpoint.address)?;
        Ok(Client { stream, next_id: 1 })
    }

    /// Returns a function that closes the connection. It lets another thread end a read.
    pub fn closer(&self) -> Result<Box<dyn Fn() -> Result<(), String> + Send>, String> {
        self.stream.closer()
    }

    /// Closes the connection and returns the result.
    pub fn close(self) -> Result<(), String> {
        self.stream.close()
    }

    fn write(&mut self, message: &impl Serialize) -> Result<(), String> {
        let body = crate::json_write::write_json(message).map_err(|error| error.to_string())?;
        self.write_frame(&body)
    }

    /// Writes body, one JSON message, as one frame.
    pub fn write_frame(&mut self, body: &[u8]) -> Result<(), String> {
        if body.len() > MAX_FRAME_LENGTH {
            return Err(format!(
                "frame length {} exceeds limit {MAX_FRAME_LENGTH}",
                body.len()
            ));
        }
        let mut frame = (body.len() as u32).to_be_bytes().to_vec();
        frame.extend_from_slice(body);
        self.stream
            .write_all(&frame)
            .map_err(|error| format!("endpoint connection failed: {error}"))
    }

    fn next_message(&mut self) -> Result<Message, String> {
        read_message(&mut self.stream)
    }

    /// Returns the reading half of the connection: a thread reads the answers and notifications with it while requests of other
    /// threads are written through `send` (docs/spec/cli.md#mcp-server).
    pub fn reader(&self) -> Result<Reader, String> {
        Ok(Reader {
            stream: self.stream.try_clone()?,
        })
    }

    /// Writes the request `method` with the id that the caller chose, without waiting for its answer, which the `Reader` of the
    /// connection reads. params is any JSON value; raw values of an agent's call keep their text, such as the text of a number
    /// (docs/spec/cli.md#mcp-server).
    pub fn send<P: Serialize>(
        &mut self,
        id: u64,
        method: &str,
        params: Option<P>,
    ) -> Result<(), String> {
        /// A request frame; its members are written in the order of their names.
        #[derive(Serialize)]
        struct Request<'a, P> {
            id: u64,
            jsonrpc: &'static str,
            method: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            params: Option<P>,
        }
        self.write(&Request {
            id,
            jsonrpc: "2.0",
            method,
            params,
        })
    }

    /// Sends the method and returns the result as the original JSON. The result is null when there is none.
    pub fn request(
        &mut self,
        method: &str,
        params: Option<Value>,
        notify: &mut dyn FnMut(&str, &RawValue) -> Result<(), String>,
    ) -> Result<String, Failure> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(id, method, params)?;
        loop {
            let message = self.next_message()?;
            let Some(answer) = message.id else {
                if let (Some(method), Some(params)) =
                    (message.method.as_deref(), message.params.as_deref())
                {
                    notify(method, params)?;
                }
                continue;
            };
            if answer != id {
                return Err(Failure::Other(format!(
                    "endpoint answered request {answer} while {id} was pending"
                )));
            }
            if let Some((code, message)) = message.error {
                return Err(Failure::Endpoint { code, message });
            }
            return Ok(message
                .result
                .map(|result| result.get().to_string())
                // default: a response without a result is a command without a result, and its output is null (docs/spec/cli.md).
                .unwrap_or_else(|| "null".into()));
        }
    }

    /// Passes notifications to notify until the connection closes. The return value is the reason the connection ended.
    pub fn listen(
        &mut self,
        notify: &mut dyn FnMut(&str, &RawValue) -> Result<(), String>,
    ) -> String {
        loop {
            let message = match self.next_message() {
                Ok(message) => message,
                Err(error) => return error,
            };
            if let Some(id) = message.id {
                return format!("endpoint sent an answer to request {id} that is not pending");
            }
            if let (Some(method), Some(params)) =
                (message.method.as_deref(), message.params.as_deref())
                && let Err(error) = notify(method, params)
            {
                return error;
            }
        }
    }
}

/// The reading half of a connection that `Client::reader` returns.
pub struct Reader {
    stream: Box<dyn platform::Connection>,
}

impl Reader {
    /// Reads the next message. When the connection is closed, it returns the error "endpoint connection closed".
    pub fn next_message(&mut self) -> Result<Message, String> {
        read_message(&mut self.stream)
    }

    /// Reads the body of the next frame. When the connection is closed, it returns the error "endpoint connection closed".
    pub fn next_frame(&mut self) -> Result<Vec<u8>, String> {
        read_frame(&mut self.stream)
    }

    /// Closes this handle of the connection and returns the result.
    pub fn close(self) -> Result<(), String> {
        self.stream.close()
    }
}

/// Reads one frame of the stream and parses it into a message.
fn read_message(stream: &mut dyn Read) -> Result<Message, String> {
    parse_frame(&read_frame(stream)?)
}

/// Reads the body of one frame of the stream.
fn read_frame(stream: &mut dyn Read) -> Result<Vec<u8>, String> {
    let mut header = [0u8; 4];
    if let Err(error) = stream.read_exact(&mut header) {
        return Err(if error.kind() == ErrorKind::UnexpectedEof {
            "endpoint connection closed".into()
        } else {
            format!("endpoint connection failed: {error}")
        });
    }
    let length = u32::from_be_bytes(header) as usize;
    if length > MAX_FRAME_LENGTH {
        return Err(format!(
            "invalid frame from endpoint: frame length {length} exceeds limit {MAX_FRAME_LENGTH}"
        ));
    }
    let mut body = vec![0u8; length];
    stream
        .read_exact(&mut body)
        .map_err(|_| "endpoint connection closed".to_string())?;
    Ok(body)
}

/// Parses the body of one frame of the endpoint into a message.
pub fn parse_frame(body: &[u8]) -> Result<Message, String> {
    let raw: std::collections::HashMap<String, Box<RawValue>> = serde_json::from_slice(body)
        .map_err(|error| format!("invalid frame from endpoint: {error}"))?;
    let id = raw
        .get("id")
        .map(|value| value.get().parse::<u64>())
        .transpose()
        .map_err(|_| "invalid frame from endpoint: id is not a number".to_string())?;
    let method = raw
        .get("method")
        .map(|value| serde_json::from_str::<String>(value.get()))
        .transpose()
        .map_err(|error| format!("invalid frame from endpoint: {error}"))?;
    let error = match raw.get("error") {
        None => None,
        Some(value) => {
            let error: Value =
                serde_json::from_str(value.get()).map_err(|error| error.to_string())?;
            // default: a JSON-RPC error without a message is reported with an empty message and code.
            let code = error["code"]
                .as_i64()
                .ok_or("invalid frame from endpoint: error has no code")?;
            let message = error["message"]
                .as_str()
                .ok_or("invalid frame from endpoint: error has no message")?
                .to_string();
            Some((code, message))
        }
    };
    let mut raw = raw;
    Ok(Message {
        id,
        method,
        params: raw.remove("params"),
        result: raw.remove("result"),
        error,
    })
}

#[cfg(test)]
#[path = "endpoint_test.rs"]
mod tests;
