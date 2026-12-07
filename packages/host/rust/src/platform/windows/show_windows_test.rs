use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, IsWindowVisible, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
};
use ::windows::core::w;

use super::*;

/// A top-level window of the system class STATIC that this thread owns and that is not shown; it is destroyed when the value is
/// dropped.
struct HiddenWindow(HWND);

impl HiddenWindow {
    fn new() -> Self {
        // SAFETY: the class STATIC is registered by the system, and the window belongs to this thread.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("soksak show test"),
                WS_OVERLAPPEDWINDOW,
                40,
                40,
                320,
                200,
                None,
                None,
                None,
                None,
            )
        }
        .expect("create a window of the class STATIC");
        HiddenWindow(window)
    }

    fn handle(&self) -> Handle {
        self.0.0 as Handle
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread and is destroyed once.
        if let Err(error) = unsafe { DestroyWindow(self.0) } {
            eprintln!("destroy the window: {error}");
        }
    }
}

// The show of a hidden window makes it visible, and a second show of the shown window changes nothing and succeeds.
// contract: platform.windows.show.show-makes-a-hidden-window-visible
#[test]
fn a_show_makes_the_window_visible() {
    let window = HiddenWindow::new();
    // SAFETY: the window is alive.
    assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    show_window(window.handle()).unwrap();
    // SAFETY: as above.
    assert!(unsafe { IsWindowVisible(window.0) }.as_bool());
    show_window(window.handle()).unwrap();
    // SAFETY: as above.
    assert!(unsafe { IsWindowVisible(window.0) }.as_bool());
}

// The position rule is installed on a window of this thread once, and a second call changes nothing; a window that does not exist
// does not take it, and the error names the window.
// contract: platform.windows.show.position-rule-is-installed-once
#[test]
fn the_position_rule_is_installed_on_a_window_of_the_thread() {
    let window = HiddenWindow::new();
    keep_front_on_show(window.handle()).unwrap();
    keep_front_on_show(window.handle()).unwrap();
    show_window(window.handle()).unwrap();
    // SAFETY: the window is alive.
    assert!(unsafe { IsWindowVisible(window.0) }.as_bool());
    assert_eq!(
        keep_front_on_show(0),
        Err("window show: the window 0x0 did not take its position rule".to_string())
    );
}
