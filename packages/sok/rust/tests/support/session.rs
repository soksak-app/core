//! The `sok session` process of a test and the lines of an endpoint case (docs/spec/cli.md#session), shared by the session tests of
//! the regular and the diagnostic build, which are separate crates. A crate that uses only some of them leaves the others unused.

#![allow(dead_code)]

use std::io::{BufRead, BufReader, Lines, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::Value;

use super::case_player::{CasePlayer, play_case};

/// One `sok session` process of a test.
pub struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Session {
    pub fn start(player: &CasePlayer) -> Session {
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

    pub fn write(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("the standard input is open");
        writeln!(stdin, "{line}").expect("write to sok session");
    }

    /// Returns the next line of the standard output decoded. The read ends with the line or with the end of the output.
    pub fn read(&mut self) -> Value {
        let line = self
            .lines
            .next()
            .expect("sok session ended its output")
            .expect("read the output of sok session");
        serde_json::from_str(&line)
            .unwrap_or_else(|_| panic!("sok session wrote a line that is no JSON value: {line:?}"))
    }

    /// Closes the standard input and returns the exit status and the standard error of sok.
    pub fn end(mut self) -> (i32, String) {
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
pub fn case_lines(name: &str) -> (Vec<String>, Vec<Value>) {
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
pub fn relay_case(name: &str) {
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
