//! Tests of the Windows implementation of the GPUI framework adapter on the desktop of a signed-in session. GPUI and WebView2
//! run on the main thread of the process, so this target runs its tests there through the runner of tests/support. The target
//! exists on every system, because Cargo declares a test target for all of them, and holds its tests only on Windows.

#[cfg(windows)]
#[path = "../../support/main_thread.rs"]
mod main_thread;

#[cfg(windows)]
use gpui_kit as gpui;
#[cfg(windows)]
use gpui_kit::AppContext as _;

/// The empty root view of the GPUI window.
#[cfg(windows)]
struct Empty;

#[cfg(windows)]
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
#[cfg(windows)]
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
#[cfg(windows)]
fn the_windows_application_opens_a_gpui_window() -> Result<(), String> {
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
#[cfg(windows)]
fn same_length(a: f64, b: f64, scale: f64) -> bool {
    ((a - b) * scale).abs() < 1.0
}

// contract: gpuikit.platform.windows-window-operations-act-on-the-hwnd
#[cfg(windows)]
fn the_window_operations_act_on_the_hwnd_of_the_gpui_window() -> Result<(), String> {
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
#[cfg(windows)]
const VIEW: (f64, f64, f64, f64) = (40.0, 40.0, 320.0, 200.0);

/// The size of the client area to which the test resizes the window, in logical pixels.
#[cfg(windows)]
const RESIZED: (f64, f64) = (500.0, 400.0);

/// The time limit of each wait of the web view test, after which it fails.
#[cfg(windows)]
const LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// The colour of the client area of window at the logical point (x, y), as `0x00BBGGRR`, read from the drawing of the window
/// with its child windows through PrintWindow.
#[cfg(windows)]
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
#[cfg(windows)]
const PAGE_RED: u32 = 0x0000_00ff;

// The web view is a child of the HWND of the GPUI window, so it lies over the drawing of GPUI; WebView2 reports no event when
// its drawing reaches the composition of the desktop, so the test reads the pixels of the window until they show the page.
// contract: gpuikit.platform.windows-child-web-view-covers-the-gpui-drawing
#[cfg(windows)]
fn a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size() -> Result<(), String> {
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
#[cfg(windows)]
fn the_deep_link_of_a_later_start_arrives_at_the_listening_process() -> Result<(), String> {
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

// The host library on Windows reads the main web view as an ICoreWebView2Controller, so the registration of the main web view of
// the adapter passes the controller of a child web view of a GPUI window.
// contract: gpuikit.platform.windows-main-web-view-registers-its-controller
#[cfg(windows)]
fn the_main_web_view_registers_with_the_identity_of_the_host() -> Result<(), String> {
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
#[cfg(windows)]
fn the_main_web_view_registers_with_the_gpui_window() -> Result<(), String> {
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

fn main() {
    #[cfg(windows)]
    main_thread::run(&[
        (
            "the_main_web_view_registers_with_the_gpui_window",
            the_main_web_view_registers_with_the_gpui_window,
        ),
        (
            "the_main_web_view_registers_with_the_identity_of_the_host",
            the_main_web_view_registers_with_the_identity_of_the_host,
        ),
        (
            "the_deep_link_of_a_later_start_arrives_at_the_listening_process",
            the_deep_link_of_a_later_start_arrives_at_the_listening_process,
        ),
        (
            "the_windows_application_opens_a_gpui_window",
            the_windows_application_opens_a_gpui_window,
        ),
        (
            "the_window_operations_act_on_the_hwnd_of_the_gpui_window",
            the_window_operations_act_on_the_hwnd_of_the_gpui_window,
        ),
        (
            "a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size",
            a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size,
        ),
    ]);
}
