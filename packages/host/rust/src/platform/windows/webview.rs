//! The WebView2 of a window that takes its input and capture, and the way its DevTools protocol is called.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use ::windows::Win32::Foundation::{ERROR_INVALID_STATE, HWND};
use ::windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, IsWindow};
use ::windows::core::{BOOL, HSTRING, Interface, PCWSTR};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2, ICoreWebView2_2,
    ICoreWebView2_13, ICoreWebView2_20, ICoreWebView2Controller, ICoreWebView2Environment8,
    ICoreWebView2Environment13, ICoreWebView2FrameInfo2,
    ICoreWebView2ProcessExtendedInfoCollection,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, GetProcessExtendedInfosCompletedHandler,
    NavigationCompletedEventHandler, ProcessInfosChangedEventHandler,
};

use super::application_log::log_error;
use super::ui_thread::{after_on_ui_thread, error};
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
    /// The page process of the main web view: the renderer process that runs its main frame, 0 before one runs it. page_reads
    /// counts the reads of it that started, so the answer of an earlier read does not replace the answer of a later one, and
    /// processes is the subscription of the main web view to the changes of the processes of its environment.
    pub(super) page_process: Cell<u32>,
    pub(super) page_reads: Cell<u64>,
    pub(super) processes: RefCell<Option<ProcessWatch>>,
}

/// The subscription of a main web view to the ProcessInfosChanged event of its WebView2 environment. The environment outlives the
/// web view, so the subscription ends at the destruction of the window of the web view (end_process_watch), or with the entry of
/// the web view when the window is replaced first.
pub(super) struct ProcessWatch {
    environment: ICoreWebView2Environment8,
    token: i64,
}

impl Drop for ProcessWatch {
    fn drop(&mut self) {
        if let Err(failure) = unsafe { self.environment.remove_ProcessInfosChanged(self.token) } {
            log_error(
                "web view process",
                error("remove_ProcessInfosChanged", failure),
            );
        }
    }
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
        read_page_process(window);
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { core.add_NavigationCompleted(&loads, &mut token) }
        .map_err(|e| error("main webview loads", e))?;
    super::drawing_notice::watch(top, &core)?;
    *view.processes.borrow_mut() = Some(watch_processes(window, &core)?);
    VIEWS.with(|views| views.borrow_mut().insert(window, view));
    Ok(())
}

