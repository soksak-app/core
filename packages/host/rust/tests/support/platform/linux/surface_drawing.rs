//! The native window of the surface tests on Linux: a real GtkWindow with its main web view, which the platform of the host lays
//! out. The window comes from the native test interface of the host tests (packages/native/tests/platform/linux/support/
//! host_test_api.h), the library that the window facade of the Go host library loads (packages/host/go/tests/platform/
//! window_linux.go). The library is loaded by its soname through the run path of the test executable, the folder of the pkg-config
//! package soksak-linux (build.rs), after the platform of the host started the shared object that the library links, because the
//! functions of the library run the main-thread functions of that object. Loading it at the first use, instead of linking it,
//! keeps the other test executables of this crate free of a library that only these tests need. The window, its web view and the
//! data stores are created and ended on the main thread, the thread that runs the default GLib main context.

use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_void};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use soksak_host::platform;

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_main_context_iteration(context: *mut c_void, may_block: c_int) -> c_int;
    fn g_main_context_wakeup(context: *mut c_void);
    fn g_timeout_add(
        interval: c_uint,
        function: extern "C" fn(*mut c_void) -> c_int,
        data: *mut c_void,
    ) -> c_uint;
    fn g_source_remove(source: c_uint) -> c_int;
}

// The UI queue of the shared native library, which the window close uses to queue the close of its surfaces and documents
// (packages/native/src/platform/linux/ui_queue.h).
unsafe extern "C" {
    fn sp_ui_enqueue(callback: extern "C" fn(usize), context: usize);
}

/// The soname of the native test interface (`make -C packages/native build-host-test`).
const TEST_LIBRARY: &CStr = c"libsoksak-linux-host-test.so";

type WindowCreate = unsafe extern "C" fn(f64, f64, *mut *mut c_void) -> *const c_char;
type WindowClose = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type WindowMainWebview =
    unsafe extern "C" fn(usize, *const c_char, *mut *mut c_void) -> *const c_char;
type WebviewLoaded = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type DocumentStoreClose = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *const c_char;
type End = unsafe extern "C" fn() -> *const c_char;

/// The functions of the native test interface that these tests call.
struct NativeTest {
    window_create: WindowCreate,
    window_create_titled: WindowCreate,
    window_close: WindowClose,
    window_main_webview: WindowMainWebview,
    webview_loaded: WebviewLoaded,
    document_store_close: DocumentStoreClose,
    end: End,
}

/// The loaded interface, or the error of the load, which is the answer of every later call.
static NATIVE_TEST: OnceLock<Result<NativeTest, String>> = OnceLock::new();

