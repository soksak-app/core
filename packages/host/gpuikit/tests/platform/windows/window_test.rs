//! The tests of the Windows implementation of the GPUI framework adapter on the desktop of a signed-in session, which the target
//! tests/platform/windows/windows_window_test.rs runs on the main thread of its process.

use gpui_kit as gpui;
use gpui_kit::AppContext as _;

/// The empty root view of the GPUI window.
struct Empty;

impl gpui::Render for Empty {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        gpui::div()
    }
}

/// Runs work with a GPUI window of the Windows application of the adapter on the main thread and returns its answer.
fn with_window(
    work: impl FnOnce(&mut gpui::Window, &mut gpui::App) -> Result<(), String> + 'static,
) -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = windows::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let answered = (|| {
            let bounds = gpui::Bounds {
                origin: gpui::Point::new(gpui::px(100.), gpui::px(100.)),
                size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
            };
            let window = cx
                .open_window(
                    gpui::WindowOptions {
                        window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |_, cx| cx.new(|_| Empty),
                )
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, cx| work(window, cx))
                .map_err(|error| format!("window update: {error}"))?
        })();
        *shared.borrow_mut() = Some(answered);
        // The event loop of GPUI starts after this callback, so the quit runs in a task of that loop.
        cx.spawn(async move |cx| cx.update(|cx| cx.quit())).detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it started".to_string()))
}

// contract: gpuikit.platform.windows-application-opens-a-gpui-window
pub fn the_windows_application_opens_a_gpui_window() -> Result<(), String> {
    with_window(|window, _| {
        let gpu = window.gpu_specs().ok_or("GPUI gave no GPU of the window")?;
        println!(
            "gpu: {} / {} / {} (software: {})",
            gpu.device_name, gpu.driver_name, gpu.driver_info, gpu.is_software_emulated
        );
        Ok(())
    })
}

/// Whether two logical lengths name the same physical pixel at scale.
fn same_length(a: f64, b: f64, scale: f64) -> bool {
    ((a - b) * scale).abs() < 1.0
}

// contract: gpuikit.platform.windows-window-operations-act-on-the-hwnd
pub fn the_window_operations_act_on_the_hwnd_of_the_gpui_window() -> Result<(), String> {
    use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};
    use soksak_host_gpuikit::platform::windows::{self, window};
    use std::sync::{Arc, Mutex, PoisonError};

    with_window(|gpui_window, _| {
        let handle = windows::parent_window(gpui_window)?.window();
        let events = Arc::new(Mutex::new(Vec::<WindowEvent>::new()));
        let sink = Arc::clone(&events);
        // default: a poisoned lock still holds the list, which the test reads after the operations.
        window::observe(
            handle,
            Box::new(move |event| {
                sink.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(*event)
            }),
        )?;
        window::set_title(handle, "soksak 창 test")?;
        let title = window::title(handle)?;
        if title != "soksak 창 test" {
            return Err(format!("the title is {title:?} after it was set"));
        }
        let scale = window::scale_factor(handle)?;
        if scale <= 0.0 {
            return Err(format!("the scale factor is {scale}"));
        }
        window::set_size(handle, LogicalSize::new(500.0, 300.0))?;
        let size = window::size(handle)?;
        if !same_length(size.width, 500.0, scale) || !same_length(size.height, 300.0, scale) {
            return Err(format!("the size is {size:?} after 500x300 was set"));
        }
        window::set_position(handle, LogicalPosition::new(140.0, 120.0))?;
        let position = window::position(handle)?;
        if !same_length(position.x, 140.0, scale) || !same_length(position.y, 120.0, scale) {
            return Err(format!(
                "the position is {position:?} after 140,120 was set"
            ));
        }
        window::maximize(handle)?;
        if !window::is_maximized(handle)? {
            return Err("the window is not maximized after maximize".to_string());
        }
        window::unmaximize(handle)?;
        if window::is_maximized(handle)? {
            return Err("the window is maximized after unmaximize".to_string());
        }
        if window::is_fullscreen(handle)? {
            return Err("a window with its caption is reported in full screen".to_string());
        }
        if window::is_minimized(handle)? {
            return Err("a shown window is reported minimized".to_string());
        }
        let events = events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for expected in [WindowEvent::Resized, WindowEvent::Moved] {
            if !events.contains(&expected) {
                return Err(format!(
                    "the listener received {events:?}, without {expected:?}"
                ));
            }
        }
        window::close_window(handle)
    })
}

/// The place of the child web view in the window, in logical pixels.
const VIEW: (f64, f64, f64, f64) = (40.0, 40.0, 320.0, 200.0);

/// The size of the client area to which the test resizes the window, in logical pixels.
const RESIZED: (f64, f64) = (500.0, 400.0);

