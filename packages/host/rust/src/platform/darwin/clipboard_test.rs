//! The clipboard of the macOS module (clipboard.rs) against the answers of the native library. The library reads and writes the
//! clipboard of the person, which a test does not change, so the test gives the module the answers of the library.

use serde_json::json;

use super::super::ClipboardValue;
use super::clipboard::{parse_read, write_status, write_text};

// A read answers the value of the requested kind, or no value when the clipboard holds none of that kind, and the refusal of the
// library; a write answers the result of the library, and a text with a NUL character is refused before the library.
// contract: platform.darwin.clipboard-goes-through-the-library
#[test]
fn the_clipboard_answers_the_values_of_the_library() {
    assert_eq!(
        parse_read(json!({"status": "ok", "text": "copied"}), "text"),
        Ok(ClipboardValue::Text("copied".into()))
    );
    assert_eq!(
        parse_read(json!({"status": "ok", "base64": "iVBORw=="}), "png"),
        Ok(ClipboardValue::Png(vec![0x89, b'P', b'N', b'G']))
    );
    assert_eq!(
        parse_read(
            json!({"status": "ok", "urls": ["file:///a", "file:///b"]}),
            "fileURLs"
        ),
        Ok(ClipboardValue::FileUrls(vec![
            "file:///a".into(),
            "file:///b".into()
        ]))
    );
    assert_eq!(
        parse_read(json!({"status": "absent"}), "png"),
        Ok(ClipboardValue::Absent)
    );
    assert_eq!(
        parse_read(
            json!({"status": "error", "error": "the pasteboard refused"}),
            "text"
        ),
        Err("the pasteboard refused".into())
    );
    assert_eq!(write_status(json!({"status": "ok"})), Ok(()));
    assert_eq!(
        write_status(json!({"status": "error", "error": "the pasteboard refused"})),
        Err("the pasteboard refused".into())
    );
    assert_eq!(
        write_text("a\0b"),
        Err("clipboard text holds a NUL character".into())
    );
}
