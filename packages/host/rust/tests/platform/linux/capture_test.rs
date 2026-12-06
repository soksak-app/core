//! The still capture of the Linux module (src/platform/linux/capture.rs) against a real GTK window on the X server. The library
//! takes a still on a thread of its own and answers it through the capture_answered callback, while the main thread runs the
//! steps of the still.

use std::sync::mpsc;

use soksak_host_test_support::folder::Folder;

use super::gtk_window::{TestWindow, wait_until, wake};

/// The first eight bytes of every PNG file.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

// A still that a thread other than the main thread asks for writes the PNG image of the window while the main thread runs the
// main context, and its answer reaches the caller through capture_answered. A still on the main thread would wait for itself, so it
// is refused. The end of the token of a still ends its wait for the frame of a window that it redirects for the first time, also
// an end that came before the still.
// contract: recording.linux.still-off-the-main-thread
pub fn a_still_off_the_main_thread_writes_the_image_of_the_window() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let folder = Folder::new();
    let path = folder.path().join("window.png");
    let (sender, answer) = mpsc::channel();
    let (number, target) = (window.number(), path.to_string_lossy().into_owned());
    std::thread::spawn(move || {
        let result = platform.capture_still(number, &target, 1);
        // The main thread waits on the receiver until this send.
        sender
            .send(result)
            .expect("the main thread waits for the answer of the still");
        wake();
    });
    wait_until(|| answer.try_recv().ok())?;
    let image =
        std::fs::read(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
    if !image.starts_with(&PNG_SIGNATURE) {
        return Err(format!("{} is not a PNG image", path.display()));
    }
    match platform.capture_still(number, &folder.path().join("main.png").to_string_lossy(), 2) {
        Err(error) if error.contains("a still is taken off the main thread") => {}
        other => return Err(format!("a still on the main thread answered {other:?}")),
    }
    let fresh = TestWindow::shown(120, 40);
    platform.capture_begin_wait(3);
    platform.capture_end_wait(3, "the end of the check");
    let (sender, answer) = mpsc::channel();
    let (number, target) = (
        fresh.number(),
        folder
            .path()
            .join("ended.png")
            .to_string_lossy()
            .into_owned(),
    );
    std::thread::spawn(move || {
        let result = platform.capture_still(number, &target, 3);
        // The main thread waits on the receiver until this send.
        sender
            .send(result)
            .expect("the main thread waits for the answer of the still");
        wake();
    });
    match wait_until(|| answer.try_recv().ok()) {
        Err(error)
            if error
                == "still capture failed: still capture did not answer before the end of the check" =>
        {
            Ok(())
        }
        other => Err(format!("a still whose token ended answered {other:?}")),
    }
}

/// What the thread of the recording answers: the written frames and the missed stills, or the error of a call.
type Recorded = Result<(i32, i32), String>;

// A recording that a thread other than the main thread opens, starts and stops writes a frame of each still that its plan
// requested, stills.jsonl and display-link.json, while the main thread runs the main context; its counts follow the plan. An open
// on the main thread would wait for itself, so it is refused.
// contract: recording.linux.recording-off-the-main-thread
pub fn a_recording_off_the_main_thread_writes_the_frames_of_the_window() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let folder = Folder::new();
    let frames = folder.path().join("recording");
    std::fs::create_dir(&frames)
        .map_err(|error| format!("create {}: {error}", frames.display()))?;
    let (sender, answer) = mpsc::channel::<Recorded>();
    let (number, target) = (window.number(), frames.to_string_lossy().into_owned());
    std::thread::spawn(move || {
        let result = (|| {
            let before = platform.capture_clock()?;
            platform.capture_open(number, false)?;
            platform.capture_start(&target, 20.0, 0.0, 10, 1)?;
            let written = platform.capture_stop(0.0, 2)?;
            let after = platform.capture_clock()?;
            if after <= before {
                return Err(format!("the clock went from {before} ms to {after} ms"));
            }
            Ok((written, platform.capture_missed()?))
        })();
        // The main thread waits on the receiver until this send.
        sender
            .send(result)
            .expect("the main thread waits for the answer of the recording");
        wake();
    });
    let (written, missed) = wait_until(|| answer.try_recv().ok())?;
    if written < 1 || written + missed != 10 {
        return Err(format!(
            "the recording of 10 stills wrote {written} frames and missed {missed}"
        ));
    }
    for name in ["frame-0000.bgra", "stills.jsonl", "display-link.json"] {
        let path = frames.join(name);
        if !path.is_file() {
            return Err(format!("the recording wrote no {}", path.display()));
        }
    }
    match soksak_host::platform::current()?.capture_open(number, false) {
        Err(error) if error.contains("so it runs off the main thread") => Ok(()),
        other => Err(format!("an open on the main thread answered {other:?}")),
    }
}

// The list of the delivered notifications reaches each caller in the order of the calls through the diagnostic callback
// delivered_notifications of the library, after the notifications started on the session bus of the display run. The host posted
// no notification, so each list is empty.
// contract: recording.linux.delivered-notifications-in-call-order
pub fn each_list_of_the_delivered_notifications_reaches_its_caller() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    platform.start_notifications(Box::new(|_| {}))?;
    let (sender, answers) = mpsc::channel();
    for caller in ["first", "second"] {
        let sender = sender.clone();
        platform.delivered_notifications(Box::new(move |json| {
            sender
                .send((caller, json))
                .expect("the test waits for each list");
        }))?;
    }
    let first = wait_until(|| answers.try_recv().ok());
    let second = wait_until(|| answers.try_recv().ok());
    if first != ("first", "[]".to_string()) || second != ("second", "[]".to_string()) {
        return Err(format!("the lists answered {first:?} and {second:?}"));
    }
    Ok(())
}

// The hold of a new window keeps the next show of a window that is not mapped off the screen and reports the X window of that
// window to a wait off the main thread; the release puts the window on screen. A second hold while one is set is refused.
// contract: recording.linux.held-new-window
pub fn a_held_new_window_is_reported_and_released_through_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    platform.capture_hold_new_window()?;
    match platform.capture_hold_new_window() {
        Err(error)
            if error
                == "capture hold of a new window failed: a new window is already held for a recording" =>
            {}
        other => return Err(format!("a second hold answered {other:?}")),
    }
    let window = TestWindow::new(40, 40);
    platform.show_window(window.window)?;
    if window.mapped() {
        return Err("the held show mapped the window".into());
    }
    let (sender, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let result = platform.capture_wait_new_window(1);
        // The main thread waits on the receiver until this send.
        sender
            .send(result)
            .expect("the main thread waits for the answer of the wait");
        wake();
    });
    let number = wait_until(|| answer.try_recv().ok())?;
    if number != window.number() {
        return Err(format!(
            "the wait reported the window {number}, not the held window {}",
            window.number()
        ));
    }
    platform.capture_release_new_window();
    wait_until(|| window.mapped().then_some(()));
    Ok(())
}