/// Loads the native test interface once, after the start of the platform of the host.
fn native_test() -> Result<&'static NativeTest, String> {
    NATIVE_TEST
        .get_or_init(|| {
            platform::current()?;
            // SAFETY: the name is a NUL-terminated soname; the library stays loaded until the process ends.
            let library =
                unsafe { libc::dlopen(TEST_LIBRARY.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            if library.is_null() {
                // SAFETY: dlerror returns the NUL-terminated text of the failed dlopen of this thread.
                let reason = unsafe { CStr::from_ptr(libc::dlerror()) }.to_string_lossy();
                return Err(format!(
                    "load the native test library {}: {reason}",
                    TEST_LIBRARY.to_string_lossy()
                ));
            }
            let symbol = |name: &CStr| -> Result<*mut c_void, String> {
                // SAFETY: library is a loaded library and name a NUL-terminated symbol name.
                let address = unsafe { libc::dlsym(library, name.as_ptr()) };
                if address.is_null() {
                    Err(format!(
                        "the native test library has no function {}",
                        name.to_string_lossy()
                    ))
                } else {
                    Ok(address)
                }
            };
            // SAFETY: each symbol is the function of host_test_api.h with the signature of its type.
            unsafe {
                Ok(NativeTest {
                    window_create: std::mem::transmute::<*mut c_void, WindowCreate>(symbol(
                        c"sp_host_test_window_create",
                    )?),
                    window_create_titled: std::mem::transmute::<*mut c_void, WindowCreate>(symbol(
                        c"sp_host_test_window_create_titled",
                    )?),
                    window_close: std::mem::transmute::<*mut c_void, WindowClose>(symbol(
                        c"sp_host_test_window_close",
                    )?),
                    window_main_webview: std::mem::transmute::<*mut c_void, WindowMainWebview>(
                        symbol(c"sp_host_test_window_main_webview")?,
                    ),
                    webview_loaded: std::mem::transmute::<*mut c_void, WebviewLoaded>(symbol(
                        c"sp_host_test_webview_loaded",
                    )?),
                    document_store_close: std::mem::transmute::<*mut c_void, DocumentStoreClose>(
                        symbol(c"sp_host_test_document_store_close")?,
                    ),
                    end: std::mem::transmute::<*mut c_void, End>(symbol(c"sp_host_test_end")?),
                })
            }
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Reads the answer of a function of the interface: NULL is success, and an error is a text that the call owns.
fn native_error(text: *const c_char) -> Result<(), String> {
    if text.is_null() {
        Ok(())
    } else {
        // SAFETY: the interface answers a NUL-terminated text.
        Err(unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned())
    }
}

/// Runs wait on a thread of its own, which the interface requires of its waits, and runs the default GLib main context on the
/// calling thread, the main thread, until the wait returned, so the main thread delivers the work that the wait waits for.
fn wait_off_main<T: Send + 'static>(
    wait: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let finished = std::sync::Arc::new(AtomicBool::new(false));
    let done = finished.clone();
    let waiting = std::thread::spawn(move || {
        let answer = wait();
        done.store(true, Ordering::SeqCst);
        // SAFETY: the default main context exists for the life of the process.
        unsafe { g_main_context_wakeup(std::ptr::null_mut()) };
        answer
    });
    while !finished.load(Ordering::SeqCst) {
        // SAFETY: the calling thread runs the default main context.
        unsafe { g_main_context_iteration(std::ptr::null_mut(), 1) };
    }
    waiting
        .join()
        .map_err(|_| "the wait of the native test interface panicked".to_string())
}

/// A window of create_main_window or create_titled_window. Only those functions make one and close_window takes it, so a value is
/// a window that is open, and the window is closed at most once.
pub struct MainWindow(*mut c_void);

impl MainWindow {
    /// The address of the native window, as the platform of the host names a window.
    pub fn address(&self) -> usize {
        self.0 as usize
    }
}

/// A real window of width by height logical pixels with the main page fixture loaded, and the main web view of that window. The
/// platform of the host holds the main web view as the root of the window. It runs on the main thread.
pub fn create_main_window(
    width: f64,
    height: f64,
    fixture: &str,
) -> Result<(MainWindow, *mut c_void), String> {
    let native = native_test()?;
    let mut window: *mut c_void = std::ptr::null_mut();
    // SAFETY: the interface writes the window into the result address.
    native_error(unsafe { (native.window_create)(width, height, &mut window) })?;
    let window = MainWindow(window);
    let created = (|| -> Result<*mut c_void, String> {
        let fixture = CString::new(fixture).map_err(|error| error.to_string())?;
        let mut main: *mut c_void = std::ptr::null_mut();
        // SAFETY: the window is open, and the interface writes the web view into the result address.
        native_error(unsafe {
            (native.window_main_webview)(window.address(), fixture.as_ptr(), &mut main)
        })?;
        let main_address = main as usize;
        let webview_loaded = native.webview_loaded;
        // SAFETY: the web view belongs to the open window, which the wait outlives.
        wait_off_main(move || {
            native_error(unsafe { webview_loaded(main_address as *mut c_void) })
        })??;
        platform::current()?.set_main_webview(window.address(), main_address)?;
        Ok(main)
    })();
    match created {
        Ok(main) => Ok((window, main)),
        Err(error) => Err(match close_window(window) {
            Ok(()) => error,
            Err(closed) => format!("{error}; the window was not closed: {closed}"),
        }),
    }
}

/// A real window of width by height logical pixels with the title bar and the frame of a framework window and without a web view.
/// It runs on the main thread.
pub fn create_titled_window(width: f64, height: f64) -> Result<MainWindow, String> {
    let native = native_test()?;
    let mut window: *mut c_void = std::ptr::null_mut();
    // SAFETY: the interface writes the window into the result address.
    native_error(unsafe { (native.window_create_titled)(width, height, &mut window) })?;
    Ok(MainWindow(window))
}

/// Closes the window of create_main_window or create_titled_window on the main thread.
pub fn close_window(window: MainWindow) -> Result<(), String> {
    // SAFETY: a MainWindow is a window that create_main_window opened and that no call closed, because this call takes it.
    native_error(unsafe { (native_test()?.window_close)(window.0) })
}

/// Ends the document data store of directory and runs the default main context until the store ended
/// (docs/spec/native-surfaces.md#document-regions). The network process of WebKit writes its caches into the directory after
/// its document closed, so the folder is removed only after the store ended.
pub fn end_document_store(directory: &str) -> Result<(), String> {
    let close = native_test()?.document_store_close;
    let directory = CString::new(directory).map_err(|error| error.to_string())?;
    wait_off_main(move || {
        let mut refusal = vec![0 as c_char; 512];
        // SAFETY: the directory is a NUL-terminated path and the refusal buffer holds its size.
        native_error(unsafe { close(directory.as_ptr(), refusal.as_mut_ptr(), refusal.len()) })
    })?
}

/// Ends what the interface started and returns when each child process of this process exited, so the test leaves no WebKit
/// process behind. It runs on the main thread after the windows closed and the data stores ended.
pub fn end_native_test() -> Result<(), String> {
    // SAFETY: the interface runs the end on the main thread, the calling thread.
    native_error(unsafe { (native_test()?.end)() })
}

/// Runs work as one event of the main thread. GTK releases an object when its last reference ends and holds no pool of deferred
/// releases, so the objects that work releases are released before it returns, as the autorelease pool of macOS releases them at its
/// end.
pub fn release_pool<T>(work: impl FnOnce() -> T) -> T {
    work()
}

/// The folder that a test watches while it waits for a file of the folder. The support of Linux reads no change notification of a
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

/// The longest turn of `pump_run_loop` in milliseconds: a test that calls it waits for a file that no event announces, so the
/// turn ends at this bound when the main context has no source ready.
const TURN_MILLISECONDS: c_uint = 10;

extern "C" fn turn_ended(data: *mut c_void) -> c_int {
    // SAFETY: data is the flag of pump_run_loop, which removes this source before the flag ends.
    unsafe { &*(data as *const AtomicBool) }.store(true, Ordering::SeqCst);
    // G_SOURCE_REMOVE: the source runs once.
    0
}

/// Runs the default GLib main context on the main thread for one short turn, so the work that the platform delivers there, such as
/// the presentation of a window, is handled while a test waits. The turn ends after the first sources that are ready ran, or after
/// TURN_MILLISECONDS when none is ready.
fn pump_run_loop() {
    let ended = AtomicBool::new(false);
    // SAFETY: the flag outlives the source, which this call removes unless it ran and removed itself.
    let source = unsafe {
        g_timeout_add(
            TURN_MILLISECONDS,
            turn_ended,
            &ended as *const AtomicBool as *mut c_void,
        )
    };
    // SAFETY: the calling thread runs the default main context.
    unsafe { g_main_context_iteration(std::ptr::null_mut(), 1) };
    if !ended.load(Ordering::SeqCst) {
        // SAFETY: the source is pending, because its function did not run.
        unsafe { g_source_remove(source) };
    }
}

/// Runs the work that the application queued on the UI thread before this call. The queue is first in first out, so a marker
/// queued now runs after every earlier work; the default main context runs until the marker ran.
pub fn drain_ui_queue() {
    extern "C" fn mark(context: usize) {
        // SAFETY: context is the flag of drain_ui_queue, which waits for this call.
        unsafe { &*(context as *const AtomicBool) }.store(true, Ordering::SeqCst);
    }
    let done = AtomicBool::new(false);
    // SAFETY: the flag outlives the marker, because the loop below returns only after the marker ran.
    unsafe { sp_ui_enqueue(mark, &done as *const AtomicBool as usize) };
    while !done.load(Ordering::SeqCst) {
        // SAFETY: the calling thread runs the default main context.
        unsafe { g_main_context_iteration(std::ptr::null_mut(), 1) };
    }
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
