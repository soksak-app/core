//! The WebView2 of a window that takes its input and capture, and the way its DevTools protocol is called.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, IsWindow};
use ::windows::core::{HSTRING, Interface, PCWSTR};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    ICoreWebView2, ICoreWebView2_13, ICoreWebView2Controller,
};
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, NavigationCompletedEventHandler};

use super::ui_thread::{after_on_ui_thread, error};
use crate::application_log::log_error;
use crate::framework::PlatformWebview;
use crate::platform::Handle;
use crate::platform::devtools_input::{
    After, Call, Complete, InputQueue, PressState, Transport, forget_virtual_key,
};

/// The WebView2 of a window that takes the input of the window.
pub(super) struct View {
    pub(super) window: HWND,
    pub(super) controller: ICoreWebView2Controller,
    pub(super) presses: RefCell<PressState>,
    pub(super) queue: InputQueue,
    /// The marked text that the last step of input.text left in the page, empty without a composition.
    pub(super) marked: RefCell<String>,
    /// Whether the first navigation of the main web view completed, and whether reveal_after_load cloaked the window until then.
    pub(super) loaded: Cell<bool>,
    pub(super) reveal_pending: Cell<bool>,
    /// The drawing notices of the main page and the waits for them (drawing_notice.rs).
    pub(super) notices: super::drawing_notice::Notices,
}

thread_local! {
    /// The web views of the UI thread, by window. COM objects of a web view belong to that thread.
    static VIEWS: RefCell<HashMap<Handle, Rc<View>>> = RefCell::default();
}

/// Sends the calls of a queue through ICoreWebView2::CallDevToolsProtocolMethod.
struct ProtocolTransport(ICoreWebView2);

impl Transport for ProtocolTransport {
    fn send(&self, call: &Call, complete: Complete) -> Result<(), String> {
        let method = call.method;
        let handler =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _value| {
                complete(result.map_err(|e| e.to_string()));
                Ok(())
            }));
        let name = HSTRING::from(method);
        let params = HSTRING::from(call.params.as_str());
        unsafe {
            self.0.CallDevToolsProtocolMethod(
                PCWSTR(name.as_ptr()),
                PCWSTR(params.as_ptr()),
                &handler,
            )
        }
        .map_err(|e| error(method, e))
    }
}

pub(super) fn after() -> After {
    Rc::new(after_on_ui_thread)
}

/// Makes a web view take the input and the capture of its window, the top-level window of the parent window of its controller. The first
/// web view of a window is its main web view, which the host registers before any other through [`set_main`]. Call it on the UI thread,
/// while the controller of the view is valid.
pub fn register(view: &PlatformWebview) -> Result<bool, String> {
    super::ui_thread::start_task_window()?;
    let controller = unsafe { ICoreWebView2Controller::from_raw_borrowed(&view.controller) }
        .ok_or("the web view has no controller")?
        .clone();
    let window = top_window(&controller)?;
    let entered = new_view(window, controller)?;
    VIEWS.with(|views| {
        live_views(&mut views.borrow_mut())
            .entry(window.0 as Handle)
            .or_insert(entered);
    });
    Ok(true)
}

