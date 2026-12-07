//! The viewport marker of the document regions of the macOS module (src/platform/darwin/document.rs) against the native library.

use soksak_host::platform::DocumentViewportMarker;

// The stop of the marker without a document answers the color and the width of the border that the library writes, and the start
// without a document answers the refusal of the library.
// contract: platform.darwin.viewport-marker-answers-the-library
pub fn the_viewport_marker_answers_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let stopped = platform.document_viewport_marker(None, false);
    let want = DocumentViewportMarker {
        enabled: false,
        color: [0, 255, 255],
        border_width_pt: 2.0,
    };
    if stopped != Ok(want) {
        return Err(format!("the stop without a document answered {stopped:?}"));
    }
    let started = platform.document_viewport_marker(None, true);
    if started
        != Err(
            "document viewport marker failed: the document view is required to enable the viewport marker"
                .to_string(),
        )
    {
        return Err(format!("the start without a document answered {started:?}"));
    }
    Ok(())
}
