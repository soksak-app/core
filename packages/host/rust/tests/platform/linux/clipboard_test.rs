//! The clipboard of the Linux module (src/platform/linux/clipboard.rs) against the native library on the X server.

use soksak_host::platform::ClipboardValue;

// A text that the platform writes is read back as text, and the clipboard of a text has no PNG and no file URLs.
// contract: platform.linux.clipboard-goes-through-the-library
pub fn a_written_text_is_read_back_from_the_clipboard() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    platform.clipboard_write_text("클립보드 text")?;
    match platform.clipboard_read("text")? {
        ClipboardValue::Text(text) if text == "클립보드 text" => {}
        other => return Err(format!("the written text was read as {other:?}")),
    }
    for kind in ["png", "fileURLs"] {
        match platform.clipboard_read(kind)? {
            ClipboardValue::Absent => {}
            other => return Err(format!("the clipboard of a text has {kind} {other:?}")),
        }
    }
    match platform.clipboard_read("rtf") {
        Err(error) if error == "unsupported clipboard type rtf" => Ok(()),
        other => Err(format!("an unknown type was read as {other:?}")),
    }
}
