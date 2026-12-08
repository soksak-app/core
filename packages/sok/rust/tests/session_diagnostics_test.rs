//! Checks `sok session` and `sok diagnostics` of a diagnostic build, which sends the methods of the prefix `diagnostics.` as any
//! other method (docs/spec/cli.md#session).
#![cfg(feature = "diagnostics")]

use std::process::Command;

use serde_json::Value;

#[path = "support/folder.rs"]
mod folder;

#[path = "support/case_player.rs"]
mod case_player;
#[path = "support/platform/system.rs"]
mod system;

#[path = "support/session.rs"]
mod session;

use case_player::play_case;
use session::relay_case;

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
#[test]
fn the_session_of_a_diagnostic_build_sends_a_diagnostic_method() {
    relay_case("sok-session-diagnostic-method");
}

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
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
