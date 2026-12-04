use super::*;

use ::windows::Win32::Foundation::{E_INVALIDARG, HWND};
use ::windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmGetWindowAttribute};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, IsWindow, IsWindowVisible, WINDOW_EX_STYLE,
    WS_OVERLAPPEDWINDOW,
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

// contract: platform.windows.window.preparation-turns-transitions-off
#[test]
fn the_preparation_turns_the_transitions_off_before_the_first_show() {
    let window = TestWindow::new();
    assert_eq!(prepare(window.handle()), Ok(()));
    assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    // The desktop window manager accepts the attribute only from DwmSetWindowAttribute: DwmGetWindowAttribute refuses it with
    // E_INVALIDARG also after the set, so the accepted set is the state that the test reads.
    let mut value = 0i32;
    let read = unsafe {
        DwmGetWindowAttribute(
            window.0,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw mut value).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    };
    assert_eq!(read.map_err(|e| e.code()), Err(E_INVALIDARG));
}

// contract: platform.windows.window.preparation-turns-transitions-off
#[test]
fn the_preparation_of_a_gone_window_names_the_hresult() {
    let window = TestWindow::new();
    let gone = window.handle();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let failure = prepare(gone).expect_err("a destroyed window was prepared");
    assert!(
        failure.starts_with(
            "window preparation: DwmSetWindowAttribute(DWMWA_TRANSITIONS_FORCEDISABLED): "
        ),
        "{failure}"
    );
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
