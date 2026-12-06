//! Checks `sok session` and `sok diagnostics` (docs/spec/cli.md#session) over real pipes of the built sok, with the case player as
//! the endpoint. The session writes the send steps of the case as lines and reads the reply and notify steps of the case as lines.

use std::io::{BufRead, BufReader, Lines, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::Value;

#[path = "support/folder.rs"]
mod folder;

#[path = "support/case_player.rs"]
mod case_player;

use case_player::{CasePlayer, play_case};

/// One `sok session` process of a test.
struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Session {
    fn start(player: &CasePlayer) -> Session {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sok"));
        command
            .args(["session", "--config-dir", &player.dir()])
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(path) = std::env::var_os("PATH") {
            command.env("PATH", path);
        }
        let mut child = command.spawn().expect("start sok session");
        let stdin = child.stdin.take();
        let lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
        let mut session = Session {
            child,
            stdin,
            lines,
        };
        // The first line tells that the connection is open and names the process of endpoint.json, which the case player writes
        // with the pid of the test process.
        let connected = session.read();
        assert_eq!(connected["method"], "session.connected", "{connected}");
        assert!(connected.get("id").is_none(), "{connected}");
        assert_eq!(
            connected["params"]["pid"],
            std::process::id(),
            "{connected}"
        );
        assert!(connected["params"]["address"].is_string(), "{connected}");
        session
    }

    fn write(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("the standard input is open");
        writeln!(stdin, "{line}").expect("write to sok session");
    }

    /// Returns the next line of the standard output decoded. The read ends with the line or with the end of the output.
    fn read(&mut self) -> Value {
        let line = self
            .lines
            .next()
            .expect("sok session ended its output")
            .expect("read the output of sok session");
        serde_json::from_str(&line)
            .unwrap_or_else(|_| panic!("sok session wrote a line that is no JSON value: {line:?}"))
    }

    /// Closes the standard input and returns the exit status and the standard error of sok.
    fn end(mut self) -> (i32, String) {
        drop(self.stdin.take());
        if let Some(line) = self.lines.next() {
            panic!("sok session wrote the line {line:?} after the case");
        }
        let output = self.child.wait_with_output().expect("wait for sok session");
        (
            output.status.code().expect("an exit status"),
            String::from_utf8(output.stderr).expect("the standard error is text"),
        )
    }
}

/// Returns the lines that the client of the case sends and the values of the lines that the host sends, in order; a variable of a
/// host frame takes its example.
fn case_lines(name: &str) -> (Vec<String>, Vec<Value>) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|folder| folder.join("docs/spec/cases/endpoint"))
        .find(|folder| folder.is_dir())
        .expect("docs/spec/cases/endpoint of the repository");
    let text =
        std::fs::read_to_string(directory.join(format!("{name}.json"))).expect("read the case");
    let case: Value = serde_json::from_str(&text).expect("the case is JSON");
    let examples = case["variables"].clone();
    fn bind(value: &Value, examples: &Value) -> Value {
        match value {
            Value::String(text) if text.starts_with('$') => examples[&text[1..]]["example"].clone(),
            Value::Array(items) => {
                Value::Array(items.iter().map(|item| bind(item, examples)).collect())
            }
            Value::Object(members) => Value::Object(
                members
                    .iter()
                    .map(|(key, item)| (key.clone(), bind(item, examples)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    let (mut sends, mut answers) = (Vec::new(), Vec::new());
    for step in case["steps"].as_array().expect("steps") {
        if let Some(send) = step.get("send") {
            sends.push(send.to_string());
        } else if let Some(answer) = step.get("reply").or_else(|| step.get("notify")) {
            answers.push(bind(answer, &examples));
        }
    }
    (sends, answers)
}

/// Writes the send steps of the case to a session and checks that it answers the reply and notify steps of the case in order.
fn relay_case(name: &str) {
    let player = play_case(name);
    let (sends, answers) = case_lines(name);
    let mut session = Session::start(&player);
    for line in &sends {
        session.write(line);
    }
    for (number, want) in answers.iter().enumerate() {
        let got = session.read();
        assert_eq!(&got, want, "line {} of sok session", number + 1);
    }
    let (code, stderr) = session.end();
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(player.connection_count(), 1);
}

// contract: cli.session.relays-requests-and-answers
#[test]
fn the_session_relays_the_requests_and_the_answers_of_one_connection() {
    relay_case("sok-session-relay");
}

// contract: cli.session.rejects-a-malformed-line
#[test]
fn a_malformed_line_ends_the_session() {
    for (line, reason) in [
        ("not json", "session line 2 is not JSON"),
        ("[1]", "session line 2 is not a JSON object"),
        (
            r#"{"jsonrpc":"2.0","method":"windows.list"}"#,
            "session line 2 has no id",
        ),
        (
            r#"{"jsonrpc":"2.0","id":null,"method":"windows.list"}"#,
            "session line 2 has no id",
        ),
        (
            r#"{"jsonrpc":"2.0","id":2}"#,
            "session line 2 has no method",
        ),
    ] {
        let player = play_case("no-request");
        let mut session = Session::start(&player);
        session.write("");
        session.write(line);
        let (code, stderr) = session.end();
        assert!(
            code == 1 && stderr.starts_with(&format!("sok: {reason}")),
            "{line}: status {code}, standard error {stderr:?}"
        );
        assert!(
            player.methods().is_empty(),
            "{line}: {:?}",
            player.methods()
        );
    }
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
#[cfg(not(feature = "diagnostics"))]
#[test]
fn the_session_of_a_regular_build_refuses_a_diagnostic_method() {
    let player = play_case("no-request");
    let mut session = Session::start(&player);
    session.write(
        r#"{"jsonrpc":"2.0","id":"d1","method":"diagnostics.capture.still","params":{"window":"main"}}"#,
    );
    assert_eq!(
        session.read(),
        serde_json::json!({"jsonrpc": "2.0", "id": "d1", "error": {
            "code": -32601, "message": "diagnostics.capture.still needs a diagnostic build of sok"}})
    );
    let (code, stderr) = session.end();
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert!(player.methods().is_empty(), "{:?}", player.methods());
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
#[cfg(not(feature = "diagnostics"))]
#[test]
fn the_diagnostics_command_of_a_regular_build_is_a_usage_error() {
    let player = play_case("no-request");
    let output = Command::new(env!("CARGO_BIN_EXE_sok"))
        .args([
            "diagnostics",
            "diagnostics.capture.still",
            "--params",
            r#"{"window":"main"}"#,
            "--config-dir",
            &player.dir(),
        ])
        .output()
        .expect("run sok diagnostics");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(output.stdout.is_empty());
    assert!(
        stderr.starts_with("sok: diagnostics.capture.still needs a diagnostic build of sok\n"),
        "{stderr}"
    );
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
#[cfg(feature = "diagnostics")]
#[test]
fn the_session_of_a_diagnostic_build_sends_a_diagnostic_method() {
    relay_case("sok-session-diagnostic-method");
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
#[cfg(feature = "diagnostics")]
#[test]
fn the_diagnostics_command_sends_the_method_with_its_params() {
    let player = play_case("sok-session-diagnostic-method");
    let output = Command::new(env!("CARGO_BIN_EXE_sok"))
        .args([
            "diagnostics",
            "diagnostics.capture.still",
            "--params",
            r#"{"window":"main"}"#,
            "--config-dir",
            &player.dir(),
        ])
        .output()
        .expect("run sok diagnostics");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let result: Value = serde_json::from_slice(&output.stdout).expect("the result is JSON");
    assert_eq!(Some(result["path"].clone()), player.variable("$path"));
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
#[cfg(feature = "diagnostics")]
#[test]
fn the_diagnostics_command_takes_only_a_diagnostic_method_and_an_object() {
    for args in [
        vec!["diagnostics", "windows.list"],
        vec!["diagnostics", "diagnostics."],
        vec![
            "diagnostics",
            "diagnostics.capture.still",
            "--params",
            "[1]",
        ],
        vec![
            "diagnostics",
            "diagnostics.capture.still",
            "--params",
            "null",
        ],
        vec!["diagnostics"],
    ] {
        let folder = folder::Folder::new("sok-diagnostics");
        let dir = folder.path().display().to_string();
        let output = Command::new(env!("CARGO_BIN_EXE_sok"))
            .args(&args)
            .args(["--config-dir", &dir])
            .output()
            .expect("run sok diagnostics");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}
