use super::*;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, IsWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
};
use ::windows::core::w;

use crate::platform::Handle;

/// A hidden top-level window that a test creates on its thread and that ends with the test.
pub(in crate::platform) struct TestWindow(pub(in crate::platform) HWND);

impl TestWindow {
    pub(in crate::platform) fn new() -> Self {
        // The system registers the class STATIC for every process, so the test registers no class of its own.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("soksak test window"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                640,
                480,
                None,
                None,
                None,
                None,
            )
        }
        .expect("the test window was not created");
        Self(window)
    }

    pub(in crate::platform) fn handle(&self) -> Handle {
        self.0.0 as Handle
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // A test that destroyed its window already leaves nothing to destroy.
        if unsafe { IsWindow(Some(self.0)) }.as_bool() {
            unsafe { DestroyWindow(self.0) }.expect("the test window was not destroyed");
        }
    }
}

// contract: platform.windows.window.resize-animation-needs-no-process-setting
#[test]
fn the_instant_resize_changes_nothing_for_the_process() {
    assert_eq!(instant_window_resize(), Ok(()));
}

// contract: platform.windows.window.handle-is-the-framework-hwnd
#[test]
fn the_handle_of_a_window_is_its_hwnd() {
    let window = TestWindow::new();
    assert_eq!(native_handle(window.0.0), Ok(window.handle()));
}

// contract: platform.windows.window.handle-is-the-framework-hwnd
#[test]
fn an_address_that_names_no_window_has_no_handle() {
    let window = TestWindow::new();
    let gone = window.0.0;
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    assert_eq!(
        native_handle(gone),
        Err(format!("native window handle: {gone:p} is no window"))
    );
    assert_eq!(
        native_handle(std::ptr::null_mut()),
        Err(format!(
            "native window handle: {:p} is no window",
            std::ptr::null_mut::<std::ffi::c_void>()
        ))
    );
}
