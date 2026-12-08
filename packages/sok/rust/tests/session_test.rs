//! Checks `sok session` and `sok diagnostics` (docs/spec/cli.md#session) over real pipes of the built sok, with the case player as
//! the endpoint. The session writes the send steps of the case as lines and reads the reply and notify steps of the case as lines.

#[path = "support/folder.rs"]
mod folder;

#[path = "support/case_player.rs"]
mod case_player;
#[path = "support/platform/system.rs"]
mod system;

#[path = "support/session.rs"]
mod session;

use case_player::play_case;
use session::{Session, relay_case};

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
