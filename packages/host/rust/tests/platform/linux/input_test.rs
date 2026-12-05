//! The input delivery and the window activation of the Linux module (src/platform/linux/input.rs) against real GTK windows on the
//! X server. The library answers a pointer delivery and an activation through the callbacks input_delivered and input_activated on
//! the main thread, which runs the main context until the answer arrives.

use std::sync::mpsc;

use soksak_host::platform::{Delivery, Handle, Key, Pointer};

use super::gtk_window::{TestWindow, wait_until};

/// The keyval of the character a (GDK_KEY_a).
const KEY_A: u32 = 0x61;

/// Delivers one pointer input of the pointer name to the window and waits for its answer.
fn pointer(window: usize, name: &str, phase: i32) -> Result<(Delivery, Option<Handle>), String> {
    let platform = soksak_host::platform::current()?;
    let (sender, answer) = mpsc::channel();
    let input = Pointer {
        pointer: name.to_string(),
        x: 40.0,
        y: 40.0,
        phase,
        button: 0,
        delta_x: 0.0,
        delta_y: 0.0,
        clicks: 1,
        activate: false,
    };
    platform.input_pointer(
        window,
        input,
        Box::new(move |delivery, view| {
            // The main thread waits on the receiver until this send.
            sender
                .send((delivery, view))
                .expect("the main thread waits for the answer of the input");
        }),
    )?;
    Ok(wait_until(|| answer.try_recv().ok()))
}

/// Activates the window and waits for the answer of the activation.
fn activate(window: usize) -> Result<Result<(), String>, String> {
    let platform = soksak_host::platform::current()?;
    let (sender, answer) = mpsc::channel();
    platform.input_activate(
        window,
        40.0,
        40.0,
        Box::new(move |result| {
            // The main thread waits on the receiver until this send.
            sender
                .send(result)
                .expect("the main thread waits for the answer of the activation");
        }),
    )?;
    Ok(wait_until(|| answer.try_recv().ok()))
}

// A press and a release of a shown window are delivered and answered through input_delivered without a web view, because the
// window holds none; a pointer name that is not of the declared form is refused with the reason of the library.
pub fn a_pointer_input_is_answered_through_its_callback() -> Result<(), String> {
    let window = TestWindow::shown(40, 40);
    for phase in [1, 3] {
        let answer = pointer(window.window, "main", phase)?;
        if answer != (Delivery::Delivered, None) {
            return Err(format!("the input of phase {phase} answered {answer:?}"));
        }
    }
    let refused = pointer(window.window, "Not A Name", 1)?;
    if refused
        != (
            Delivery::Rejected(
                "the pointer name is not 1 to 32 characters of a-z, 0-9 and -".to_string(),
            ),
            None,
        )
    {
        return Err(format!(
            "a pointer name of another form answered {refused:?}"
        ));
    }
    Ok(())
}

// The activation of a shown window makes it the virtual key window and answers through input_activated, and a window that is not
// shown is refused with the stage at which the activation stopped.
pub fn an_activation_is_answered_through_its_callback() -> Result<(), String> {
    let window = TestWindow::shown(40, 40);
    activate(window.window)??;
    if !window.active() {
        return Err("the window is not active after its activation".into());
    }
    window.hide();
    match activate(window.window)? {
        Err(error) if error.starts_with("the window did not become key") => Ok(()),
        other => Err(format!(
            "the activation of a hidden window answered {other:?}"
        )),
    }
}

// A key of a shown window makes it the virtual key window and is delivered to the window, which receives its key press; the end of
// the virtual key window makes the window inactive again, and a key of a window that is not shown is refused with its reason.
pub fn a_key_input_reaches_the_window() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let key = Key {
        key: "a".to_string(),
        text: None,
        modifiers: 0,
        down: true,
    };
    let delivery = platform.input_key(window.window, &key)?;
    if delivery != Delivery::Delivered {
        return Err(format!("the key answered {delivery:?}"));
    }
    wait_until(|| window.keys().contains(&KEY_A).then_some(()));
    platform.virtual_key_end("the check ends the virtual key window")?;
    wait_until(|| (!window.active()).then_some(()));
    let hidden = TestWindow::new(40, 40);
    // The refusal carries the reason that the library judged.
    match platform.input_key(hidden.window, &key)? {
        Delivery::Rejected(reason) if reason == "the window is not shown" => Ok(()),
        other => Err(format!("the key of a hidden window answered {other:?}")),
    }
}
