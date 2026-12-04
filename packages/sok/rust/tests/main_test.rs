//! Checks the executable sok: it runs the command of its arguments with the record of the tool and exits with its status
//! (docs/spec/cli.md).

use std::process::Command;

#[path = "support/folder.rs"]
mod folder;

use folder::Folder;

fn sok(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_sok"))
        .args(args)
        .env_remove("SOKSAK_CONFIG_DIR")
        .output()
        .expect("run sok");
    (
        output.status.code().expect("sok ended with an exit status"),
        String::from_utf8(output.stdout).expect("stdout is UTF-8"),
        String::from_utf8(output.stderr).expect("stderr is UTF-8"),
    )
}

// The help of sok is the usage text on the standard output with exit status 0.
// contract: cli.usage.help-prints-the-usage
#[test]
fn the_help_of_sok_is_the_usage_text() {
    let config = Folder::new("main-help");
    let config_dir = config.path().display().to_string();
    let (status, stdout, stderr) = sok(&["--config-dir", &config_dir, "--help"]);
    assert_eq!(status, 0, "stderr={stderr:?}");
    assert!(
        stdout.starts_with("usage: sok <command> [options]\n"),
        "stdout={stdout:?}"
    );
}

// A command that sok does not know is a usage error with exit status 2, and the run is recorded in the event file of the
// configuration directory that the arguments name. The policy file of the directory stores every level, so the command event,
// which the default policy does not store, is in the file.
// contract: cli.usage.unknown-command-exits-2, cli.log.applies-the-policy-file
#[test]
fn an_unknown_command_exits_with_the_usage_status_and_is_recorded() {
    let config = Folder::new("main-unknown");
    std::fs::write(
        config.path().join("log-policy.json"),
        r#"{"schema":1,"classes":{"lifecycle":"trace","input":"trace","call":"trace","io":"trace","frame":"trace"}}"#,
    )
    .expect("log-policy.json");
    let config_dir = config.path().display().to_string();
    let (status, stdout, stderr) = sok(&["--config-dir", &config_dir, "nothing"]);
    assert_eq!(status, 2, "stderr={stderr:?}");
    assert!(stdout.is_empty(), "stdout={stdout:?}");
    assert!(
        stderr.starts_with("sok: unknown command: nothing\nusage: sok <command> [options]\n"),
        "stderr={stderr:?}"
    );
    let logs: Vec<_> = std::fs::read_dir(config.path().join("logs"))
        .expect("logs folder")
        .map(|entry| entry.expect("log entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("sok-") && name.ends_with(".jsonl"))
        })
        .collect();
    assert_eq!(logs.len(), 1, "event files {logs:?}");
    let events = std::fs::read_to_string(&logs[0]).expect("event file");
    let command = events
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("event line"))
        .find(|event| event["event"] == "sok.command")
        .unwrap_or_else(|| panic!("no sok.command event in {events}"));
    assert_eq!(command["fields"]["name"], "nothing");
    assert_eq!(command["fields"]["status"], 2);
    assert_eq!(command["fields"]["ok"], false);
}