/// The time limit of each wait of the web view test, after which it fails.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// The colour of the client area of window at the logical point (x, y), as `0x00BBGGRR`, read from the drawing of the window
/// with its child windows through PrintWindow.
fn client_pixel(window: *mut std::ffi::c_void, x: f64, y: f64) -> Result<u32, String> {
    use ::windows::Win32::Foundation::{HWND, RECT};
    use ::windows::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetPixel,
        ReleaseDC, SelectObject,
    };
    use ::windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use ::windows::Win32::UI::WindowsAndMessaging::GetClientRect;

    let handle = HWND(window);
    let scale = soksak_host_gpuikit::platform::windows::window::scale_factor(window)?;
    let mut rect = RECT::default();
    // SAFETY: the handle names the window of the test, and every object created here is released before the return.
    unsafe {
        GetClientRect(handle, &mut rect).map_err(|error| format!("client rect: {error}"))?;
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, rect.right, rect.bottom);
        let previous = SelectObject(memory, bitmap.into());
        // PW_CLIENTONLY (1) | PW_RENDERFULLCONTENT (2): the client area as the desktop window manager composes it.
        let printed = PrintWindow(handle, memory, PRINT_WINDOW_FLAGS(3)).as_bool();
        let colour = GetPixel(memory, (x * scale) as i32, (y * scale) as i32);
        SelectObject(memory, previous);
        let deleted = DeleteObject(bitmap.into()).as_bool();
        let freed = DeleteDC(memory).as_bool();
        ReleaseDC(None, screen);
        if !printed || !deleted || !freed {
            return Err(format!(
                "PrintWindow {printed}, bitmap deletion {deleted}, DC deletion {freed}"
            ));
        }
        Ok(colour.0)
    }
}

/// The colour of a pixel of the page of the web view test: red, as `0x00BBGGRR`.
const PAGE_RED: u32 = 0x0000_00ff;

