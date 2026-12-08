//! The native window of the surface tests on macOS: a real window with its main webview, which the platform of the host
//! lays out. The window is created and closed on the main thread (tests/surface_fixture_test.rs).

use std::ffi::{CStr, CString, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use core_foundation::runloop::{CFRunLoop, kCFRunLoopDefaultMode};
use soksak_host::platform::{self, Platform};

unsafe extern "C" {
    fn sp_host_test_window_create_titled(
        width: f64,
        height: f64,
        window: *mut *mut c_void,
    ) -> *const std::ffi::c_char;
    fn sp_host_test_window_close(window: *mut c_void) -> *const std::ffi::c_char;
    fn sp_host_test_window_main_webview(
        window: *mut c_void,
        fixture: *const std::ffi::c_char,
        webview: *mut *mut c_void,
    ) -> *const std::ffi::c_char;
    fn sp_host_test_webview_loaded(webview: *mut c_void) -> *const std::ffi::c_char;
    fn sp_document_store_close(
        directory: *const std::ffi::c_char,
        closed: extern "C" fn(*mut c_void, *const std::ffi::c_char),
        context: *mut c_void,
    );
}

fn native_error(text: *const std::ffi::c_char) -> Result<(), String> {
    if text.is_null() {
        Ok(())
    } else {
        Err(unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned())
    }
}

/// A window of create_main_window. Only create_main_window makes one and close_window takes it, so a value is a window that
/// is open, and the window is closed at most once.
pub struct MainWindow(*mut c_void);

impl MainWindow {
    /// The address of the native window, as the platform of the host names a window.
    pub fn address(&self) -> usize {
        self.0 as usize
    }
}

/// A real window of width by height points with the main page fixture loaded, and the main webview of that window. The platform
/// of the host holds the main webview as the root of the window. It runs on the main thread, because the native layer does.
pub fn create_main_window(
    width: f64,
    height: f64,
    fixture: &str,
) -> Result<(MainWindow, *mut c_void), String> {
    release_pool(|| {
        let platform: &'static dyn Platform = platform::current()?;
        let fixture = CString::new(fixture).map_err(|error| error.to_string())?;
        let mut window: *mut c_void = std::ptr::null_mut();
        native_error(unsafe { sp_host_test_window_create_titled(width, height, &mut window) })?;
        let mut main: *mut c_void = std::ptr::null_mut();
        native_error(unsafe {
            sp_host_test_window_main_webview(window, fixture.as_ptr(), &mut main)
        })?;
        // The load of the main page is delivered by the run loop of the main thread, so the wait runs on a thread of its own.
        let loaded = Arc::new(AtomicBool::new(false));
        let main_address = main as usize;
        let finished = loaded.clone();
        let wait = std::thread::spawn(move || {
            let result =
                native_error(unsafe { sp_host_test_webview_loaded(main_address as *mut c_void) });
            finished.store(true, Ordering::SeqCst);
            CFRunLoop::get_main().stop();
            result
        });
        while !loaded.load(Ordering::SeqCst) {
            CFRunLoop::run_in_mode(
                unsafe { kCFRunLoopDefaultMode },
                std::time::Duration::from_secs(10),
                false,
            );
        }
        wait.join()
            .map_err(|_| "the load wait panicked".to_string())??;
        platform.set_main_webview(window as usize, main as usize)?;
        Ok((MainWindow(window), main))
    })
}

/// Closes the window of create_main_window on the main thread.
pub fn close_window(window: MainWindow) -> Result<(), String> {
    // SAFETY: a MainWindow is a window that create_main_window opened and that no call closed, because this call takes it.
    release_pool(|| native_error(unsafe { sp_host_test_window_close(window.0) }))
}

/// Runs work in one autorelease pool, as NSApplication runs each event: the objects that work autoreleases are released when the
/// pool ends, before this call returns, also when work panics (sp_host_test_autorelease_pool_push of the native test library).
pub fn release_pool<T>(work: impl FnOnce() -> T) -> T {
    unsafe extern "C" {
        fn sp_host_test_autorelease_pool_push() -> *mut c_void;
        fn sp_host_test_autorelease_pool_pop(pool: *mut c_void);
    }
    /// The pool of one call, which its drop ends.
    struct Pool(*mut c_void);
    impl Drop for Pool {
        fn drop(&mut self) {
            // SAFETY: the pool is the innermost pool of this thread, which this call pushed and pops once.
            unsafe { sp_host_test_autorelease_pool_pop(self.0) }
        }
    }
    // SAFETY: the push takes no arguments and returns the pool that the drop pops.
    let _pool = Pool(unsafe { sp_host_test_autorelease_pool_push() });
    work()
}

/// The folder that a test watches while it waits for a file of the folder. The support of macOS reads no change notification of a
/// folder, so its wait runs the turns of pump_run_loop and the test reads the file again after each turn.
pub struct FolderWatch(());

/// Watches folder for a file of a test.
pub fn watch_folder(_folder: &std::path::Path) -> Result<FolderWatch, String> {
    Ok(FolderWatch(()))
}

impl FolderWatch {
    /// Runs one turn of pump_run_loop.
    pub fn pump_run_loop(&self) {
        pump_run_loop();
    }
}

/// Runs the run loop of the main thread for one short turn, so the work that the platform delivers there, such as the
/// presentation of a window, is handled while a test waits. The turn has its own autorelease pool, as the event loop of
/// the application has one per event.
fn pump_run_loop() {
    release_pool(|| {
        CFRunLoop::run_in_mode(
            unsafe { kCFRunLoopDefaultMode },
            std::time::Duration::from_millis(10),
            false,
        );
    });
}

/// Handles the events of the application, one at a time, until ready gives a value, and returns it, so a test waits for work that
/// the platform delivers on the main thread: the run loop of the main thread runs between the events, and the application
/// dispatches each event as its event loop does (sp_host_test_handle_event of the native test library). The runner of the test
/// bounds the run.
pub fn wait_until<T>(mut ready: impl FnMut() -> Option<T>) -> Result<T, String> {
    loop {
        if let Some(value) = ready() {
            return Ok(value);
        }
        handle_event()?;
    }
}

/// Handles the next event of the application after a wait for one of at most 10 ms (sp_host_test_handle_event of the native test
/// library). The first call makes the application object of the process, which an application has before its first window.
pub fn handle_event() -> Result<(), String> {
    unsafe extern "C" {
        fn sp_host_test_handle_event() -> *const std::ffi::c_char;
    }
    // SAFETY: the call takes no arguments and returns NULL or a static error text.
    native_error(unsafe { sp_host_test_handle_event() })
}

/// Runs the work that the application queued on the UI thread before this call. The queue is first in first out, so a marker
/// queued now runs after every earlier work; the run loop runs until the marker ran (sp_ui_enqueue, packages/native/src/platform/darwin/ui_queue.m).
pub fn drain_ui_queue() {
    unsafe extern "C" {
        fn sp_ui_enqueue(callback: extern "C" fn(usize), context: usize);
    }
    extern "C" fn mark(context: usize) {
        let done = unsafe { &*(context as *const AtomicBool) };
        done.store(true, Ordering::SeqCst);
        CFRunLoop::get_main().stop();
    }
    let done = AtomicBool::new(false);
    unsafe { sp_ui_enqueue(mark, &done as *const AtomicBool as usize) };
    while !done.load(Ordering::SeqCst) {
        release_pool(|| {
            CFRunLoop::run_in_mode(
                unsafe { kCFRunLoopDefaultMode },
                std::time::Duration::from_secs(10),
                false,
            );
        });
    }
}

/// The end of the data store that `end_document_store` waits for: `None` until the store ended, then its error, if any.
type StoreEnd = std::cell::RefCell<Option<Result<(), String>>>;

extern "C" fn store_ended(context: *mut c_void, error: *const std::ffi::c_char) {
    let end = unsafe { &*(context as *const StoreEnd) };
    *end.borrow_mut() = Some(if error.is_null() {
        Ok(())
    } else {
        Err(unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned())
    });
    CFRunLoop::get_main().stop();
}

/// Ends the document data store of directory on the main thread and runs the run loop until the store ended
/// (docs/spec/native-surfaces.md#document-regions). The network process of WebKit writes its caches into the directory after
/// its document closed, so the folder is removed only after the store ended.
pub fn end_document_store(directory: &str) -> Result<(), String> {
    let directory = CString::new(directory).map_err(|error| error.to_string())?;
    let end: StoreEnd = std::cell::RefCell::new(None);
    unsafe {
        sp_document_store_close(
            directory.as_ptr(),
            store_ended,
            &end as *const StoreEnd as *mut c_void,
        )
    };
    while end.borrow().is_none() {
        release_pool(|| {
            CFRunLoop::run_in_mode(
                unsafe { kCFRunLoopDefaultMode },
                std::time::Duration::from_secs(10),
                false,
            );
        });
    }
    end.into_inner().expect("the store ended")
}

/// Ends what the window functions started. The web content processes of WebKit on macOS are XPC services that launchd starts and
/// ends, not child processes of the test, and the windows and data stores end in close_window and end_document_store, so this call
/// has nothing left to end.
pub fn end_native_test() -> Result<(), String> {
    Ok(())
}

/// The platform web view of the main web view main of a window of create_main_window, as the framework of this system gives it to
/// the host: the native web view, without a controller.
pub fn platform_webview(
    window: &MainWindow,
    main: *mut c_void,
) -> soksak_host::framework::PlatformWebview {
    soksak_host::framework::PlatformWebview {
        webview: main,
        controller: std::ptr::null_mut(),
        window: window.address() as *mut c_void,
    }
}

/// The cause with which the platform refuses to register main, the main web view of the window owner, for the window window: the
/// native library names a web view that is missing or belongs to another window.
pub fn another_window_cause(
    _main: *mut c_void,
    _owner: &MainWindow,
    _window: &MainWindow,
) -> String {
    "the main web view to register is missing or belongs to another window".to_string()
}
