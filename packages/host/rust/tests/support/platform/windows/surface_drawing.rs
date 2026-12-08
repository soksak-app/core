//! The native window of the surface tests on Windows: a test window of the support with its WebView2 main page, which the platform of
//! the host lays out (window.rs, main_page.rs). The window, its web view and the WebView2 environment are created and ended on the
//! main thread, the UI thread of the platform, whose messages the waits of the support dispatch.

use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use soksak_host::platform;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::UI::WindowsAndMessaging::{WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW};
use windows::core::HSTRING;

#[path = "main_page.rs"]
mod main_page;
#[path = "window.rs"]
mod window;

/// A window of create_main_window or create_titled_window. Only those functions make one and close_window takes it, so a value is
/// a window that is open, and the window is closed at most once.
pub struct MainWindow(HWND);

impl MainWindow {
    /// The address of the native window, as the platform of the host names a window.
    pub fn address(&self) -> usize {
        self.0.0 as usize
    }
}

/// A real window of width by height logical pixels with the main page fixture loaded, and the main web view of that window, the
/// controller of its WebView2. The platform of the host holds the main web view as the root of the window. It runs on the main thread.
pub fn create_main_window(
    width: f64,
    height: f64,
    fixture: &str,
) -> Result<(MainWindow, *mut c_void), String> {
    // The window of a framework on Windows has the caption of the system, which holds the window buttons of its title bar.
    let window = MainWindow(window::create(
        width,
        height,
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        true,
    )?);
    match main_page::open(window.0, fixture) {
        Ok(main) => Ok((window, main as *mut c_void)),
        Err(error) => Err(match close_window(window) {
            Ok(()) => error,
            Err(closed) => format!("{error}; the window was not closed: {closed}"),
        }),
    }
}

/// A real window of width by height logical pixels with the title bar and the frame of a framework window and without a web view.
/// It runs on the main thread.
pub fn create_titled_window(width: f64, height: f64) -> Result<MainWindow, String> {
    Ok(MainWindow(window::create(
        width,
        height,
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        true,
    )?))
}

/// Closes the window of create_main_window or create_titled_window on the main thread: its main page ends before the window.
pub fn close_window(window: MainWindow) -> Result<(), String> {
    let page = main_page::close(window.0);
    let destroyed = window::destroy(window.0);
    match (page, destroyed) {
        (Ok(()), destroyed) => destroyed,
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(destroyed)) => Err(format!("{error}; {destroyed}")),
    }
}

/// Answers that the data store of documents is not implemented: the platform of Windows creates no document region.
pub fn end_document_store(_directory: &str) -> Result<(), String> {
    Err("the data store of documents is not implemented on windows: the platform creates no document region".to_string())
}

/// Ends what the support started, so the test process leaves no process behind when it exits: it runs once after the tests, on the
/// main thread, when every window of the support is closed. The WebView2 environment of the main pages ends, the wait lasts until
/// its browser processes ended, and its user data folder is removed.
pub fn end_native_test() -> Result<(), String> {
    main_page::end()
}

/// Runs work as one event of the main thread. Windows releases a COM object when its last reference ends and holds no pool of deferred
/// releases, so the objects that work releases are released before it returns, as the autorelease pool of macOS releases them at its
/// end.
pub fn release_pool<T>(work: impl FnOnce() -> T) -> T {
    work()
}

/// A change notification of a folder. A test that waits for a file of the folder opens the watch before its first read of the file,
/// so a change between a read and the next wait is not lost: the notification stays signaled until the next wait.
pub struct FolderWatch(HANDLE);

/// Watches folder for a file that is created, renamed, removed or written. A writer that appends a line and closes the file, as the
/// fixture program does, changes the size and last write time of the file at the close, which the notification reports.
pub fn watch_folder(folder: &Path) -> Result<FolderWatch, String> {
    let name = HSTRING::from(folder.as_os_str());
    // SAFETY: name is a path of this process; the drop of the watch closes the handle.
    unsafe {
        FindFirstChangeNotificationW(
            &name,
            false,
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE,
        )
    }
    .map(FolderWatch)
    .map_err(|error| format!("watch the folder {}: {error}", folder.display()))
}

impl FolderWatch {
    /// Runs the messages of the main thread until a message comes or the folder changes, so the work that the platform delivers
    /// there, such as the presentation of a window, is handled while a test waits for a file of the folder, and the test reads the
    /// file again after each return. The notification is renewed for the next change.
    pub fn pump_run_loop(&self) {
        crate::platform::messages::wait_and_dispatch(&[self.0]);
        // SAFETY: the handle is the open notification of this watch; the renewal keeps a change that is not reported yet.
        if let Err(error) = unsafe { FindNextChangeNotification(self.0) } {
            panic!("renew the change notification of the watched folder: {error}");
        }
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        // SAFETY: the handle is the open notification of this watch, which only this drop closes.
        if let Err(error) = unsafe { FindCloseChangeNotification(self.0) } {
            panic!("close the change notification of the watched folder: {error}");
        }
    }
}

/// Runs the work that the application queued on the UI thread before this call. The queue is first in first out, so a marker queued
/// now runs after every earlier work; the messages of the main thread run until the marker ran, whose message ends each wait.
pub fn drain_ui_queue() {
    let ran = Arc::new(AtomicBool::new(false));
    let marked = ran.clone();
    let queued = platform::current().and_then(|system| {
        system.enqueue_ui(Box::new(move || marked.store(true, Ordering::SeqCst)))
    });
    if let Err(error) = queued {
        panic!("the marker of the UI queue was not queued: {error}");
    }
    crate::platform::messages::run_messages_until(|| ran.load(Ordering::SeqCst));
}

/// The platform web view of the main web view main of a window of create_main_window, as wry gives it to the host on
/// Windows: the ICoreWebView2 of the page and its ICoreWebView2Controller, which is the main web view that the platform names.
pub fn platform_webview(
    window: &MainWindow,
    main: *mut c_void,
) -> soksak_host::framework::PlatformWebview {
    soksak_host::framework::PlatformWebview {
        webview: main_page::core_of(window.0),
        controller: main,
        window: window.address() as *mut c_void,
    }
}

/// The cause with which the platform refuses to register main, the main web view of the window owner, for the window window: the
/// web view belongs to the top-level window of the parent window of its controller, which is owner (src/platform/windows/webview.rs).
pub fn another_window_cause(main: *mut c_void, owner: &MainWindow, window: &MainWindow) -> String {
    format!(
        "main webview identity: the web view {:#x} belongs to the window {:#x}, not to {:#x}",
        main as usize,
        owner.address(),
        window.address()
    )
}