// The web view is a child of the HWND of the GPUI window, so it lies over the drawing of GPUI; WebView2 reports no event when
// its drawing reaches the composition of the desktop, so the test reads the pixels of the window until they show the page.
// contract: gpuikit.platform.windows-child-web-view-covers-the-gpui-drawing
pub fn a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size()
-> Result<(), String> {
    use soksak_host::framework::LogicalSize;
    use soksak_host_gpuikit::platform::windows::{self, window};
    use std::cell::RefCell;
    use std::rc::Rc;

    let error: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let application = windows::application()?;
    let shared = Rc::clone(&error);
    application.run(move |cx: &mut gpui::App| {
        let error = shared;
        let fail = |error: &Rc<RefCell<Option<String>>>, cx: &mut gpui::App, text: String| {
            *error.borrow_mut() = Some(text);
            cx.quit();
        };
        let bounds = gpui::Bounds {
            origin: gpui::Point::new(gpui::px(100.), gpui::px(100.)),
            size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
        };
        let opened = cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Empty),
        );
        let opened = match opened {
            Ok(opened) => opened,
            Err(failure) => return fail(&error, cx, format!("open window: {failure}")),
        };
        let (sender, mut answers) = futures::channel::mpsc::unbounded::<String>();
        let built = opened.update(cx, |_, gpui_window, _| {
            let parent = windows::parent_window(gpui_window)?;
            let builder = wry::WebViewBuilder::new()
                .with_ipc_handler(move |request| {
                    // default: a receiver that ended keeps no answer, because the test already ended.
                    let _ = sender.unbounded_send(request.body().clone());
                })
                .with_html(
                    "<!doctype html><body style=\"margin:0;background:#ff0000\"><script>const report = () => \
                     window.ipc.postMessage(`${innerWidth}x${innerHeight}`); \
                     addEventListener('load', report); addEventListener('resize', report);</script>",
                );
            let bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(VIEW.0, VIEW.1).into(),
                size: wry::dpi::LogicalSize::new(VIEW.2, VIEW.3).into(),
            };
            let view = windows::build_child(builder, &parent, bounds)
                .map_err(|failure| format!("child web view: {failure}"))?;
            let handles = windows::webview_handles(&view)?;
            // wry places the controller in a container window that it creates as a child of the given parent.
            // SAFETY: IsChild accepts any values and answers whether the second window descends from the first.
            let contained = unsafe {
                ::windows::Win32::UI::WindowsAndMessaging::IsChild(
                    ::windows::Win32::Foundation::HWND(parent.window()),
                    ::windows::Win32::Foundation::HWND(handles.window),
                )
            };
            if !contained.as_bool() {
                return Err(format!(
                    "the window {:?} of the web view is no child of the GPUI window {:?}",
                    handles.window,
                    parent.window()
                ));
            }
            let view = Box::into_raw(Box::new(view));
            windows::place(view, parent.window());
            Ok((view as usize, parent.window() as usize))
        });
        let (view, handle) = match built {
            Ok(Ok(built)) => built,
            Ok(Err(failure)) => return fail(&error, cx, failure),
            Err(failure) => return fail(&error, cx, format!("window update: {failure}")),
        };
        let executor = cx.background_executor().clone();
        cx.spawn(async move |cx| {
            let waited = async {
                let wait_for = async |answers: &mut futures::channel::mpsc::UnboundedReceiver<String>,
                                      expected: String|
                       -> Result<(), String> {
                    use futures::FutureExt as _;
                    let mut last = None;
                    let settled = async {
                        while let Some(answer) = futures::StreamExt::next(answers).await {
                            if answer == expected {
                                return true;
                            }
                            last = Some(answer);
                        }
                        false
                    };
                    futures::select! {
                        settled = Box::pin(settled.fuse()) => if settled { return Ok(()) },
                        _ = executor.timer(LIMIT).fuse() => {}
                    }
                    Err(format!("the page did not report {expected} within {LIMIT:?}; its last report: {last:?}"))
                };
                wait_for(&mut answers, format!("{}x{}", VIEW.2, VIEW.3)).await?;
                let window = handle as *mut std::ffi::c_void;
                let started = std::time::Instant::now();
                loop {
                    let inside = client_pixel(window, VIEW.0 + VIEW.2 / 2.0, VIEW.1 + VIEW.3 / 2.0)?;
                    let outside = client_pixel(window, VIEW.0 / 2.0, VIEW.1 / 2.0)?;
                    if inside == PAGE_RED && outside != PAGE_RED {
                        break;
                    }
                    if started.elapsed() > LIMIT {
                        return Err(format!(
                            "the window shows {inside:#08x} inside the web view and {outside:#08x} outside it, not the red page over the GPUI drawing"
                        ));
                    }
                    executor.timer(std::time::Duration::from_millis(50)).await;
                }
                windows::set_auto_resize(view as *mut wry::WebView, true)?;
                window::set_size(window, LogicalSize::new(RESIZED.0, RESIZED.1))?;
                wait_for(&mut answers, format!("{}x{}", RESIZED.0, RESIZED.1)).await
            };
            if let Err(failure) = waited.await {
                *error.borrow_mut() = Some(failure);
            }
            drop(unsafe { Box::from_raw(view as *mut wry::WebView) });
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    match error.borrow_mut().take() {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

// The process that listens first owns the deep link window of its application identifier, and the address that a later start
// sends to that window is delivered to it. The test listens under an identifier of its own process and writes no scheme of the
// user.
// contract: gpuikit.platform.windows-deep-link-of-a-later-start-arrives
pub fn the_deep_link_of_a_later_start_arrives_at_the_listening_process() -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows::deep_links::{self, Registration};
    use std::cell::RefCell;
    use std::rc::Rc;

    let received = Rc::new(RefCell::new(Vec::<String>::new()));
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = soksak_host_gpuikit::platform::windows::application()?;
    let (sink, shared) = (Rc::clone(&received), Rc::clone(&answer));
    application.run(move |cx: &mut gpui::App| {
        let answered = (|| {
            let id = format!("app.soksak.test.{}", std::process::id());
            if deep_links::running_window(&id).is_some() {
                return Err(format!("a window of {id} exists before the test listens"));
            }
            let (registration, _) =
                deep_links::listen(&id, move |url| sink.borrow_mut().push(url))?;
            if registration != Registration::Primary {
                return Err(format!("the first listener of {id} is {registration:?}"));
            }
            let window = deep_links::running_window(&id)
                .ok_or_else(|| format!("no deep link window of {id} after the listen"))?;
            deep_links::send(window, "soksak://core/open?path=%E6%B8%AC")?;
            let (second, named) = deep_links::listen(&id, |_| {})?;
            if second != Registration::Remote || named != Some(window) {
                return Err(format!(
                    "a second listener of {id} is {second:?} with {named:?}, not remote with the window"
                ));
            }
            Ok(())
        })();
        *shared.borrow_mut() = Some(answered);
        cx.spawn(async move |cx| cx.update(|cx| cx.quit())).detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it started".to_string()))?;
    let received = received.borrow();
    if *received != ["soksak://core/open?path=%E6%B8%AC"] {
        return Err(format!("the listener received {received:?}"));
    }
    Ok(())
}

/// Whether the process with the identifier still runs: a process that cannot be opened, because no process has the identifier,
/// ended.
fn process_runs(process: u32) -> Result<bool, String> {
    use ::windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use ::windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    // default: no process has the identifier once the process ended and Windows released it.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process) }) else {
        return Ok(false);
    };
    // SAFETY: the handle was just opened with SYNCHRONIZE.
    let waited = unsafe { WaitForSingleObject(handle, 0) };
    // SAFETY: the handle was opened above and is closed once.
    unsafe { CloseHandle(handle) }.map_err(|error| format!("close process {process}: {error}"))?;
    match waited {
        WAIT_OBJECT_0 => Ok(false),
        WAIT_TIMEOUT => Ok(true),
        other => Err(format!("the wait for process {process} answered {other:?}")),
    }
}

// The browser process of WebView2 outlives the process of its host for a while when the host exits with its web views open, so
// the end of the web views of the adapter closes them and waits for their browser processes to end: after the wait no browser
// process of a closed web view runs (docs/spec/hosts.md#windows-state).
// contract: gpuikit.platform.windows-end-leaves-no-browser-process
pub fn the_end_of_the_web_views_leaves_no_browser_process() -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows;

    with_window(|gpui_window, _| {
        let folder = tempfile::tempdir().map_err(|error| format!("user data folder: {error}"))?;
        let mut context = wry::WebContext::new(Some(folder.path().to_path_buf()));
        let parent = windows::parent_window(gpui_window)?;
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_html("<!doctype html><body></body>");
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(VIEW.0, VIEW.1).into(),
            size: wry::dpi::LogicalSize::new(VIEW.2, VIEW.3).into(),
        };
        let view = windows::build_child(builder, &parent, bounds)
            .map_err(|failure| format!("child web view: {failure}"))?;
        let browser = windows::browser_process(&view)?;
        drop(view);
        windows::end_browsers(std::time::Duration::from_secs(10))?;
        if process_runs(browser)? {
            return Err(format!(
                "the browser process {browser} of the closed web view still runs after the end"
            ));
        }
        Ok(())
    })
}

// The host library on Windows reads the main web view as an ICoreWebView2Controller, so the registration of the main web view of
// the adapter passes the controller of a child web view of a GPUI window.
// contract: gpuikit.platform.windows-main-web-view-registers-its-controller
pub fn the_main_web_view_registers_with_the_identity_of_the_host() -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows;

    with_window(|gpui_window, _| {
        let parent = windows::parent_window(gpui_window)?;
        let builder = wry::WebViewBuilder::new().with_html("<!doctype html><body></body>");
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(VIEW.0, VIEW.1).into(),
            size: wry::dpi::LogicalSize::new(VIEW.2, VIEW.3).into(),
        };
        let view = windows::build_child(builder, &parent, bounds)
            .map_err(|failure| format!("child web view: {failure}"))?;
        let handles = windows::webview_handles(&view)?;
        let (_, main) = windows::main_registration(&view)?;
        if main != handles.controller as usize {
            return Err(format!(
                "the registration passes {main:#x} as the main web view, not the controller {:#x} (the ICoreWebView2 is {:#x})",
                handles.controller as usize, handles.webview as usize
            ));
        }
        Ok(())
    })
}