/// Subscribes to the changes of the processes of the WebView2 environment of core, a process that starts or ends, and reads the
/// page process of the main web view of window again at each change: the renderer of the main frame ends with a crash or is
/// replaced after a navigation to another site. WebView2 raises the event on the UI thread.
fn watch_processes(window: Handle, core: &ICoreWebView2) -> Result<ProcessWatch, String> {
    let environment = unsafe {
        core.cast::<ICoreWebView2_2>()
            .and_then(|core| core.Environment())
            .and_then(|environment| environment.cast::<ICoreWebView2Environment8>())
    }
    .map_err(|e| error("web view environment", e))?;
    let changed = ProcessInfosChangedEventHandler::create(Box::new(move |_, _| {
        read_page_process(window);
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { environment.add_ProcessInfosChanged(&changed, &mut token) }
        .map_err(|e| error("add_ProcessInfosChanged", e))?;
    Ok(ProcessWatch { environment, token })
}

/// Ends the subscription of the main web view of window to the processes of its environment, at the destruction of window, while
/// the UI thread that subscribed still runs: the entry of the web view stays until a later read finds its window gone or the
/// thread ends, and a call into WebView2 while a thread ends finds its objects gone.
pub(super) fn end_process_watch(window: Handle) {
    if let Ok(view) = view_of(window) {
        drop(view.processes.borrow_mut().take());
    }
}

/// The page process of the main web view of window, 0 before a renderer runs its main frame and for a window without a main web
/// view (docs/spec/exposure.md#methods).
pub(super) fn page_process(window: Handle) -> u32 {
    view_of(window).map_or(0, |view| view.page_process.get())
}

/// Reads the page process of the main web view of window again and records it when WebView2 answers. WebView2 names no renderer
/// of a web view: GetProcessExtendedInfos of the environment lists the frames that each renderer runs, and the renderer that runs
/// the main frame of the web view (ICoreWebView2_20::FrameId) is its page process. WebView2 answers on the UI thread in a later
/// turn of the message loop, so the facts of the window give the answer of the last read that completed. A window that closed has
/// no web view whose process a read records; a failure is written to the application log.
fn read_page_process(window: Handle) {
    let Ok(view) = view_of(window) else {
        return;
    };
    if let Err(failure) = request_page_process(window, &view) {
        log_error("web view process", failure);
    }
}

fn request_page_process(window: Handle, view: &View) -> Result<(), String> {
    let core = unsafe { view.controller.CoreWebView2() }.map_err(|e| error("web view", e))?;
    let mut frame = 0u32;
    let read = unsafe {
        core.cast::<ICoreWebView2_20>()
            .and_then(|core| core.FrameId(&mut frame))
    };
    match read {
        Ok(()) => {}
        // WebView2 answers ERROR_INVALID_STATE for the main frame of a web view that closed, whose renderers end, or that has no
        // page yet: no renderer runs its main frame, so it has no page process, and the answer of an earlier read is dropped.
        Err(failure) if failure.code() == ERROR_INVALID_STATE.to_hresult() => {
            view.page_reads.set(view.page_reads.get() + 1);
            view.page_process.set(0);
            return Ok(());
        }
        Err(failure) => return Err(error("main frame", failure)),
    }
    let environment = unsafe {
        core.cast::<ICoreWebView2_2>()
            .and_then(|core| core.Environment())
            .and_then(|environment| environment.cast::<ICoreWebView2Environment13>())
    }
    .map_err(|e| error("web view environment", e))?;
    let read = view.page_reads.get() + 1;
    view.page_reads.set(read);
    let answered =
        GetProcessExtendedInfosCompletedHandler::create(Box::new(move |result, infos| {
            let found = result
                .map_err(|e| error("GetProcessExtendedInfos", e))
                .and_then(|()| infos.ok_or_else(|| "GetProcessExtendedInfos: no list".to_string()))
                .and_then(|infos| renderer_of(frame, &infos));
            match found {
                // A window that closed meanwhile has no web view to record the process, and the answer of a later read replaces it.
                Ok(process) => {
                    if let Ok(view) = view_of(window)
                        && view.page_reads.get() == read
                    {
                        view.page_process.set(process);
                    }
                }
                Err(failure) => log_error("web view process", failure),
            }
            Ok(())
        }));
    unsafe { environment.GetProcessExtendedInfos(&answered) }
        .map_err(|e| error("GetProcessExtendedInfos", e))
}

/// The renderer process among infos that runs the frame whose identifier is frame, 0 when no renderer runs it.
fn renderer_of(
    frame: u32,
    infos: &ICoreWebView2ProcessExtendedInfoCollection,
) -> Result<u32, String> {
    let failed = |stage: &'static str| move |e: ::windows::core::Error| error(stage, e);
    let mut count = 0u32;
    unsafe { infos.Count(&mut count) }.map_err(failed("process list"))?;
    for index in 0..count {
        let info = unsafe { infos.GetValueAtIndex(index) }.map_err(failed("process"))?;
        let process = unsafe { info.ProcessInfo() }.map_err(failed("process"))?;
        let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
        unsafe { process.Kind(&mut kind) }.map_err(failed("process kind"))?;
        if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
            continue;
        }
        // The iterator reads the list of the frames, so the list is kept until the iteration ends: WebView2 states no reference of
        // an iterator to its list, and a list released before its iterator leaves the iterator on freed memory.
        let listed = unsafe { info.AssociatedFrameInfos() }.map_err(failed("process frames"))?;
        let frames = unsafe { listed.GetIterator() }.map_err(failed("process frames"))?;
        loop {
            let mut current = BOOL::default();
            unsafe { frames.HasCurrent(&mut current) }.map_err(failed("process frames"))?;
            if !current.as_bool() {
                break;
            }
            let mut id = 0u32;
            unsafe {
                frames
                    .GetCurrent()
                    .and_then(|each| each.cast::<ICoreWebView2FrameInfo2>())
                    .and_then(|each| each.FrameId(&mut id))
            }
            .map_err(failed("process frame"))?;
            if id == frame {
                let mut pid = 0i32;
                unsafe { process.ProcessId(&mut pid) }.map_err(failed("process id"))?;
                return u32::try_from(pid)
                    // default: a negative process id is no process, which the error below names with its value.
                    .ok()
                    .filter(|pid| *pid > 0)
                    .ok_or_else(|| {
                        format!("the renderer of the main frame has the process id {pid}")
                    });
            }
            let mut more = BOOL::default();
            unsafe { frames.MoveNext(&mut more) }.map_err(failed("process frames"))?;
        }
        drop(frames);
        drop(listed);
    }
    Ok(0)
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
        page_process: Cell::default(),
        page_reads: Cell::default(),
        processes: RefCell::default(),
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

/// Applies the light or the dark appearance to the main web view and its window: the caption of the window through the desktop window
/// manager, the window buttons that the platform draws (docs/spec/hosts.md#window-buttons), and the preferred color scheme of the profile
/// of the web view, from which WebView2 derives `prefers-color-scheme` of its pages and the colors of its own interface, as the appearance
/// of the window decides both on the other systems. The profile belongs to every web view of the same profile, so the color scheme
/// applies to each of them, as one GTK theme applies to every window of a process on Linux. The web view is the one that register made
/// the main web view of its window. Call it on the UI thread.
pub fn set_main_appearance(view: &PlatformWebview, dark: bool) -> Result<(), String> {
    let controller = unsafe { ICoreWebView2Controller::from_raw_borrowed(&view.controller) }
        .ok_or("the web view has no controller")?;
    let window = top_window(controller)?;
    if view_of(window.0 as Handle)?.controller.as_raw() != view.controller {
        return Err("the web view is not the registered main web view of its window".into());
    }
    super::window::set_dark_caption(window.0 as Handle, dark)?;
    super::window_buttons::set_buttons_dark(window.0 as Handle, dark)?;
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

/// The class of the native views (docs/spec/hosts.md#windows-state).
const NATIVE_VIEW_CLASS: PCWSTR = ::windows::core::w!("soksak-native-view");

thread_local! {
    /// The native view of each window that asked for one, by that window.
    static NATIVE_VIEWS: RefCell<HashMap<Handle, Handle>> = RefCell::default();
}

/// Registers the class of the native views once.
fn register_native_view_class() -> Result<(), String> {
    use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use ::windows::Win32::UI::WindowsAndMessaging::{RegisterClassExW, WNDCLASSEXW};
    static REGISTERED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("native view module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(native_view_procedure),
                hInstance: instance.into(),
                lpszClassName: NATIVE_VIEW_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "native view class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of a native view. It answers a hit test with HTTRANSPARENT, so the system gives the pointer to the window under
/// it in the same thread, the content of the framework, and it keeps its window region the union of the shown parts of its child
/// windows: it watches each child window of its thread from its creation and sets the region again when a child window is created or
/// destroyed (surface.rs).
unsafe extern "system" fn native_view_procedure(
    window: HWND,
    message: u32,
    wparam: ::windows::Win32::Foundation::WPARAM,
    lparam: ::windows::Win32::Foundation::LPARAM,
) -> ::windows::Win32::Foundation::LRESULT {
    use ::windows::Win32::Foundation::LRESULT;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, HTTRANSPARENT, WM_CREATE, WM_DESTROY, WM_NCHITTEST, WM_PARENTNOTIFY,
    };
    match message {
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        WM_PARENTNOTIFY => {
            let child = HWND(lparam.0 as *mut c_void);
            match (wparam.0 & 0xffff) as u32 {
                WM_CREATE => super::surface::view_child_created(window, child),
                WM_DESTROY => super::surface::view_child_destroyed(window, child),
                _ => {}
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The native view of window, a hidden child window of it of the class `soksak-native-view` with an empty window region, which the
/// framework places in its content and shows, and in which the surface hosts of a window without a main web view lie
/// (docs/spec/native-surfaces.md#surface-hosts-on-windows). Each call for one window returns the same view while the view is a window
/// inside window, also after the framework moved it into a child window of window; a destroyed view is made again. Call it on the UI
/// thread, whose message loop runs the window.
pub fn native_view(window: Handle) -> Result<Handle, String> {
    use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN,
        WS_CLIPSIBLINGS,
    };
    let top = HWND(window as *mut c_void);
    if !unsafe { IsWindow(Some(top)) }.as_bool() {
        return Err(format!("native view: {window:#x} names no window"));
    }
    if let Some(view) = known_native_view(top) {
        return Ok(view.0 as Handle);
    }
    register_native_view_class()?;
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map_err(|e| error("native view module", e))?;
    let view = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            NATIVE_VIEW_CLASS,
            PCWSTR::null(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(top),
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|e| error("native view creation", e))?;
    if let Err(failure) = super::surface::set_view_region(view) {
        // The view that this function created is destroyed, so a later call makes it again.
        let _destroyed = unsafe { DestroyWindow(view) };
        return Err(failure);
    }
    NATIVE_VIEWS.with(|views| views.borrow_mut().insert(window, view.0 as Handle));
    Ok(view.0 as Handle)
}

/// Places the native view of window over the whole client area of window, directly below the window buttons of window or at the top
/// of its child windows without them, and shows it without activating it. The framework of a window without a main web view calls it
/// when it composes the window and again after each resize (K2 of docs/spec/hosts.md#gpuikit-decisions). Returns the view, which stays
/// a direct child window of window. Call it on the UI thread, whose message loop runs the window.
pub fn fill_native_view(window: Handle) -> Result<Handle, String> {
    use ::windows::Win32::Foundation::RECT;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetParent, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
    };
    let view = native_view(window)?;
    let top = HWND(window as *mut c_void);
    let view_window = HWND(view as *mut c_void);
    // default: a view without a parent is no child of window, which the comparison refuses.
    if unsafe { GetParent(view_window) }.ok() != Some(top) {
        return Err(format!(
            "native view: the view {view:#x} of {window:#x} is no direct child window of it"
        ));
    }
    let mut client = RECT::default();
    unsafe { GetClientRect(top, &mut client) }.map_err(|e| error("native view client area", e))?;
    unsafe {
        SetWindowPos(
            view_window,
            Some(super::window_buttons::top_place(top)),
            0,
            0,
            client.right - client.left,
            client.bottom - client.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
    }
    .map_err(|e| error("native view placement", e))?;
    Ok(view)
}

/// The native view that window has, or None when it has none: a view that was destroyed, or a handle that the system gave again to a
/// window inside another window, is not the view of window and is forgotten.
pub(super) fn known_native_view(window: HWND) -> Option<HWND> {
    let key = window.0 as Handle;
    let view = HWND(NATIVE_VIEWS.with(|views| views.borrow().get(&key).copied())? as *mut c_void);
    if unsafe { IsWindow(Some(view)) }.as_bool() && unsafe { GetAncestor(view, GA_ROOT) } == window {
        return Some(view);
    }
    NATIVE_VIEWS.with(|views| views.borrow_mut().remove(&key));
    None
}

#[cfg(test)]
#[path = "webview_test.rs"]
pub(super) mod tests;
