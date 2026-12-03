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
// is refused.
pub fn a_still_off_the_main_thread_writes_the_image_of_the_window() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let folder = Folder::new();
    let path = folder.path().join("window.png");
    let (sender, answer) = mpsc::channel();
    let (number, target) = (window.number(), path.to_string_lossy().into_owned());
    std::thread::spawn(move || {
        let result = platform.capture_still(number, &target);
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
    match platform.capture_still(number, &folder.path().join("main.png").to_string_lossy()) {
        Err(error) if error.contains("a still is taken off the main thread") => Ok(()),
        other => Err(format!("a still on the main thread answered {other:?}")),
    }
}
