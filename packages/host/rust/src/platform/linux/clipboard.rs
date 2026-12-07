//! The clipboard of the native library (host_api_clipboard.h): the X selection CLIPBOARD through GtkClipboard. Each call runs on
//! the main thread, and each answer is a JSON text of the library.

use std::ffi::{CStr, CString, c_char, c_void};

use base64::Engine;
use serde_json::Value;

use super::super::ClipboardValue;

unsafe extern "C" {
    fn main_sp_clipboard_open(name: *const c_char) -> *mut c_void;
    fn main_sp_clipboard_close(clipboard: *mut c_void);
    fn main_sp_clipboard_read_text(clipboard: *mut c_void) -> *mut c_char;
    fn main_sp_clipboard_write_text(clipboard: *mut c_void, text: *const c_char) -> *mut c_char;
    fn main_sp_clipboard_read_png(clipboard: *mut c_void) -> *mut c_char;
    fn main_sp_clipboard_read_file_urls(clipboard: *mut c_void) -> *mut c_char;
}

fn response(pointer: *mut c_char) -> Result<Value, String> {
    if pointer.is_null() {
        return Err("clipboard native call returned null".into());
    }
    // SAFETY: the library answers a NUL-terminated text that the caller frees with free.
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .map(str::to_owned);
    // SAFETY: the text was allocated by the library with malloc and is not used after this call.
    unsafe { libc::free(pointer.cast()) };
    let text = text.map_err(|e| format!("clipboard response is not UTF-8: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("invalid clipboard response: {e}"))
}

fn with_clipboard<T>(work: impl FnOnce(*mut c_void) -> Result<T, String>) -> Result<T, String> {
    // SAFETY: a NULL name opens the clipboard of the person.
    let clipboard = unsafe { main_sp_clipboard_open(std::ptr::null()) };
    if clipboard.is_null() {
        return Err("cannot open system clipboard".into());
    }
    let result = work(clipboard);
    // SAFETY: the clipboard was opened above and is not used after this call.
    unsafe { main_sp_clipboard_close(clipboard) };
    result
}

fn error_text(value: &Value) -> Result<String, String> {
    value
        .get("error")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("clipboard error without its text: {value}"))
}

fn parse_read(value: Value, kind: &str) -> Result<ClipboardValue, String> {
    match value.get("status").and_then(Value::as_str) {
        Some("absent") => Ok(ClipboardValue::Absent),
        Some("error") => Err(error_text(&value)?),
        Some("ok") => match kind {
            "text" => Ok(ClipboardValue::Text(
                value
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or("clipboard text is missing")?
                    .into(),
            )),
            "png" => {
                let encoded = value
                    .get("base64")
                    .and_then(Value::as_str)
                    .ok_or("clipboard PNG is missing")?;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .map_err(|e| e.to_string())?;
                if bytes.len() > 16 * 1024 * 1024 {
                    return Err("clipboard PNG exceeds 16 MiB".into());
                }
                Ok(ClipboardValue::Png(bytes))
            }
            "fileURLs" => Ok(ClipboardValue::FileUrls(
                value
                    .get("urls")
                    .and_then(Value::as_array)
                    .ok_or("clipboard file URLs are missing")?
                    .iter()
                    .map(|url| {
                        url.as_str()
                            .map(str::to_owned)
                            .ok_or("clipboard file URL is invalid")
                    })
                    .collect::<Result<_, _>>()?,
            )),
            _ => Err(format!("unsupported clipboard type {kind}")),
        },
        _ => Err(format!("invalid clipboard status: {value}")),
    }
}

/// Reads the clipboard of the person as text, png or fileURLs.
pub fn read(kind: &str) -> Result<ClipboardValue, String> {
    let value = with_clipboard(|clipboard| {
        // SAFETY: the clipboard is open during the call.
        let pointer = match kind {
            "text" => unsafe { main_sp_clipboard_read_text(clipboard) },
            "png" => unsafe { main_sp_clipboard_read_png(clipboard) },
            "fileURLs" => unsafe { main_sp_clipboard_read_file_urls(clipboard) },
            _ => return Err(format!("unsupported clipboard type {kind}")),
        };
        response(pointer)
    })?;
    parse_read(value, kind)
}

/// Writes text to the clipboard of the person.
pub fn write_text(text: &str) -> Result<(), String> {
    let text =
        CString::new(text).map_err(|_| "clipboard text holds a NUL character".to_string())?;
    let value = with_clipboard(|clipboard| {
        // SAFETY: the clipboard is open and the text lives during the call, which copies it.
        response(unsafe { main_sp_clipboard_write_text(clipboard, text.as_ptr()) })
    })?;
    match value.get("status").and_then(Value::as_str) {
        Some("ok") => Ok(()),
        Some("error") => Err(error_text(&value)?),
        _ => Err(format!("clipboard write was not accepted: {value}")),
    }
}
