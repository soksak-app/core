//! The hit test of the top layer of a page host on macOS against the native library (top_view.h,
//! docs/spec/native-surfaces.md#top-layer), on the main thread of the process, which AppKit requires (`harness = false`). The
//! adoption takes the hit test of the layer web view in place when key-value observing already gave that view a runtime class of
//! its own, and every observed view of the same class shares that runtime class: the main web view and the layer web view of a
//! tauri window are both web views of wry (F2158). Plain AppKit views stand for the two web views.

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
    }

    unsafe extern "C" {
        fn sp_top_view_adopt(window: Id, view: Id, error: *mut *mut c_char) -> i32;
        fn sp_top_view_set_items(view: Id, items: *const f64, count: usize);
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

    fn hit(view: Id, x: f64, y: f64) -> Id {
        send!(view, c"hitTest:", Point { x, y } => Point; Id)
    }

    // A point outside every item of the layer goes where it went without the layer, also to another observed view of the class of
    // the layer web view, and after the removal the view of the layer answers its own hit test again.
    // contract: surfaces.top-layer.hit-inside-items-only
    pub fn an_observed_view_of_the_class_of_the_layer_keeps_its_hit_test() -> Result<(), String> {
        // SAFETY: the pool is pushed and popped on this thread, around the objects that the test autoreleases.
        let pool = unsafe { objc_autoreleasePoolPush() };
        let application = send!(class(c"NSApplication"), c"sharedApplication"; Id);
        // NSApplicationActivationPolicyProhibited: the test shows no Dock icon.
        send!(application, c"setActivationPolicy:", 2_i64 => i64; bool);
        let window = send!(class(c"NSWindow"), c"alloc"; Id);
        // NSWindowStyleMaskTitled and NSBackingStoreBuffered; the window is not put on screen.
        let window = send!(window, c"initWithContentRect:styleMask:backing:defer:",
            rect(0.0, 0.0, 400.0, 300.0) => Rect, 1_u64 => u64, 2_u64 => u64, false => bool; Id);
        send!(window, c"setReleasedWhenClosed:", false => bool; ());
        let content = send!(window, c"contentView"; Id);
        let other = new_view(rect(0.0, 0.0, 400.0, 300.0));
        send!(content, c"addSubview:", other => Id; ());
        let layer = new_view(rect(0.0, 0.0, 10.0, 10.0));
        let observer = send!(send!(class(c"NSObject"), c"alloc"; Id), c"init"; Id);
        let key = send!(class(c"NSString"), c"stringWithUTF8String:", c"identifier".as_ptr() => *const c_char; Id);
        for view in [other, layer] {
            send!(view, c"addObserver:forKeyPath:options:context:",
                observer => Id, key => Id, 0_u64 => u64, std::ptr::null_mut::<c_void>() => *mut c_void; ());
        }
        let checked = (|| -> Result<(), String> {
            // SAFETY: both are live views.
            if unsafe {
                object_getClass(other) != object_getClass(layer)
                    || object_getClass(layer) == class(c"NSView")
            } {
                return Err(format!(
                    "two observed views of one class do not share the runtime class of key-value observing: {:?} and {:?}",
                    unsafe { object_getClass(other) },
                    unsafe { object_getClass(layer) }
                ));
            }
            if hit(other, 50.0, 50.0) != other {
                return Err(
                    "before the adoption the observed view takes no point of its frame".into(),
                );
            }
            let mut error: *mut c_char = std::ptr::null_mut();
            // SAFETY: window is a live NSWindow with a content view and layer a live NSView, on the main thread.
            if unsafe { sp_top_view_adopt(window, layer, &mut error) } != 1 {
                let reason = if error.is_null() {
                    String::new()
                } else {
                    // SAFETY: the library writes a NUL-terminated text that it allocated with malloc, freed once here.
                    let text = unsafe { CStr::from_ptr(error) }
                        .to_string_lossy()
                        .into_owned();
                    unsafe { free(error.cast()) };
                    text
                };
                return Err(format!(
                    "the observed view of the layer is not adopted: {reason}"
                ));
            }
            let got = hit(other, 50.0, 50.0);
            if got != other {
                return Err(format!(
                    "the other observed view of the class of the layer answers the hit {got:?} at a point of its frame, want itself, while the layer has no item"
                ));
            }
            let items = [20.0, 30.0, 100.0, 40.0, 0.0];
            // SAFETY: layer is the adopted view, and items holds five numbers for one item.
            unsafe { sp_top_view_set_items(layer, items.as_ptr(), 1) };
            let got = hit(other, 200.0, 200.0);
            if got != other {
                return Err(format!(
                    "the other observed view of the class of the layer answers the hit {got:?} outside the items, want itself"
                ));
            }
            // SAFETY: layer is the adopted view.
            unsafe { sp_top_view_remove(layer) };
            send!(content, c"addSubview:", layer => Id; ());
            send!(layer, c"setFrame:", rect(0.0, 0.0, 400.0, 300.0) => Rect; ());
            let got = hit(layer, 300.0, 250.0);
            send!(layer, c"removeFromSuperview"; ());
            if got != layer {
                return Err(format!(
                    "after the removal the observed view of the layer answers the hit {got:?} at a point of its frame, want itself"
                ));
            }
            Ok(())
        })();
        for view in [other, layer] {
            send!(view, c"removeObserver:forKeyPath:", observer => Id, key => Id; ());
        }
        send!(window, c"close"; ());
        for object in [layer, other, observer, window] {
            send!(object, c"release"; ());
        }
        // SAFETY: the pool pushed above, popped once on the same thread.
        unsafe { objc_autoreleasePoolPop(pool) };
        checked
    }
}

#[cfg(target_os = "macos")]
const TESTS: &[main_thread::MainTest] = &[(
    "an_observed_view_of_the_class_of_the_layer_keeps_its_hit_test",
    darwin::an_observed_view_of_the_class_of_the_layer_keeps_its_hit_test,
)];

/// Another system has no tests in this target.
#[cfg(not(target_os = "macos"))]
const TESTS: &[main_thread::MainTest] = &[];

fn main() {
    main_thread::run(TESTS);
}
