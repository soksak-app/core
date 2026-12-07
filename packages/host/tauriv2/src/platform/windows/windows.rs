//! The Windows implementation of the platform interface of the Tauri framework adapter. Launch activation, which Windows does
//! not implement, returns a "not implemented on windows" error.

use std::ffi::c_void;
use std::sync::Arc;

use soksak_host::application_log::log_error;
use soksak_host::framework::{self as port, PlatformWebview};
use soksak_host::platform::process_failure::{ProcessFailure, process_failure};
use tauri_plugin_deep_link::DeepLinkExt;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
use webview2_com::ProcessFailedEventHandler;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::WindowsAndMessaging::{GetMenu, GetPropW, RemovePropW, SetPropW};
use windows::core::{HSTRING, Interface};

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
        // SAFETY: the controller is valid and parent is valid for one write.
        unsafe { controller.ParentWindow(&mut parent) }.map_err(|error| {
            port::Error::from(format!("the web view has no parent window: {error}"))
        })?;
        // SAFETY: the controller is valid. A controller that closed has no core and answers an error.
        let core = unsafe { controller.CoreWebView2() }
            .map_err(|error| port::Error::from(format!("the web view has no core: {error}")))?;
        Ok(PlatformWebview {
            webview: core.as_raw(),
            controller: controller.as_raw(),
            window: parent.0,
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

    /// WebView2 has no custom scheme here: wry serves each custom protocol `<scheme>://<host>` at `http://<scheme>.<host>`, as
    /// Tauri documents for `register_asynchronous_uri_scheme_protocol` on Windows, because Tauri leaves its https form off. The
    /// main page `tauri://localhost` therefore has the origin `http://tauri.localhost`.
    fn page_origin(&self) -> &'static str {
        "http://tauri.localhost"
    }

    /// WebView2 refuses a cross-origin request of a scheme that is not http or https (`CorsDisabledScheme`), so the page requests a
    /// document `soksak://<owner>/<path>` at `http://soksak.<owner>.localhost/<path>`: wry serves a custom protocol
    /// `<scheme>://<rest>` at `http://<scheme>.<rest>`, which Tauri documents as `http://<scheme>.localhost/<path>`, and the owner
    /// under `localhost` keeps one origin for each owner on a loopback name. wry gives the handler that request as
    /// `soksak://<owner>.localhost/<path>`.
    fn scheme_document(&self, address: &tauri::http::Uri) -> (String, String) {
        soksak_host::start::owner_in_local_host(address)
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

    /// The official plugin `tauri-plugin-deep-link` receives the links of the `soksak` scheme.
    fn add_deep_link_plugin(
        &self,
        builder: tauri::Builder<tauri::Wry>,
    ) -> tauri::Builder<tauri::Wry> {
        builder.plugin(tauri_plugin_deep_link::init())
    }

    /// The plugin passes each later link through `on_open_url` and the link that started the application through
    /// `get_current`.
    fn receive_deep_links(&self, app: &tauri::AppHandle, host: &port::AppHandle) {
        let opened = host.clone();
        app.deep_link().on_open_url(move |event| {
            for url in event.urls() {
                soksak_host::deep_link::open(&opened, url.to_string());
            }
        });
        match app.deep_link().get_current() {
            Ok(Some(urls)) => {
                for url in urls {
                    soksak_host::deep_link::open(host, url.to_string());
                }
            }
            Ok(None) => {}
            Err(error) => log_error("deep link", format!("launch URL: {error}")),
        }
    }

    /// Hides the menu bar of the window, which has no place under the page title bar: the title bar makes the whole window the
    /// client area, and Windows places a menu bar in the non-client area under the caption. The window keeps the menu, its
    /// subclass and its keys. `hide_menu` of Tauri drops the error of muda, so the window is read again after it, and a menu bar
    /// that stays is an error. The window then gives the host its menu, the popup menu of the application menu, under the window
    /// property of the application menu (docs/spec/hosts.md#menu-titles).
    fn place_application_menu(&self, window: &tauri::Window) -> Result<(), String> {
        let held = window.clone();
        let (sender, answer) = std::sync::mpsc::channel();
        window
            .run_on_main_thread(move || {
                let hidden = held.hide_menu().map_err(|e| e.to_string()).and_then(|()| {
                    let hwnd = held.hwnd().map_err(|e| e.to_string())?;
                    // SAFETY: GetMenu accepts any window handle and answers no menu for a window without one.
                    if !unsafe { GetMenu(hwnd) }.is_invalid() {
                        return Err(format!(
                            "window {}: the menu bar stays after it was hidden",
                            held.label()
                        ));
                    }
                    match held.menu() {
                        Some(menu) => give_menu(&held, hwnd, &menu),
                        None => Ok(()),
                    }
                });
                // The caller waits for the answer until it comes, so only a caller that ended leaves the answer without a reader.
                if let Err(std::sync::mpsc::SendError(hidden)) = sender.send(hidden) {
                    log_error(
                        "application menu",
                        format!(
                            "window {}: the hide of the menu bar ended after its caller: {hidden:?}",
                            held.label()
                        ),
                    );
                }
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

/// Sets the popup menu of menu as the window property of the application menu of window, whose host reads it. The first set
/// registers the removal of the property at the destruction of the window, which empties the property list of a window.
fn give_menu(
    window: &tauri::Window,
    hwnd: HWND,
    menu: &tauri::menu::Menu<tauri::Wry>,
) -> Result<(), String> {
    use tauri::menu::ContextMenu as _;
    let name = HSTRING::from(soksak_host::menu::WINDOW_MENU_PROPERTY);
    let popup = menu.hpopupmenu().map_err(|e| e.to_string())?;
    // SAFETY: GetPropW accepts any window handle and answers no handle for a window without the property.
    let first = unsafe { GetPropW(hwnd, &name) }.is_invalid();
    // SAFETY: the window is a window of this thread, and the popup menu lives while the application menu does, which the next
    // set_menu replaces together with the property.
    unsafe { SetPropW(hwnd, &name, Some(HANDLE(popup as *mut c_void))) }.map_err(|error| {
        format!(
            "window {}: the window does not take the menu property: {error}",
            window.label()
        )
    })?;
    if first {
        let (label, handle) = (window.label().to_string(), hwnd.0 as usize);
        window.on_window_event(move |event| {
            if !matches!(event, tauri::WindowEvent::Destroyed) {
                return;
            }
            // SAFETY: Tauri delivers Destroyed while the window handles WM_NCDESTROY, so the window is still a window.
            let removed = unsafe {
                RemovePropW(
                    HWND(handle as *mut c_void),
                    &HSTRING::from(soksak_host::menu::WINDOW_MENU_PROPERTY),
                )
            };
            if let Err(error) = removed {
                log_error(
                    "application menu",
                    format!(
                        "window {label}: the menu property of the closed window stays: {error}"
                    ),
                );
            }
        });
    }
    Ok(())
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

#[cfg(test)]
#[path = "../../../tests/platform/windows/scheme_test.rs"]
mod scheme_test;
#[cfg(test)]
#[path = "../../../tests/platform/windows/windows_test.rs"]
mod tests;
