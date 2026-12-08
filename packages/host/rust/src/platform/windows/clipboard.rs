//! The clipboard of the person through the clipboard functions of user32 (docs/spec/hosts.md#windows-state): a read of text is
//! CF_UNICODETEXT, of png the format registered as PNG and of fileURLs the paths of CF_HDROP as the file URLs of a file drop, and a
//! write of text puts CF_UNICODETEXT. The conversions of the bytes of each format are functions of data, which the tests judge; the
//! system calls only move those bytes.

use ::windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use ::windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use ::windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use ::windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use ::windows::core::w;

use super::super::ClipboardValue;
use super::file_drop::file_url;

/// The largest PNG of a read, as on the other systems.
pub(super) const PNG_LIMIT: usize = 16 * 1024 * 1024;
/// The size of DROPFILES: pFiles, the point pt, fNC and fWide.
pub(super) const DROP_FILES_HEADER: usize = 20;

/// The text of the units of CF_UNICODETEXT up to the first NUL.
pub(super) fn clipboard_text(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        // default: a text without a terminating NUL ends at the end of its units.
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// The wide units of the little-endian bytes of data; an odd last byte is no unit.
fn wide_units(data: &[u8]) -> Vec<u16> {
    data.as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect()
}

/// The units of CF_UNICODETEXT for text, with the NUL that ends them; a text with a NUL is refused.
pub(super) fn text_units(text: &str) -> Result<Vec<u16>, String> {
    if text.contains('\0') {
        return Err("clipboard text holds a NUL character".into());
    }
    Ok(text.encode_utf16().chain([0]).collect())
}

/// The PNG of the clipboard, refused above the limit.
pub(super) fn clipboard_png(data: Vec<u8>) -> Result<Vec<u8>, String> {
    if data.len() > PNG_LIMIT {
        return Err("clipboard PNG exceeds 16 MiB".into());
    }
    Ok(data)
}

/// The paths of a DROPFILES as the file URLs of a file drop (file_url of file_drop.rs). The paths start at pFiles and are wide
/// texts, each ended by a NUL, with a second NUL after the last.
pub(super) fn drop_file_urls(data: &[u8]) -> Result<Vec<String>, String> {
    if data.len() < DROP_FILES_HEADER {
        return Err("the file list of the clipboard is shorter than its header".into());
    }
    let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    let offset = word(0) as usize;
    if word(16) == 0 {
        return Err("the file list of the clipboard does not hold wide characters".into());
    }
    if offset < DROP_FILES_HEADER || offset > data.len() {
        return Err("the file list of the clipboard starts outside its data".into());
    }
    let units = wide_units(&data[offset..]);
    let mut urls = Vec::new();
    let mut start = 0;
    for (i, &unit) in units.iter().enumerate() {
        if unit != 0 {
            continue;
        }
        if i == start {
            return Ok(urls);
        }
        let path = std::path::PathBuf::from(String::from_utf16_lossy(&units[start..i]));
        if !path.exists() {
            return Err(format!(
                "the path {} of the clipboard does not exist",
                path.display()
            ));
        }
        urls.push(file_url(&path)?);
        start = i + 1;
    }
    Err("the file list of the clipboard has no end".into())
}

/// The error of the last system call of this thread, named by the call.
fn system_error(call: &str) -> String {
    format!("{call}: {}", ::windows::core::Error::from_thread())
}

/// Runs work on the clipboard opened for owner, which is none for a read, and closes it; a failed close is the error of a work
/// that succeeded.
fn with_clipboard<T>(
    owner: Option<HWND>,
    work: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    // SAFETY: the owner is a window of this thread or none.
    unsafe { OpenClipboard(owner) }.map_err(|e| format!("OpenClipboard: {e}"))?;
    let result = work();
    // SAFETY: the clipboard was opened above on this thread.
    let closed = unsafe { CloseClipboard() }.map_err(|e| format!("CloseClipboard: {e}"));
    let value = result?;
    closed?;
    Ok(value)
}

/// Unlocks memory that this thread locked once. GlobalUnlock answers FALSE with no error when the lock count reaches zero, which is
/// its success.
fn unlock(memory: HGLOBAL) -> Result<(), String> {
    // SAFETY: the memory was locked by the caller.
    match unsafe { GlobalUnlock(memory) } {
        Err(e) if e.code().is_err() => Err(format!("GlobalUnlock: {e}")),
        _ => Ok(()),
    }
}

/// The bytes of the global memory of the format of the open clipboard, or None when it holds none.
fn clipboard_bytes(format: u32) -> Result<Option<Vec<u8>>, String> {
    // SAFETY: the caller opened the clipboard on this thread.
    if unsafe { IsClipboardFormatAvailable(format) }.is_err() {
        return Ok(None);
    }
    // SAFETY: as above, and the system owns the handle that it answers.
    let handle =
        unsafe { GetClipboardData(format) }.map_err(|e| format!("GetClipboardData: {e}"))?;
    let memory = HGLOBAL(handle.0);
    // SAFETY: the handle is the global memory of the format, which stays while the clipboard is open.
    let size = unsafe { GlobalSize(memory) };
    if size == 0 {
        return Err(system_error("GlobalSize"));
    }
    // SAFETY: as above; the lock is released below.
    let base = unsafe { GlobalLock(memory) };
    if base.is_null() {
        return Err(system_error("GlobalLock"));
    }
    // SAFETY: the locked memory holds size bytes.
    let data = unsafe { std::slice::from_raw_parts(base.cast::<u8>(), size) }.to_vec();
    unlock(memory)?;
    Ok(Some(data))
}

/// Reads the clipboard of the person as text, png or fileURLs.
pub fn read(kind: &str) -> Result<ClipboardValue, String> {
    let format = match kind {
        "text" => u32::from(CF_UNICODETEXT.0),
        // SAFETY: the name is a static wide text.
        "png" => match unsafe { RegisterClipboardFormatW(w!("PNG")) } {
            0 => return Err(system_error("RegisterClipboardFormatW")),
            registered => registered,
        },
        "fileURLs" => u32::from(CF_HDROP.0),
        _ => return Err(format!("unsupported clipboard type {kind}")),
    };
    let Some(data) = with_clipboard(None, || clipboard_bytes(format))? else {
        return Ok(ClipboardValue::Absent);
    };
    Ok(match kind {
        "text" => ClipboardValue::Text(clipboard_text(&wide_units(&data))),
        "png" => ClipboardValue::Png(clipboard_png(data)?),
        _ => ClipboardValue::FileUrls(drop_file_urls(&data)?),
    })
}

/// The global memory of the units of a text, which the caller gives to the system or frees.
fn text_memory(units: &[u16]) -> Result<HGLOBAL, String> {
    // SAFETY: the size is the size of the units.
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(units)) }
        .map_err(|e| format!("GlobalAlloc: {e}"))?;
    // SAFETY: the memory was allocated above.
    let base = unsafe { GlobalLock(memory) };
    let filled = if base.is_null() {
        Err(system_error("GlobalLock"))
    } else {
        // SAFETY: the locked memory holds the units.
        unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), base.cast::<u16>(), units.len()) };
        unlock(memory)
    };
    match filled {
        Ok(()) => Ok(memory),
        Err(error) => Err(free(memory, error)),
    }
}

