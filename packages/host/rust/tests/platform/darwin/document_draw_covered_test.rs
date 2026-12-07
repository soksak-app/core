//! The covered drawing of the document regions of the macOS module (src/platform/darwin/document.rs) against the native library on
//! a real window.

use crate::titled_window::TitledWindow;

// The covered drawing of a window starts and ends through the library, and the library refuses a missing window.
// contract: platform.darwin.covered-drawing-answers-the-library
pub fn the_covered_drawing_answers_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TitledWindow::new()?;
    platform.draw_documents_covered(window.handle(), true)?;
    platform.draw_documents_covered(window.handle(), false)?;
    match platform.draw_documents_covered(0, true) {
        Err(error)
            if error
                == "a document region of the window cannot change its drawing while the window is occluded" =>
        {
            Ok(())
        }
        answer => Err(format!("a missing window answered {answer:?}")),
    }
}