// The window operations of the host, such as the preparation of a window by the desktop window manager, act on a top-level window,
// and wry creates the controller in a container child window of the GPUI window, so the registration passes the GPUI window, which
// the host accepts with the web view.
// contract: gpuikit.platform.windows-main-web-view-registers-its-top-level-window
pub fn the_main_web_view_registers_with_the_gpui_window() -> Result<(), String> {
    use soksak_host_gpuikit::platform::windows;

    with_window(|gpui_window, _| {
        let parent = windows::parent_window(gpui_window)?;
        let builder = wry::WebViewBuilder::new().with_html("<!doctype html><body></body>");
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(VIEW.0, VIEW.1).into(),
            size: wry::dpi::LogicalSize::new(VIEW.2, VIEW.3).into(),
        };
        let view = windows::build_child(builder, &parent, bounds)
            .map_err(|failure| format!("child web view: {failure}"))?;
        let (window, main) = windows::main_registration(&view)?;
        if window != parent.window() as usize {
            return Err(format!(
                "the registration passes the window {window:#x}, not the GPUI window {:#x}",
                parent.window() as usize
            ));
        }
        soksak_host::platform::current()?.set_main_webview(window, main)
    })
}

// The application menu of the adapter is installed in the GPUI window with its menu bar hidden, which has no place under the
// page title bar, and the window gives the host the menu under the window property of the application menu; an item of the host runs its call when it is chosen, which sends the WM_COMMAND of the item to the window,
// and when the loop takes the key message of the item from the queue of the window.
// contract: gpuikit.platform.windows-hidden-menu-runs-the-host-items
pub fn the_hidden_menu_of_the_window_runs_the_items_of_the_host() -> Result<(), String> {
    use ::windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use ::windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_OEM_COMMA,
    };
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GetMenu, GetMenuItemCount, GetMenuItemID, GetPropW, GetSubMenu, HMENU, MSG, PM_REMOVE,
        PeekMessageW, PostMessageW, SendMessageW, WM_COMMAND, WM_KEYDOWN, WM_NULL,
    };
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::windows::{self, menu};
    use std::sync::{Arc, Mutex, PoisonError};

    with_window(|gpui_window, _| {
        let handle = windows::parent_window(gpui_window)?.window();
        let window = HWND(handle);
        menu::add_window(handle)?;
        let chosen = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&chosen);
        menu::set_menu(
            vec![Menu {
                id: "file",
                title: Some("File".to_string()),
                items: vec![MenuItem::Command {
                    id: "core.settings.open",
                    title: "Settings".to_string(),
                    key: Some("cmd+,"),
                }],
            }],
            // default: a poisoned lock still holds the list, which the test reads after the calls.
            move |id| {
                sink.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(id.to_string())
            },
        )?;
        let popup = menu::popup_menu().ok_or("set_menu installed no menu")?;
        // SAFETY: the handle names the window of the test, a window of this thread, and the menus belong to the installed menu.
        let item = unsafe {
            if !GetMenu(window).is_invalid() {
                return Err("the window shows a menu bar after set_menu".to_string());
            }
            let given = GetPropW(
                window,
                &::windows::core::HSTRING::from(soksak_host::menu::WINDOW_MENU_PROPERTY),
            );
            if given.0 as isize != popup {
                return Err(format!(
                    "the window gives the host the menu {:?}, not the installed menu {popup:#x}",
                    given.0
                ));
            }
            let popup = HMENU(popup as *mut std::ffi::c_void);
            let menus = GetMenuItemCount(Some(popup));
            if menus != 1 {
                return Err(format!("the menu holds {menus} menus, not the File menu"));
            }
            let file = GetSubMenu(popup, 0);
            if file.is_invalid() {
                return Err("the first menu opens no submenu".to_string());
            }
            GetMenuItemID(file, 0)
        };
        if item == u32::MAX {
            return Err("the File menu holds no command item".to_string());
        }
        // SAFETY: the window is a window of this thread, which handles the message before SendMessageW returns.
        unsafe {
            SendMessageW(
                window,
                WM_COMMAND,
                Some(WPARAM(item as usize)),
                Some(LPARAM(0)),
            )
        };
        let mut keys = [0u8; 256];
        // SAFETY: the arrays hold the 256 key states of the thread.
        unsafe { GetKeyboardState(&mut keys) }.map_err(|error| format!("key state: {error}"))?;
        let previous = keys;
        keys[usize::from(VK_CONTROL.0)] = 0x80;
        // SAFETY: as above; the previous state is set again after the key message.
        unsafe { SetKeyboardState(&keys) }.map_err(|error| format!("key state: {error}"))?;
        let mut message = MSG::default();
        // SAFETY: the window is a window of this thread, and message is valid for one write. The hook of the menu runs when
        // PeekMessageW takes the message from the queue, as when the loop of GPUI takes it.
        let taken = unsafe {
            PostMessageW(
                Some(window),
                WM_KEYDOWN,
                WPARAM(usize::from(VK_OEM_COMMA.0)),
                LPARAM(1),
            )
        }
        .map(|()| {
            // SAFETY: as above.
            unsafe {
                PeekMessageW(
                    &mut message,
                    Some(window),
                    WM_KEYDOWN,
                    WM_KEYDOWN,
                    PM_REMOVE,
                )
            }
            .as_bool()
        });
        // SAFETY: the array holds the 256 key states of the thread.
        unsafe { SetKeyboardState(&previous) }.map_err(|error| format!("key state: {error}"))?;
        if !taken.map_err(|error| format!("post the key message: {error}"))? {
            return Err("the key message is not in the queue of the window".to_string());
        }
        if message.message != WM_NULL {
            return Err(format!(
                "the loop took the key message {:#x}, not the WM_NULL of a translated key",
                message.message
            ));
        }
        let chosen = chosen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if chosen != ["core.settings.open", "core.settings.open"] {
            return Err(format!(
                "the menu ran {chosen:?}, expected the settings item twice"
            ));
        }
        Ok(())
    })
}

