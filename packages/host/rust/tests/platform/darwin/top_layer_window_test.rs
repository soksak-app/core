//! The release of the window of the top layer of a gpuikit window on macOS against the native library (top_view.h,
//! docs/spec/native-surfaces.md#top-layer), on the main thread of the process, which AppKit requires (`harness = false`). The
//! adoption makes the window whose content view it takes answer for the window that holds the view, and GPUI ends that window in an
//! autorelease pool, after the removal of its view or while the view is adopted; `-[NSWindow dealloc]` must raise no exception then,
//! since the dealloc of a GPUI window is `extern "C"` and an exception that leaves it aborts the app (F2182). Key-value observing
//! finds an observer by the class that the window had at the registration, and AppKit registers observers before and after the
//! adoption, so the window keeps one class all its life, and it notifies the content view that the adoption and the removal change. An NSPanel subclass with a dealloc of its own
//! stands for the GPUI window of kind PopUp. The target exists on every system, because Cargo declares a test target for all of
//! them, and holds its test only on macOS.

use soksak_host_test_support::main_thread;

#[cfg(target_os = "macos")]
mod darwin {
    use std::ffi::{CStr, c_char, c_void};

    type Id = *mut c_void;
    type Sel = *const c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        origin: Point,
        size: Point,
    }

    const fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            origin: Point { x, y },
            size: Point {
                x: width,
                y: height,
            },
        }
    }

    #[link(name = "objc", kind = "dylib")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn object_getClass(object: Id) -> Id;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
        fn objc_allocateClassPair(superclass: Id, name: *const c_char, extra: usize) -> Id;
        fn objc_registerClassPair(class: Id);
        fn class_addMethod(class: Id, selector: Sel, implementation: *const c_void, types: *const c_char) -> bool;
    }

    unsafe extern "C" {
        fn sp_top_view_adopt(window: Id, view: Id, error: *mut *mut c_char) -> i32;
        fn sp_top_view_remove(view: Id);
        fn free(pointer: *mut c_void);
    }

    fn class(name: &CStr) -> Id {
        // SAFETY: the name is a NUL-terminated class name; the runtime answers NULL for an unknown class.
        unsafe { objc_getClass(name.as_ptr()) }
    }

    fn sel(name: &CStr) -> Sel {
        // SAFETY: the name is a NUL-terminated selector name.
        unsafe { sel_registerName(name.as_ptr()) }
    }

    /// objc_msgSend as a function of the arguments and result of the message; the caller names the exact signature of the method.
    macro_rules! send {
        ($receiver:expr, $selector:expr $(, $argument:expr => $kind:ty)* ; $result:ty) => {{
            let function: unsafe extern "C" fn(Id, Sel $(, $kind)*) -> $result =
                // SAFETY: objc_msgSend takes the receiver, the selector and the arguments of the method in the C calling
                // convention of the method, which the caller states.
                unsafe {
                    std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(Id, Sel $(, $kind)*) -> $result>(
                        objc_msgSend,
                    )
                };
            // SAFETY: the receiver responds to the selector with the stated signature.
            unsafe { function($receiver, sel($selector) $(, $argument)*) }
        }};
    }

    fn new_view(frame: Rect) -> Id {
        let view = send!(class(c"NSView"), c"alloc"; Id);
        send!(view, c"initWithFrame:", frame => Rect; Id)
    }

    /// The exceptions that `-[NSWindow dealloc]` raised in a window of the class of the GPUI windows of the test, which counts them.
    static RAISED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    // The dealloc of NSWindow, with a catch of its Objective-C exception, in the native test library (host_test_api.h).
    unsafe extern "C" {
        fn sp_host_test_window_dealloc(object: Id, exception: *mut c_char, size: usize) -> bool;
    }

    /// The dealloc of the stand-in for the window class of GPUI (gpui-pre-macos window.rs dealloc_window), which passes the
    /// dealloc on to NSWindow and records an exception of it in RAISED, where GPUI aborts: its dealloc is `extern "C"`, so an
    /// Objective-C exception that leaves NSWindow ends the process (`panic in a function that cannot unwind`).
    extern "C" fn gpui_dealloc(this: Id, _selector: Sel) {
        let mut text = [0 as c_char; 512];
        // SAFETY: this is the window that the runtime deallocates, on the main thread; the buffer holds text.len() bytes.
        if unsafe { sp_host_test_window_dealloc(this, text.as_mut_ptr(), text.len()) } {
            // SAFETY: the library wrote a NUL-terminated text into the buffer.
            let text = unsafe { CStr::from_ptr(text.as_ptr()) }.to_string_lossy().into_owned();
            // default: a poisoned lock still holds the list; the test reads it afterwards.
            RAISED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(text);
        }
    }

    /// The class of the stand-in for the GPUI window of the layer, an NSPanel (kind PopUp) with a dealloc of its own, made once.
    fn gpui_panel_class() -> Id {
        let existing = class(c"SPTestGPUIPanel");
        if !existing.is_null() {
            return existing;
        }
        // SAFETY: the runtime makes and registers a new subclass of NSPanel; the dealloc takes the signature of dealloc, v@:.
        unsafe {
            let made = objc_allocateClassPair(class(c"NSPanel"), c"SPTestGPUIPanel".as_ptr(), 0);
            class_addMethod(made, sel(c"dealloc"), gpui_dealloc as *const c_void, c"v@:".as_ptr());
            objc_registerClassPair(made);
            made
        }
    }

    /// Opens a base window and a GPUI layer window, unshown, adopts the content view of the layer window into the base window, and
    /// releases the layer window in an autorelease pool, as GPUI ends a window, after the removal of its view or while it is
    /// adopted, with or without an observer of its own, or with a title bar that AppKit makes after the adoption, whose view observes
    /// the window until its dealloc; returns the exceptions of the release.
    fn release_layer_window(remove: bool, observe: bool, title_bar: bool) -> Result<Vec<String>, String> {
        RAISED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        // SAFETY: the pool is pushed and popped on this thread, around the objects that the test autoreleases.
        let pool = unsafe { objc_autoreleasePoolPush() };
        let window = send!(class(c"NSWindow"), c"alloc"; Id);
        // NSWindowStyleMaskTitled and NSBackingStoreBuffered; the window is not put on screen.
        let window = send!(window, c"initWithContentRect:styleMask:backing:defer:",
            rect(0.0, 0.0, 400.0, 300.0) => Rect, 1_u64 => u64, 2_u64 => u64, false => bool; Id);
        send!(window, c"setReleasedWhenClosed:", false => bool; ());
        let own = send!(gpui_panel_class(), c"alloc"; Id);
        // NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel, as GPUI opens a PopUp window.
        let own = send!(own, c"initWithContentRect:styleMask:backing:defer:",
            rect(0.0, 0.0, 10.0, 10.0) => Rect, 1_u64 << 7 => u64, 2_u64 => u64, false => bool; Id);
        send!(own, c"setReleasedWhenClosed:", false => bool; ());
        let layer = new_view(rect(0.0, 0.0, 10.0, 10.0));
        send!(own, c"setContentView:", layer => Id; ());
        let mut error: *mut c_char = std::ptr::null_mut();
        // SAFETY: window is a live NSWindow with a content view and layer the content view of own, on the main thread.
        let adopted = unsafe { sp_top_view_adopt(window, layer, &mut error) };
        if !error.is_null() {
            // SAFETY: the library writes a NUL-terminated text that it allocated with malloc, freed once here.
            unsafe { free(error.cast()) };
        }
        let observer = send!(send!(class(c"NSObject"), c"alloc"; Id), c"init"; Id);
        let key = send!(class(c"NSString"), c"stringWithUTF8String:", c"identifier".as_ptr() => *const c_char; Id);
        if observe {
            send!(own, c"addObserver:forKeyPath:options:context:",
                observer => Id, key => Id, 0_u64 => u64, std::ptr::null_mut::<c_void>() => *mut c_void; ());
        }
        if title_bar {
            // NSWindowStyleMaskTitled | NSWindowStyleMaskNonactivatingPanel: the frame view of the window gets a title bar.
            send!(own, c"setStyleMask:", 1_u64 | 1_u64 << 7 => u64; ());
        }
        if remove {
            // SAFETY: layer is the adopted view.
            unsafe { sp_top_view_remove(layer) };
        }
        if observe {
            send!(own, c"removeObserver:forKeyPath:", observer => Id, key => Id; ());
        }
        // GPUI ends its window with close and autorelease in a later step of the main thread (MacWindow drop).
        send!(own, c"close"; ());
        send!(own, c"autorelease"; Id);
        // SAFETY: the pool pushed above, popped once on the same thread, which releases own.
        unsafe { objc_autoreleasePoolPop(pool) };
        if !remove {
            send!(layer, c"removeFromSuperview"; ());
        }
        send!(window, c"close"; ());
        for object in [layer, observer, window] {
            send!(object, c"release"; ());
        }
        if adopted != 1 {
            return Err("the content view of the layer window is not adopted".into());
        }
        Ok(RAISED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone())
    }

    /// The changes of the content view that the observer of the test heard.
    static HEARD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// observeValueForKeyPath:ofObject:change:context: of the observer of the test, which counts the changes.
    extern "C" fn heard(_this: Id, _selector: Sel, _key: Id, _object: Id, _change: Id, _context: *mut c_void) {
        HEARD.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    // The adoption and the removal change the content view that the window of the layer states and leave its runtime class, so
    // key-value observing follows the content view and finds each observer under the class that the window had at its registration;
    // another class or an unstated change makes the removal of an observer raise NSRangeException (F2182).
    // contract: surfaces.top-layer.darwin-layer-window-keeps-its-class
    pub fn the_window_of_the_layer_keeps_its_class_and_states_its_content_view() -> Result<(), String> {
        // SAFETY: the pool is pushed and popped on this thread, around the objects that the test autoreleases.
        let pool = unsafe { objc_autoreleasePoolPush() };
        let open = |kind: Id| {
            let window = send!(kind, c"alloc"; Id);
            let window = send!(window, c"initWithContentRect:styleMask:backing:defer:",
                rect(0.0, 0.0, 40.0, 30.0) => Rect, 0_u64 => u64, 2_u64 => u64, false => bool; Id);
            send!(window, c"setReleasedWhenClosed:", false => bool; ());
            window
        };
        let window = open(class(c"NSWindow"));
        let own = open(gpui_panel_class());
        let layer = new_view(rect(0.0, 0.0, 10.0, 10.0));
        send!(own, c"setContentView:", layer => Id; ());
        // SAFETY: the runtime makes and registers a new subclass of NSObject; the method takes the signature v@:@@@^v.
        let observer_class = unsafe {
            let made = objc_allocateClassPair(class(c"NSObject"), c"SPTestContentViewObserver".as_ptr(), 0);
            class_addMethod(made, sel(c"observeValueForKeyPath:ofObject:change:context:"), heard as *const c_void,
                c"v@:@@@^v".as_ptr());
            objc_registerClassPair(made);
            made
        };
        // SAFETY: both objects are alive.
        let class_of = |object: Id| unsafe { object_getClass(object) };
        let before = [class_of(own), class_of(layer)];
        let mut error: *mut c_char = std::ptr::null_mut();
        // SAFETY: window is a live NSWindow with a content view and layer the content view of own, on the main thread.
        let adopted = unsafe { sp_top_view_adopt(window, layer, &mut error) };
        let during = [class_of(own), class_of(layer)];
        // SAFETY: layer is the adopted view.
        unsafe { sp_top_view_remove(layer) };
        let after = [class_of(own), class_of(layer)];
        let observer = send!(send!(observer_class, c"alloc"; Id), c"init"; Id);
        let key = send!(class(c"NSString"), c"stringWithUTF8String:", c"contentView".as_ptr() => *const c_char; Id);
        send!(own, c"setContentView:", layer => Id; ());
        send!(own, c"addObserver:forKeyPath:options:context:",
            observer => Id, key => Id, 0_u64 => u64, std::ptr::null_mut::<c_void>() => *mut c_void; ());
        let count = || HEARD.load(std::sync::atomic::Ordering::Relaxed);
        let start = count();
        // SAFETY: as the first adoption and removal.
        let again = unsafe { sp_top_view_adopt(window, layer, &mut error) };
        let heard_adoption = count() - start;
        unsafe { sp_top_view_remove(layer) };
        let heard_removal = count() - start - heard_adoption;
        send!(own, c"removeObserver:forKeyPath:", observer => Id, key => Id; ());
        for object in [own, window] {
            send!(object, c"close"; ());
            send!(object, c"release"; ());
        }
        for object in [layer, observer] {
            send!(object, c"release"; ());
        }
        // SAFETY: the pool pushed above, popped once on the same thread.
        unsafe { objc_autoreleasePoolPop(pool) };
        if adopted != 1 || again != 1 {
            return Err("the content view of the layer window is not adopted".into());
        }
        if during != before || after != before {
            return Err(format!(
                "the classes of the layer window and its view change: {before:?}, adopted {during:?}, removed {after:?}"
            ));
        }
        if heard_adoption == 0 || heard_removal == 0 {
            return Err(format!(
                "the observer of the content view heard {heard_adoption} changes at the adoption and {heard_removal} at the removal"
            ));
        }
        Ok(())
    }

    // The release of a GPUI window of the layer raises no exception in -[NSWindow dealloc], after the removal of its view, while its
    // view is adopted, and when an observer of its own came after the adoption: an exception there aborts the gpuikit app (F2182).
    // contract: surfaces.top-layer.darwin-layer-window-is-released
    pub fn the_window_of_the_layer_is_released_without_an_exception() -> Result<(), String> {
        let application = send!(class(c"NSApplication"), c"sharedApplication"; Id);
        // NSApplicationActivationPolicyProhibited: the test shows no Dock icon.
        send!(application, c"setActivationPolicy:", 2_i64 => i64; bool);
        let mut failures = Vec::new();
        for (remove, observe, title_bar, case) in [
            (true, false, false, "after the removal of its view"),
            (false, false, false, "while its view is adopted"),
            (true, true, false, "with an observer that came after the adoption"),
            (true, false, true, "after the removal, with an observer of AppKit that came after the adoption"),
            (false, false, true, "while its view is adopted, with an observer of AppKit that came after the adoption"),
            (true, true, true, "with observers of AppKit and of its own that came after the adoption"),
        ] {
            let raised = release_layer_window(remove, observe, title_bar)?;
            if !raised.is_empty() {
                failures.push(format!("{case}: {}", raised.join("; ")));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(format!("the release of the layer window raised an exception: {}", failures.join(" | ")))
        }
    }
}

#[cfg(target_os = "macos")]
const TESTS: &[main_thread::MainTest] = &[
    (
        "the_window_of_the_layer_is_released_without_an_exception",
        darwin::the_window_of_the_layer_is_released_without_an_exception,
    ),
    (
        "the_window_of_the_layer_keeps_its_class_and_states_its_content_view",
        darwin::the_window_of_the_layer_keeps_its_class_and_states_its_content_view,
    ),
];

/// Another system has no tests in this target.
#[cfg(not(target_os = "macos"))]
const TESTS: &[main_thread::MainTest] = &[];

fn main() {
    main_thread::run(TESTS);
}
