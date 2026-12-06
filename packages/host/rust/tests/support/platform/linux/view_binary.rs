//! The scenarios of tests/view_binary_test.rs on Linux: the binary store of a view on the real platform. The window and its main web
//! view come from the native test interface (surface_drawing.rs), and the view is a document region of the shared native library on
//! a surface of that window.

use soksak_host::clipboard::{ViewReadResponse, persist_view_png_at, put_view_png};
use soksak_host::documents::{Documents, VIEW_NAME, put_view_binary_of, take_view_binary_of};
use soksak_host::platform::{self, ClipboardValue, DocumentOptions, Platform};

use super::surface_drawing::{self, MainWindow};
use crate::folder::Folder;
use crate::main_thread::{self, MainTest};

/// A 1x1 RGBA PNG: its signature and IHDR, which the persist checks, and the bytes that follow.
const VIEW_PNG: [u8; 33] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];

const NOT_STORED: &str = "the binary id is not stored";

/// The real view of the test: the documents of a window whose surface probe-surface holds the view, on a real window with its main
/// page. The view, the surface and the window close, the data store ends and the native test interface ends its child processes
/// when the value is dropped.
struct Probe {
    platform: &'static dyn Platform,
    documents: Documents,
    window: Option<MainWindow>,
    surface: usize,
    view: usize,
    folder: Folder,
}

impl Probe {
    /// Creates the window with its loaded main page on the main thread, and the surface and the view.
    fn new() -> Result<Probe, String> {
        let platform = platform::current()?;
        let (window, _) = surface_drawing::create_main_window(500.0, 400.0, "main-page.html")?;
        let surface = match platform.create_surface(window.address()) {
            Ok(surface) => surface,
            Err(error) => {
                return Err(match surface_drawing::close_window(window) {
                    Ok(()) => error,
                    Err(closed) => format!("{error}; the window was not closed: {closed}"),
                });
            }
        };
        let folder = Folder::new();
        let mut probe = Probe {
            platform,
            documents: Documents::default(),
            window: Some(window),
            surface,
            view: 0,
            folder,
        };
        let path = probe.folder.path().to_string_lossy().into_owned();
        probe.view = platform.create_document(
            surface,
            DocumentOptions {
                directory: &path,
                folder: &path,
                plugin: "probe",
                label: "probe",
                channel: Some(""),
                shares_process: false,
            },
            Box::new(|_| {}),
        )?;
        let key = ("probe-surface".to_string(), VIEW_NAME.to_string());
        probe.documents.reserve(&key)?;
        probe.documents.set(&key, probe.view);
        Ok(probe)
    }

    fn put(&self, bytes: &[u8]) -> Result<String, String> {
        put_view_binary_of(
            &self.documents,
            "probe-surface",
            bytes,
            "image/png",
            |handle, bytes, kind| self.platform.put_document_binary(handle, bytes, kind),
        )
    }

    fn take(&self, surface: &str, id: &str) -> Result<Vec<u8>, String> {
        take_view_binary_of(&self.documents, surface, id, |handle, id| {
            self.platform.take_document_binary(handle, id)
        })
    }

    fn read(&self, value: ClipboardValue) -> Result<ViewReadResponse, String> {
        put_view_png(
            &self.documents,
            "probe-surface",
            value,
            |handle, bytes, kind| self.platform.put_document_binary(handle, bytes, kind),
        )
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let mut failures = Vec::new();
        if self.view != 0
            && let Err(error) = self.platform.close_document(self.view)
        {
            failures.push(format!("close the view: {error}"));
        }
        if let Err(error) = self.platform.close_surface(self.surface) {
            failures.push(format!("close the surface: {error}"));
        }
        if let Some(window) = self.window.take()
            && let Err(error) = surface_drawing::close_window(window)
        {
            failures.push(format!("close the window: {error}"));
        }
        // The closes queue the release of the natives on the UI thread; the store ends after that work ran, and before the folder
        // is removed, which happens when the folder field drops after this function.
        surface_drawing::drain_ui_queue();
        if let Err(error) = surface_drawing::end_document_store(self.folder.text()) {
            failures.push(format!("end the data store: {error}"));
        }
        if let Err(error) = surface_drawing::end_native_test() {
            failures.push(format!("end the native test interface: {error}"));
        }
        if failures.is_empty() {
            return;
        }
        let message = failures.join("; ");
        // A panic during the unwinding of a failed assertion aborts the process, so that case reports on stderr.
        if std::thread::panicking() {
            eprintln!("{message}");
        } else {
            panic!("{message}");
        }
    }
}

fn is_id(text: &str) -> bool {
    text.len() == 32
}

// contract: documents.binary.view-take-releases-id
fn a_view_take_returns_the_bytes_of_the_id_and_releases_it() -> Result<(), String> {
    let probe = Probe::new()?;
    let id = probe.put(b"png-bytes")?;
    let taken = probe.take("probe-surface", &id);
    if taken != Ok(b"png-bytes".to_vec()) {
        return Err(format!(
            "the take returned {taken:?}, want the stored bytes"
        ));
    }
    let again = probe.take("probe-surface", &id);
    if again != Err(NOT_STORED.to_string()) {
        return Err(format!(
            "a second take returned {again:?}, want the native error text"
        ));
    }
    Ok(())
}