/// Frees memory that the system does not own and answers error, with the failure of the free when it fails.
fn free(memory: HGLOBAL, error: String) -> String {
    // SAFETY: the memory was allocated by this module and not given to the system.
    match unsafe { GlobalFree(Some(memory)) } {
        Ok(_) => error,
        Err(e) => format!("{error}; GlobalFree: {e}"),
    }
}

/// Writes text to the clipboard of the person. Windows refuses SetClipboardData to a process that opened the clipboard without a
/// window, so the write opens it with a message-only window, which it creates and destroys on this thread.
pub fn write_text(text: &str) -> Result<(), String> {
    let units = text_units(text)?;
    // SAFETY: STATIC is a class of the system, and a message-only window has no parent other than HWND_MESSAGE.
    let owner = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    }
    .map_err(|e| format!("clipboard write: CreateWindowExW of the message-only window: {e}"))?;
    let written = with_clipboard(Some(owner), || {
        // SAFETY: the clipboard is open on this thread for the owner.
        unsafe { EmptyClipboard() }.map_err(|e| format!("EmptyClipboard: {e}"))?;
        let memory = text_memory(&units)?;
        // SAFETY: as above; the system owns the memory after SetClipboardData succeeded.
        unsafe { SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(memory.0))) }
            .map(|_| ())
            .map_err(|e| free(memory, format!("SetClipboardData: {e}")))
    });
    // SAFETY: the window was created above on this thread and is destroyed once.
    let destroyed = unsafe { DestroyWindow(owner) }.map_err(|e| format!("DestroyWindow: {e}"));
    written.map_err(|error| format!("clipboard write: {error}"))?;
    destroyed.map_err(|error| format!("clipboard write: {error}"))
}

#[cfg(test)]
#[path = "clipboard_test.rs"]
mod tests;
