//! The window object counts of the macOS module (src/platform/darwin/window_objects.rs) against the library, which answers each
//! wait on the main thread.

use std::sync::mpsc;

use soksak_host::platform::WindowObjects;
use soksak_host_test_support::platform::surface_drawing::{handle_event, wait_until};

// A wait without expected counts answers the count of now, which holds no object while the test made no window composition, and
// the end of a wait for a count that does not come answers that count with reached false.
// contract: platform.darwin.window-object-wait-answers-the-counts-or-its-own-end
pub fn a_count_wait_answers_the_count_or_its_own_end() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // The library queues the event of a wait on the application object, which an application has before it counts; the first
    // handled event makes it in the test process.
    handle_event()?;
    let (sender, answers) = mpsc::channel();
    let now = sender.clone();
    let _ = platform.window_objects_when(
        None,
        Box::new(move |counts, reached| {
            now.send(("now", counts, reached)).expect("the test waits")
        }),
    )?;
    let answer = wait_until(|| answers.try_recv().ok())?;
    if answer != ("now", WindowObjects::default(), true) {
        return Err(format!(
            "a wait without expected counts answered {answer:?}"
        ));
    }
    let unreachable = WindowObjects {
        window_compositions: 5,
        ..WindowObjects::default()
    };
    let end = platform.window_objects_when(
        Some(unreachable),
        Box::new(move |counts, reached| {
            sender
                .send(("ended", counts, reached))
                .expect("the test waits")
        }),
    )?;
    end();
    let answer = wait_until(|| answers.try_recv().ok())?;
    if answer != ("ended", WindowObjects::default(), false) {
        return Err(format!(
            "the end of a wait for a count that does not come answered {answer:?}"
        ));
    }
    Ok(())
}