// contract: documents.binary.view-put-mints-id
fn a_view_put_stores_the_bytes_under_the_minted_id() -> Result<(), String> {
    let probe = Probe::new()?;
    let first = probe.put(b"png-bytes")?;
    let second = probe.put(b"other-bytes")?;
    if !is_id(&first) || !is_id(&second) || first == second {
        return Err(format!(
            "the puts returned {first:?} and {second:?}, want two different minted ids of 32 characters"
        ));
    }
    if probe.take("probe-surface", &first) != Ok(b"png-bytes".to_vec()) {
        return Err("the take of the first id did not return the bytes of the first put".into());
    }
    if probe.take("probe-surface", &second) != Ok(b"other-bytes".to_vec()) {
        return Err("the take of the second id did not return the bytes of the second put".into());
    }
    let empty = probe.put(b"");
    if empty != Err("the put holds no bytes".to_string()) {
        return Err(format!(
            "an empty put returned {empty:?}, want the native error text"
        ));
    }
    Ok(())
}

// contract: documents.binary.view-errors
fn a_view_binary_of_a_surface_without_a_view_gives_the_surface_error() -> Result<(), String> {
    let probe = Probe::new()?;
    let id = probe.put(b"png-bytes")?;
    let refusal = "surface \"other-surface\" has no view".to_string();
    let taken = probe.take("other-surface", &id);
    if taken != Err(refusal.clone()) {
        return Err(format!(
            "a take of a surface without a view returned {taken:?}"
        ));
    }
    let put = put_view_binary_of(
        &probe.documents,
        "other-surface",
        b"png-bytes",
        "image/png",
        |handle, bytes, kind| probe.platform.put_document_binary(handle, bytes, kind),
    );
    if put != Err(refusal) {
        return Err(format!(
            "a put of a surface without a view returned {put:?}"
        ));
    }
    if probe.take("probe-surface", &id) != Ok(b"png-bytes".to_vec()) {
        return Err("the store changed: the id put before did not return its bytes".into());
    }
    let again = probe.take("probe-surface", &id);
    if again != Err(NOT_STORED.to_string()) {
        return Err(format!(
            "a second take returned {again:?}: the refusals put an id into the store"
        ));
    }
    Ok(())
}

// contract: clipboard.view.read-png-puts-binary
fn a_view_png_read_puts_the_clipboard_png_into_the_view_store() -> Result<(), String> {
    let probe = Probe::new()?;
    let answer = probe.read(ClipboardValue::Png(VIEW_PNG.to_vec()))?;
    let id = match &answer {
        ViewReadResponse {
            present: true,
            kind: "png",
            binary: Some(id),
        } if is_id(id) => id.clone(),
        other => {
            return Err(format!(
                "the read answered {other:?}, want a present PNG with the id of the put"
            ));
        }
    };
    if probe.take("probe-surface", &id) != Ok(VIEW_PNG.to_vec()) {
        return Err("the store does not hold the clipboard PNG under the id".into());
    }
    let absent = probe.read(ClipboardValue::Absent)?;
    if (absent
        != ViewReadResponse {
            present: false,
            kind: "png",
            binary: None,
        })
    {
        return Err(format!(
            "the read of a clipboard without a PNG answered {absent:?}"
        ));
    }
    let limit = 16 * 1024 * 1024;
    let at_limit = probe.read(ClipboardValue::Png(vec![0; limit]))?;
    let Some(limit_id) = at_limit.binary.filter(|id| is_id(id)) else {
        return Err("a PNG at the limit was not put".into());
    };
    match probe.take("probe-surface", &limit_id) {
        Ok(bytes) if bytes.len() == limit => {}
        other => {
            return Err(format!(
                "the store holds {:?} bytes for the PNG at the limit, want {limit}",
                other.map(|bytes| bytes.len())
            ));
        }
    }
    let over = probe.read(ClipboardValue::Png(vec![0; limit + 1]));
    if over != Err("clipboard PNG exceeds 16 MiB".to_string()) {
        return Err(format!("a PNG over the limit answered {over:?}"));
    }
    Ok(())
}

// contract: clipboard.view.persist-png-takes-binary
fn a_view_png_persist_takes_the_id_and_saves_its_bytes() -> Result<(), String> {
    let probe = Probe::new()?;
    let id = probe.put(&VIEW_PNG)?;
    let root = Folder::new();
    let path = persist_view_png_at(root.path(), || probe.take("probe-surface", &id))?;
    let saved = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
    if saved != VIEW_PNG.to_vec() {
        return Err("the saved file does not hold the taken PNG".into());
    }
    let again = persist_view_png_at(root.path(), || probe.take("probe-surface", &id));
    if again != Err(NOT_STORED.to_string()) {
        return Err(format!(
            "a persist of a released id returned {again:?}, want the native take error"
        ));
    }
    Ok(())
}

const TESTS: &[MainTest] = &[
    (
        "a_view_take_returns_the_bytes_of_the_id_and_releases_it",
        a_view_take_returns_the_bytes_of_the_id_and_releases_it,
    ),
    (
        "a_view_put_stores_the_bytes_under_the_minted_id",
        a_view_put_stores_the_bytes_under_the_minted_id,
    ),
    (
        "a_view_binary_of_a_surface_without_a_view_gives_the_surface_error",
        a_view_binary_of_a_surface_without_a_view_gives_the_surface_error,
    ),
    (
        "a_view_png_read_puts_the_clipboard_png_into_the_view_store",
        a_view_png_read_puts_the_clipboard_png_into_the_view_store,
    ),
    (
        "a_view_png_persist_takes_the_id_and_saves_its_bytes",
        a_view_png_persist_takes_the_id_and_saves_its_bytes,
    ),
];

pub fn main() {
    main_thread::run(TESTS);
}
