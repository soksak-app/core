//! Checks the start of the Tauri application (main.rs): an invalid argument ends the process with status 2 and its error on the
//! standard error before a window opens (docs/spec/hosts.md#application-arguments).

use std::process::Command;

// An argument that the application does not know ends it with status 2 and the error that names the argument.
#[test]
fn an_unknown_argument_ends_the_application_with_status_two() {
    let output = Command::new(env!("CARGO_BIN_EXE_sok-tauriv2"))
        .arg("--no-such-argument")
        .output()
        .expect("the application starts");
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "the application wrote {text:?}"
    );
    assert!(
        text.contains("unknown argument --no-such-argument"),
        "the application wrote {text:?}, want the error that names the argument"
    );
}
