//! The keyboard input source of the Linux module (src/platform/linux/input_source.rs) against the library and the IBus daemon of
//! the display session, which the display run gives the test in IBUS_ADDRESS; the library answers a selection through the
//! diagnostic callback native_input_source_adopted on the main thread.

use std::sync::mpsc;

use soksak_host::platform::{InputSourceEnd, Platform};

use super::gtk_window::wait_until;

/// Starts a change through start and waits for its adoption, which the library delivers on the main thread.
fn adopt(
    start: impl FnOnce(Box<dyn Fn(Result<(), String>)>) -> InputSourceEnd,
) -> Result<(), String> {
    let (sender, answers) = mpsc::channel();
    let _end = start(Box::new(move |result| {
        sender.send(result).expect("the test waits")
    }));
    wait_until(|| answers.try_recv().ok())
}

fn expect_current(platform: &dyn Platform, role: Option<&str>, source: &str) -> Result<(), String> {
    let current = platform.input_source()?;
    if current != (role.map(str::to_owned), source.to_owned()) {
        return Err(format!(
            "the current input source is {current:?}, not {role:?} with {source}"
        ));
    }
    Ok(())
}

// A selection of each role makes its engine the global engine of IBus, a restoration selects the engine that a reply named, an
// engine that IBus does not know fails with its reason, and the end of a pending selection fails it with the held engine and the
// reason of the end.
// contract: platform.linux.input-source-role-goes-through-ibus
pub fn a_role_is_selected_and_read_back_through_ibus() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    for (role, engine) in [
        ("korean", "hangul"),
        ("japanese", "mozc-jp"),
        ("latin", "xkb:us::eng"),
    ] {
        adopt(|adopted| platform.select_input_source(role, adopted))
            .map_err(|error| format!("the selection of {role} failed: {error}"))?;
        expect_current(platform, Some(role), engine)?;
    }
    adopt(|adopted| platform.restore_input_source("hangul", adopted))
        .map_err(|error| format!("the restoration of hangul failed: {error}"))?;
    expect_current(platform, Some("korean"), "hangul")?;
    let unknown = adopt(|adopted| platform.restore_input_source("soksak-no-engine", adopted));
    if unknown != Err("selecting soksak-no-engine failed: IBus has no engine with this name".into())
    {
        return Err(format!(
            "the restoration of an unknown engine answered {unknown:?}"
        ));
    }
    let (sender, answers) = mpsc::channel();
    let end = platform.select_input_source(
        "latin",
        Box::new(move |result| sender.send(result).expect("the test waits")),
    );
    end("the test ended it");
    let ended = answers.try_recv();
    if ended
        != Ok(Err(
            "the key view's text input context holds hangul, not xkb:us::eng, before the test ended it".into(),
        ))
    {
        return Err(format!("the end of a pending selection answered {ended:?}"));
    }
    // The answer of IBus to the ended selection arrives before the answer of a later selection on the same connection, and calls
    // no second adoption.
    adopt(|adopted| platform.select_input_source("latin", adopted))
        .map_err(|error| format!("the selection after the end failed: {error}"))?;
    if let Ok(late) = answers.try_recv() {
        return Err(format!("the ended selection answered again: {late:?}"));
    }
    expect_current(platform, Some("latin"), "xkb:us::eng")
}