/// The visible dialog that window owns, or None. Windows reports no event when a thread of the process opens a dialog, so the
/// panel test looks for it.
fn owned_dialog(window: usize) -> Result<Option<usize>, String> {
    use ::windows::Win32::Foundation::{HWND, LPARAM};
    use ::windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetClassNameW, GetWindow, IsWindowVisible,
    };
    use ::windows::core::BOOL;

    /// The owner that the enumeration looks for and the dialog that it found.
    struct Search {
        owner: usize,
        found: Option<usize>,
    }

    unsafe extern "system" fn visit(candidate: HWND, search: LPARAM) -> BOOL {
        // SAFETY: the enumeration passes the search of owned_dialog, which lives during EnumWindows.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut class = [0u16; 16];
        // SAFETY: the candidate is a top-level window that the enumeration names.
        let owned = unsafe { GetWindow(candidate, GW_OWNER) }
            .is_ok_and(|owner| owner.0 as usize == search.owner)
            && unsafe { IsWindowVisible(candidate) }.as_bool();
        // SAFETY: as above, and class holds the name.
        let length = unsafe { GetClassNameW(candidate, &mut class) };
        if owned && String::from_utf16_lossy(&class[..length.max(0) as usize]) == "#32770" {
            search.found = Some(candidate.0 as usize);
        }
        BOOL(1)
    }

    let mut search = Search {
        owner: window,
        found: None,
    };
    // SAFETY: the procedure reads the search only during the call.
    unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)) }
        .map_err(|error| format!("enumerate the windows: {error}"))?;
    Ok(search.found)
}

