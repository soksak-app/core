//! The Windows implementation of the platform interface of the Tauri framework adapter. Launch activation, which Windows does
//! not implement, returns a "not implemented on windows" error.

use std::ffi::c_void;
use std::sync::Arc;

use soksak_host::application_log::log_error;
use soksak_host::framework::{self as port, PlatformWebview};
use soksak_host::platform::process_failure::{ProcessFailure, process_failure};
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
use webview2_com::ProcessFailedEventHandler;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetMenu;
use windows::core::Interface;

use super::{PageProcessEnd, Platform};

/// The Windows implementation of the platform interface.
pub(crate) struct Windows;

/// Returns the Windows implementation.
pub(crate) fn current() -> &'static dyn Platform {
    &Windows
}

impl Platform for Windows {
    fn prepare_window<'a>(
        &self,
        builder: tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>,
    ) -> Result<tauri::WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>, String> {
        // A window that is not focused at creation is shown with SW_SHOWNOACTIVATE, so opening it does not take the front.
        Ok(builder.focused(false))
    }

    fn platform_webview(
        &self,
        webview: &tauri::webview::PlatformWebview,
    ) -> port::Result<PlatformWebview> {
        // The pointers stay valid after these copies drop: the web view holds its controller and core until it closes.
        let controller = webview.controller();
        let mut parent = HWND::default();
        // SAFETY: the controller is valid and parent is valid for one write. A failure leaves the null pointer, which no window has.
        let window = match unsafe { controller.ParentWindow(&mut parent) } {
            Ok(()) => parent.0,
            Err(_) => std::ptr::null_mut(),
        };
        // SAFETY: the controller is valid. A controller that closed has no core, and it answers the null pointer.
        let core = unsafe { controller.CoreWebView2() };
        Ok(PlatformWebview {
            webview: core.map_or(std::ptr::null_mut(), |core| core.as_raw()),
            controller: controller.as_raw(),
            window,
        })
    }

    fn ns_window(&self, window: &tauri::Window) -> port::Result<*mut c_void> {
        Ok(window
            .hwnd()
            .map_err(|e| port::Error::from(e.to_string()))?
            .0)
    }

    /// Shows the window through tao, which holds its visibility, with the rule that keeps the front on the position change of that show. A
    /// window that did not take the rule stays hidden, because a show without it would take the front, and the failure is recorded.
    fn show_window(&self, window: &tauri::Window) -> port::Result<()> {
        let handle = self.ns_window(window)? as usize;
        let held = window.clone();
        window
            .run_on_main_thread(move || {
                let shown = soksak_host::platform::keep_front_on_show(handle)
                    .and_then(|()| held.show().map_err(|e| e.to_string()));
                if let Err(error) = shown {
                    soksak_host::application_log::log_error("window show", error);
                }
            })
            .map_err(crate::framework::error)
    }

    fn watch_page_process_end(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ended: PageProcessEnd,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        Ok(builder.plugin(process_failure_plugin(ended)))
    }

    /// Windows has one window system, so there is no display backend to select.
    fn select_display_backend(&self) -> Result<(), String> {
        Ok(())
    }

    /// Windows has one window system, so the display that the framework opened is the one that the host needs.
    fn check_display(&self) -> Result<(), String> {
        Ok(())
    }

    /// Windows activates no application at launch: the foreground lock of the system lets a process take the front only while the
    /// user works in it, and the show of each window keeps the front as it is. The launch without activation needs no step, and an
    /// activation that ignores other applications has no counterpart.
    fn launch_activation(
        &self,
        builder: tauri::Builder<tauri::Wry>,
        ignore_other_apps: bool,
    ) -> Result<tauri::Builder<tauri::Wry>, String> {
        if ignore_other_apps {
            drop(builder);
            return Err(
                "launch activation that ignores other applications is not implemented on windows"
                    .to_string(),
            );
        }
        Ok(builder)
    }

    /// Hides the menu bar of the window, which has no place under the page title bar: the title bar makes the whole window the
    /// client area, and Windows places a menu bar in the non-client area under the caption. The window keeps the menu, its
    /// subclass and its keys. `hide_menu` of Tauri drops the error of muda, so the window is read again after it, and a menu bar
    /// that stays is an error.
    fn place_application_menu(&self, window: &tauri::Window) -> Result<(), String> {
        let held = window.clone();
        let (sender, answer) = std::sync::mpsc::channel();
        window
            .run_on_main_thread(move || {
                let hidden = held.hide_menu().map_err(|e| e.to_string()).and_then(|()| {
                    let hwnd = held.hwnd().map_err(|e| e.to_string())?;
                    // SAFETY: GetMenu accepts any window handle and answers no menu for a window without one.
                    if unsafe { GetMenu(hwnd) }.is_invalid() {
                        Ok(())
                    } else {
                        Err(format!(
                            "window {}: the menu bar stays after it was hidden",
                            held.label()
                        ))
                    }
                });
                // default: a receiver that ended keeps no answer, because its caller already ended.
                let _ = sender.send(hidden);
            })
            .map_err(|e| e.to_string())?;
        answer.recv().map_err(|_| {
            format!(
                "window {}: the main thread ended before it hid the menu bar",
                window.label()
            )
        })?
    }
}

/// The plugin that reads the process failures of every web view, which Tauri does not offer on Windows. ended receives a web view that lost
/// its page.
fn process_failure_plugin(
    ended: impl Fn(&tauri::Webview) + Send + Sync + 'static,
) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let ended = Arc::new(ended);
    tauri::plugin::Builder::<tauri::Wry>::new("web-view-process")
        .on_webview_ready(move |webview| {
            let ended = ended.clone();
            let label = webview.label().to_string();
            let watched = webview.clone();
            let handled = webview.with_webview(move |view| {
                if let Err(error) = watch_process_failures(&view, watched, ended) {
                    log_error("web view process", format!("{label}: {error}"));
                }
            });
            if let Err(error) = handled {
                log_error("web view process", error);
            }
        })
        .build()
}

fn watch_process_failures(
    view: &tauri::webview::PlatformWebview,
    webview: tauri::Webview,
    ended: Arc<impl Fn(&tauri::Webview) + Send + Sync + 'static>,
) -> windows::core::Result<()> {
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, failure| {
        let Some(failure) = failure else {
            log_error(
                "web view process",
                "a process failure came without its arguments",
            );
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        // SAFETY: the system passes valid arguments, and kind is valid for one write.
        unsafe { failure.ProcessFailedKind(&mut kind) }?;
        match process_failure(kind.0) {
            ProcessFailure::PageEnded => ended(&webview),
            ProcessFailure::PageStays => soksak_host::application_log::log_info(
                "web view process",
                format!("{}: process failure {}", webview.label(), kind.0),
            ),
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: the controller is valid, and token is valid for one write. The subscription ends with the web view.
    unsafe {
        view.controller()
            .CoreWebView2()?
            .add_ProcessFailed(&handler, &mut token)
    }
}