/// Registers the main web view of a window: the WebView2 whose ICoreWebView2Controller is main takes the input and the capture of window,
/// as the main web view of the other systems does. The main web view of a window is the web view of that window that the host registers
/// first, so a second registration of the same web view changes nothing, and a web view of another window or a second web view is
/// refused. The window of a web view is the top-level window of the parent window of its controller: wry creates the controller in a
/// container child window of the window of the framework, and the window operations of the host, such as the preparation by the
/// desktop window manager, act on a top-level window. Call it on the UI thread, while the controller is valid.
pub fn set_main(window: Handle, main: Handle) -> Result<(), String> {
    super::ui_thread::start_task_window()?;
    let address = main as *mut c_void;
    let controller = unsafe { ICoreWebView2Controller::from_raw_borrowed(&address) }
        .ok_or("main webview identity: the web view has no controller")?
        .clone();
    let top = top_window(&controller)?;
    if top.0 as Handle != window {
        return Err(format!(
            "main webview identity: the web view {main:#x} belongs to the window {:#x}, not to {window:#x}",
            top.0 as Handle
        ));
    }
    let known = VIEWS.with(|views| live_views(&mut views.borrow_mut()).get(&window).cloned());
    if let Some(known) = known {
        let registered = known.controller.as_raw() as Handle;
        if registered == main {
            return Ok(());
        }
        return Err(format!(
            "main webview identity: the window {window:#x} has the main web view {registered:#x}, not {main:#x}"
        ));
    }
    let core = unsafe { controller.CoreWebView2() }.map_err(|e| error("web view", e))?;
    let view = new_view(top, controller)?;
    // The host registers the main web view in the step that created its window, so the subscription precedes the first completion,
    // which WebView2 raises in a later turn of the message loop. The subscription ends with the web view.
    let loads = NavigationCompletedEventHandler::create(Box::new(move |_, _| {
        load_ended(window);
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { core.add_NavigationCompleted(&loads, &mut token) }
        .map_err(|e| error("main webview loads", e))?;
    super::drawing_notice::watch(top, &core)?;
    VIEWS.with(|views| views.borrow_mut().insert(window, view));
    Ok(())
}

/// Records the end of a load of the main web view of window, also of a load that failed, and ends the cloak of a reveal that waits for the
/// first one.
fn load_ended(window: Handle) {
    let view = match view_of(window) {
        Ok(view) => view,
        Err(failure) => return log_error("window reveal", failure),
    };
    view.loaded.set(true);
    if view.reveal_pending.replace(false)
        && let Err(failure) = super::window::set_cloaked(window, false)
    {
        log_error("window reveal", failure);
    }
}

/// The window of a web view: the top-level window of the parent window of its controller, which is that parent window when the
/// controller is created in a top-level window.
fn top_window(controller: &ICoreWebView2Controller) -> Result<HWND, String> {
    let mut parent = HWND::default();
    unsafe { controller.ParentWindow(&mut parent) }.map_err(|e| error("web view window", e))?;
    let top = unsafe { GetAncestor(parent, GA_ROOT) };
    if top.is_invalid() {
        return Err(format!(
            "web view window: the parent window {:#x} of the web view has no top-level window",
            parent.0 as Handle
        ));
    }
    Ok(top)
}

/// The entry of a web view of window.
fn new_view(window: HWND, controller: ICoreWebView2Controller) -> Result<Rc<View>, String> {
    let core = unsafe { controller.CoreWebView2() }.map_err(|e| error("web view", e))?;
    Ok(Rc::new(View {
        window,
        queue: InputQueue::new(Box::new(ProtocolTransport(core)), after()),
        controller,
        presses: RefCell::default(),
        marked: RefCell::default(),
        loaded: Cell::default(),
        reveal_pending: Cell::default(),
        notices: Default::default(),
    }))
}

/// The web views of the windows that exist. A window that closed left its entry, and the system may give its handle to a new window.
fn live_views(views: &mut HashMap<Handle, Rc<View>>) -> &mut HashMap<Handle, Rc<View>> {
    views.retain(|_, known| {
        let live = unsafe { IsWindow(Some(known.window)) }.as_bool();
        if !live {
            forget_virtual_key(&known.queue);
        }
        live
    });
    views
}

/// The registered main web view whose ICoreWebView2Controller is main, the identity of a web view.
pub(super) fn main_view(main: Handle) -> Result<Rc<View>, String> {
    VIEWS
        .with(|views| {
            live_views(&mut views.borrow_mut())
                .values()
                .find(|view| view.controller.as_raw() as Handle == main)
                .cloned()
        })
        .ok_or_else(|| format!("the web view {main:#x} is no registered main web view"))
}

pub(super) fn view_of(window: Handle) -> Result<Rc<View>, String> {
    VIEWS
        .with(|views| views.borrow().get(&window).cloned())
        .ok_or_else(|| format!("the window {window:#x} has no web view"))
}

/// The identity of a web view: the address of its ICoreWebView2Controller, which the framework holds until the web view closes.
pub fn id(view: &PlatformWebview) -> Result<Handle, String> {
    if view.controller.is_null() {
        return Err("webview identity: the web view has no controller".into());
    }
    Ok(view.controller as Handle)
}

/// Applies the light or the dark appearance to the main web view and its window: the caption of the window, with its caption buttons,
/// through the desktop window manager, and the preferred color scheme of the profile of the web view, from which WebView2 derives
/// `prefers-color-scheme` of its pages and the colors of its own interface, as the appearance of the window decides both on the other
/// systems. The profile belongs to every web view of the same profile, so the color scheme applies to each of them, as one GTK theme
/// applies to every window of a process on Linux. The web view is the one that register made the main web view of its window. Call it
/// on the UI thread.
pub fn set_main_appearance(view: &PlatformWebview, dark: bool) -> Result<(), String> {
    let controller = unsafe { ICoreWebView2Controller::from_raw_borrowed(&view.controller) }
        .ok_or("the web view has no controller")?;
    let window = top_window(controller)?;
    if view_of(window.0 as Handle)?.controller.as_raw() != view.controller {
        return Err("the web view is not the registered main web view of its window".into());
    }
    super::window::set_dark_caption(window.0 as Handle, dark)?;
    let core = unsafe { controller.CoreWebView2() }.map_err(|e| error("web view", e))?;
    let profile = unsafe {
        core.cast::<ICoreWebView2_13>()
            .and_then(|core| core.Profile())
    }
    .map_err(|e| error("web view profile", e))?;
    let scheme = if dark {
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
    } else {
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
    };
    unsafe { profile.SetPreferredColorScheme(scheme) }
        .map_err(|e| error("web view color scheme", e))
}

#[cfg(test)]
#[path = "webview_test.rs"]
pub(super) mod tests;