/// Waits for the dialog that window owns, checks that the window is disabled while it shows, sends it command and returns its
/// title.
fn answer_panel(window: usize, command: i32) -> Result<String, String> {
    use ::windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use ::windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use ::windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, PostMessageW, WM_COMMAND};

    let started = std::time::Instant::now();
    let dialog = loop {
        if let Some(dialog) = owned_dialog(window)? {
            break HWND(dialog as *mut std::ffi::c_void);
        }
        if started.elapsed() > LIMIT {
            return Err(format!("no dialog of the window showed within {LIMIT:?}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let mut title = [0u16; 256];
    // SAFETY: the dialog is a window, and title holds its text.
    let length = unsafe { GetWindowTextW(dialog, &mut title) };
    // SAFETY: as above.
    let enabled = unsafe { IsWindowEnabled(HWND(window as *mut std::ffi::c_void)) }.as_bool();
    // SAFETY: as above; the dialog handles the command in its own thread.
    unsafe {
        PostMessageW(
            Some(dialog),
            WM_COMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        )
    }
    .map_err(|error| format!("answer the dialog: {error}"))?;
    if enabled {
        return Err("the window stays enabled while its dialog shows".to_string());
    }
    Ok(String::from_utf16_lossy(&title[..length.max(0) as usize]))
}

// The folder and the save panels are the file dialogs of the system owned by the window, which they disable while they show; a
// cancel answers no path, and the save answers the chosen path. The panels run on threads other than the main thread of GPUI,
// which keeps its message loop while they show.
// contract: gpuikit.platform.windows-panels-are-dialogs-of-the-window
pub fn the_panels_of_the_window_return_the_chosen_path_or_none() -> Result<(), String> {
    use ::windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};
    use soksak_host_gpuikit::platform::windows::{self, panels};
    use std::cell::RefCell;
    use std::rc::Rc;

    let error: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(Some(
        "the application ended before the panels answered".to_string(),
    )));
    let application = windows::application()?;
    let shared = Rc::clone(&error);
    application.run(move |cx: &mut gpui::App| {
        let error = shared;
        let bounds = gpui::Bounds {
            origin: gpui::Point::new(gpui::px(100.), gpui::px(100.)),
            size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
        };
        let opened = cx
            .open_window(
                gpui::WindowOptions {
                    window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|_| Empty),
            )
            .map_err(|failure| format!("open window: {failure}"))
            .and_then(|opened| {
                opened
                    .update(cx, |_, gpui_window, _| {
                        windows::parent_window(gpui_window).map(|parent| parent.window() as usize)
                    })
                    .map_err(|failure| format!("window update: {failure}"))
                    .and_then(|window| window)
            });
        let window = match opened {
            Ok(window) => window,
            Err(failure) => {
                *error.borrow_mut() = Some(failure);
                return cx.quit();
            }
        };
        let (sender, answers) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let checked = (|| {
                let folder =
                    tempfile::tempdir().map_err(|failure| format!("temp dir: {failure}"))?;
                let answering = std::thread::spawn(move || answer_panel(window, IDCANCEL.0));
                let chosen =
                    panels::choose_folder(window as *mut std::ffi::c_void, "soksak 폴더 test");
                let title = answering
                    .join()
                    .map_err(|_| "the folder answer ended with a panic".to_string())??;
                if chosen?.is_some() {
                    return Err("the cancelled folder panel answered a path".to_string());
                }
                if title != "soksak 폴더 test" {
                    return Err(format!("the folder panel is titled {title:?}"));
                }
                let answering = std::thread::spawn(move || answer_panel(window, IDOK.0));
                let chosen = panels::save_file(
                    window as *mut std::ffi::c_void,
                    "chosen.txt",
                    Some(folder.path().to_path_buf()),
                );
                answering
                    .join()
                    .map_err(|_| "the save answer ended with a panic".to_string())??;
                // The dialog answers the long form of the folder, which the temporary folder may name in its short form.
                let place = |path: &std::path::Path| dunce::canonicalize(path).ok();
                match chosen? {
                    Some(path)
                        if path.file_name() == Some("chosen.txt".as_ref())
                            && path.parent().and_then(place).is_some()
                            && path.parent().and_then(place) == place(folder.path()) =>
                    {
                        Ok(())
                    }
                    other => Err(format!(
                        "the save panel answered {other:?}, not chosen.txt in {:?}",
                        folder.path()
                    )),
                }
            })();
            // default: a receiver that ended keeps no answer, because the test already ended.
            let _ = sender.send(checked);
        });
        let executor = cx.background_executor().clone();
        cx.spawn(async move |cx| {
            let started = std::time::Instant::now();
            // The main thread runs the message loop of GPUI while it waits, so it polls the answer of the test thread.
            let answer = loop {
                match answers.try_recv() {
                    Ok(answer) => break answer,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        break Err("the panel thread ended without an answer".to_string());
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
                if started.elapsed() > LIMIT * 3 {
                    break Err(format!("the panels did not answer within {:?}", LIMIT * 3));
                }
                executor.timer(std::time::Duration::from_millis(50)).await;
            };
            *error.borrow_mut() = answer.err();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    match error.borrow_mut().take() {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

/// The child windows of the window parent from the top of their order.
fn children_from_top(parent: usize) -> Vec<usize> {
    use ::windows::Win32::Foundation::HWND;
    use ::windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetWindow};

    let mut children = Vec::new();
    // default: GetWindow fails for a window without a child and after the last child window, which ends the walk.
    let mut child = unsafe { GetWindow(HWND(parent as *mut _), GW_CHILD) }.ok();
    while let Some(current) = child {
        children.push(current.0 as usize);
        // default: GetWindow fails after the last child window, which ends the walk.
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    children
}

/// The time in which a raise of its window that the browser process of WebView2 or wry makes arrives in the loop of GPUI.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(500);

// The surface hosts of the host library lie above the container window of the main web view, which wry creates at the top of the
// child windows and places later without a change of order; a resize, a change of appearance or a move of the keyboard to the web
// view raises no window of wry or of WebView2 over them (docs/spec/native-surfaces.md#surface-hosts-on-windows).
// contract: gpuikit.platform.windows-surface-hosts-stay-above-the-web-view
pub fn the_surface_hosts_stay_above_the_wry_web_view() -> Result<(), String> {
    use soksak_host::framework::PlatformWebview;
    use soksak_host_gpuikit::platform::windows;
    use std::cell::RefCell;
    use std::rc::Rc;

    let error: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let application = windows::application()?;
    let shared = Rc::clone(&error);
    application.run(move |cx: &mut gpui::App| {
        let error = shared;
        let bounds = gpui::Bounds {
            origin: gpui::Point::new(gpui::px(100.), gpui::px(100.)),
            size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
        };
        let opened = cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Empty),
        );
        let built = opened
            .map_err(|failure| format!("open window: {failure}"))
            .and_then(|opened| {
                opened
                    .update(cx, |_, gpui_window, _| {
                        let parent = windows::parent_window(gpui_window)?;
                        let builder = wry::WebViewBuilder::new().with_html("<!doctype html><body></body>");
                        let bounds = wry::Rect {
                            position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                            size: wry::dpi::LogicalSize::new(VIEW.2, VIEW.3).into(),
                        };
                        let view = windows::build_child(builder, &parent, bounds)
                            .map_err(|failure| format!("child web view: {failure}"))?;
                        let (window, main) = windows::main_registration(&view)?;
                        let container = windows::webview_handles(&view)?.window as usize;
                        let platform = soksak_host::platform::current()?;
                        platform.set_main_webview(window, main)?;
                        let surface = platform.create_surface(window)?;
                        platform.set_surface_hidden_handle(surface, false)?;
                        Ok((Box::into_raw(Box::new(view)) as usize, window, main, container, surface))
                    })
                    .map_err(|failure| format!("window update: {failure}"))?
            });
        let (view, window, main, container, surface) = match built {
            Ok(built) => built,
            Err(failure) => {
                *error.borrow_mut() = Some(failure);
                return cx.quit();
            }
        };
        let executor = cx.background_executor().clone();
        cx.spawn(async move |cx| {
            let checked = async {
                let require_above = |step: &str| -> Result<(), String> {
                    let order = children_from_top(window);
                    let host = order.iter().position(|child| *child == surface);
                    let web = order.iter().position(|child| *child == container);
                    match (host, web) {
                        (Some(host), Some(web)) if host < web => Ok(()),
                        _ => Err(format!(
                            "after {step} the order of the child windows from the top is {order:#x?}: the surface host {surface:#x} is not above the container {container:#x} of the web view"
                        )),
                    }
                };
                let web = view as *mut wry::WebView;
                require_above("the creation")?;
                // SAFETY: the test drops the web view only after the steps.
                unsafe { &*web }
                    .set_bounds(wry::Rect {
                        position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                        size: wry::dpi::LogicalSize::new(RESIZED.0, RESIZED.1).into(),
                    })
                    .map_err(|failure| format!("resize: {failure}"))?;
                executor.timer(SETTLE).await;
                require_above("a resize")?;
                let platform = soksak_host::platform::current()?;
                let platform_view = PlatformWebview {
                    webview: std::ptr::null_mut(),
                    controller: main as *mut std::ffi::c_void,
                    window: std::ptr::null_mut(),
                };
                platform.set_main_appearance(&platform_view, true)?;
                executor.timer(SETTLE).await;
                require_above("the dark appearance")?;
                // SAFETY: as above.
                unsafe { &*web }.focus().map_err(|failure| format!("focus: {failure}"))?;
                executor.timer(SETTLE).await;
                require_above("the focus of the web view")?;
                platform.focus_workbench(window)?;
                executor.timer(SETTLE).await;
                require_above("the keyboard of the workbench")
            };
            if let Err(failure) = checked.await {
                *error.borrow_mut() = Some(failure);
            }
            drop(unsafe { Box::from_raw(view as *mut wry::WebView) });
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    match error.borrow_mut().take() {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

// The library runs a command of a page or of the endpoint on the main thread in a step that a thread of its own posts through
// the framework, and the command that opens a project in a new window or opens a new window opens the window inside that step.
// contract: gpuikit.service.main-thread-step-opens-a-window
pub fn a_step_of_the_main_thread_opens_a_window_at_once() -> Result<(), String> {
    use soksak_host::framework::Framework as _;
    use soksak_host_gpuikit::platform::windows;
    use soksak_host_gpuikit::service;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = windows::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        service::start(cx);
        let (opened, mut openings) = futures::channel::mpsc::unbounded::<Result<(), String>>();
        std::thread::spawn(move || {
            let (stepped, steps) = std::sync::mpsc::channel();
            let posted = soksak_host_gpuikit::Framework.post(Box::new(move || {
                let window = service::update(|cx| {
                    cx.open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                        .map(drop)
                        .map_err(|error| format!("open window: {error}"))
                });
                // default: the thread of the test waits for this answer until it ends.
                let _ = stepped.send(window);
            }));
            let window = match posted {
                Ok(()) => steps
                    .recv()
                    .map_err(|_| "the step ended without an answer".to_string())
                    .and_then(|window| window.and_then(|window| window)),
                Err(error) => Err(format!("post: {error}")),
            };
            // default: the application ended before the answer, which leaves the test without an answer and fails it.
            let _ = opened.unbounded_send(window);
        });
        cx.spawn(async move |cx| {
            let window = futures::StreamExt::next(&mut openings)
                .await
                .unwrap_or_else(|| {
                    Err("the thread of the test ended without an answer".to_string())
                });
            *shared.borrow_mut() = Some(window);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it answered".to_string()))
}

// The adapter reports the resize, the move, the activation and the end of the GPUI window, which the subclass of the window reads
// from the messages that GPUI handled, to the listener of the window that the host library gives it, as the window events of the
// Frontend port. Windows activates a window of a process in the background only after an input of a person reached that process,
// so the test presses the centre of the window as a person through SendInput before it moves the activation to a second window and
// back. Each step runs in a task of the event loop of GPUI and waits for the window event that it causes; the runner of the tests
// limits the test.
// contract: application.framework.window-events-are-port-events
pub fn each_change_of_the_gpui_window_is_an_event_of_the_frontend() -> Result<(), String> {
    use ::windows::Win32::Foundation::{HWND, POINT, RECT};
    use ::windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    use futures::StreamExt as _;
    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};
    use soksak_host_gpuikit::platform::windows::{self, window};
    use soksak_host_test_support::platform::desktop::{
        hold_desktop, input_desktop_failure, send_person,
    };
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    /// Waits until the listener received want, past the events before it.
    async fn event(
        received: &mut UnboundedReceiver<WindowEvent>,
        want: WindowEvent,
    ) -> Result<(), String> {
        loop {
            match received.next().await {
                Some(event) if event == want => return Ok(()),
                Some(_) => {}
                None => return Err(format!("the listener ended before {want:?}")),
            }
        }
    }

    /// The steps of the test on the first window and the second window.
    async fn steps(
        first: *mut c_void,
        second: *mut c_void,
        received: &mut UnboundedReceiver<WindowEvent>,
    ) -> Result<(), String> {
        window::set_size(first, LogicalSize::new(400.0, 300.0))?;
        event(received, WindowEvent::Resized).await?;
        window::set_position(first, LogicalPosition::new(30.0, 40.0))?;
        event(received, WindowEvent::Moved).await?;
        let mut frame = RECT::default();
        // SAFETY: the handle names the GPUI window of this thread, and frame receives its rectangle.
        unsafe { GetWindowRect(HWND(first), &mut frame) }
            .map_err(|error| format!("the rectangle of the window: {error}"))?;
        let centre = POINT {
            x: (frame.left + frame.right) / 2,
            y: (frame.top + frame.bottom) / 2,
        };
        send_person(true, centre, 0);
        event(received, WindowEvent::Focused(true)).await?;
        window::focus_window(second)?;
        event(received, WindowEvent::Focused(false)).await?;
        window::focus_window(first)?;
        event(received, WindowEvent::Focused(true)).await
    }

    let _desktop = hold_desktop();
    if let Some(failure) = input_desktop_failure() {
        return Err(failure);
    }
    let events = Arc::new(Mutex::new(Vec::<WindowEvent>::new()));
    let (sender, mut received) = unbounded::<WindowEvent>();
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = windows::application()?;
    let shared = Rc::clone(&answer);
    let sink = Arc::clone(&events);
    application.run(move |cx: &mut gpui::App| {
        let opened = (|| {
            let open = |cx: &mut gpui::App| {
                let window = cx
                    .open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                    .map_err(|error| format!("open window: {error}"))?;
                window
                    .update(cx, |_, window, _| windows::parent_window(window))
                    .map_err(|error| format!("window update: {error}"))?
                    .map(|parent| parent.window())
            };
            let first = open(cx)?;
            window::observe(
                first,
                Box::new(move |event| {
                    sink.lock()
                        .expect("a thread panicked while it held the events of the window")
                        .push(*event);
                    if let Err(error) = sender.unbounded_send(*event) {
                        // The steps ended and dropped the receiver; the list keeps the events after them, such as the end of the window.
                        assert!(
                            error.is_disconnected(),
                            "the event {event:?} was not sent: {error}"
                        );
                    }
                }),
            )?;
            let second = open(cx)?;
            Ok((first, second))
        })();
        match opened {
            Ok((first, second)) => {
                cx.spawn(async move |cx| {
                    let stepped = steps(first, second, &mut received).await;
                    *shared.borrow_mut() = Some(stepped);
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
            Err(failure) => {
                *shared.borrow_mut() = Some(Err(failure));
                // The event loop of GPUI starts after this callback, so the quit runs in a task of that loop.
                cx.spawn(async move |cx| cx.update(|cx| cx.quit())).detach();
            }
        }
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it answered".to_string()))?;
    // The quit of the application ends the windows, so the end of the window is read after it.
    let received = events
        .lock()
        .expect("a thread panicked while it held the events of the window")
        .clone();
    if received.last() != Some(&WindowEvent::Destroyed)
        || received
            .iter()
            .filter(|event| **event == WindowEvent::Destroyed)
            .count()
            != 1
    {
        return Err(format!(
            "the listener received {received:?}, want one Destroyed at the end of the window"
        ));
    }
    Ok(())
}
