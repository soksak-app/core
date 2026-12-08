//! Checks `sok session` and `sok diagnostics` of the sok that is not a diagnostic build, which sends no method of the prefix
//! `diagnostics.` (docs/spec/cli.md#session).
#![cfg(not(feature = "diagnostics"))]

use std::process::Command;

#[path = "support/folder.rs"]
mod folder;

#[path = "support/case_player.rs"]
mod case_player;
#[path = "support/platform/system.rs"]
mod system;

#[path = "support/session.rs"]
mod session;

use case_player::play_case;
use session::Session;

// contract: cli.session.diagnostic-methods-only-in-diagnostic-builds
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
