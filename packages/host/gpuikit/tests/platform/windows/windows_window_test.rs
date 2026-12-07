//! The target of the tests of the Windows implementation of the GPUI framework adapter on the desktop of a signed-in session
//! (window_test.rs). GPUI and WebView2 run on the main thread of the process, so this target runs its tests there through the runner
//! of tests/support. The target exists on every system, because Cargo declares a test target for all of them, and holds its tests
//! only on Windows.

#[cfg(windows)]
#[path = "../../support/main_thread.rs"]
mod main_thread;
#[cfg(windows)]
#[path = "window_test.rs"]
mod window_test;

/// The child windows of the window parent from the top of their order.
#[cfg(windows)]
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
#[cfg(windows)]
const SETTLE: std::time::Duration = std::time::Duration::from_millis(500);

// The surface hosts of the host library lie above the container window of the main web view, which wry creates at the top of the
// child windows and places later without a change of order; a resize, a change of appearance or a move of the keyboard to the web
// view raises no window of wry or of WebView2 over them (docs/spec/native-surfaces.md#surface-hosts-on-windows).
// contract: gpuikit.platform.windows-surface-hosts-stay-above-the-web-view
#[cfg(windows)]
fn the_surface_hosts_stay_above_the_wry_web_view() -> Result<(), String> {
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

fn main() {
    #[cfg(windows)]
    main_thread::run(&[
        (
            "the_surface_hosts_stay_above_the_wry_web_view",
            the_surface_hosts_stay_above_the_wry_web_view,
        ),
        (
            "the_panels_of_the_window_return_the_chosen_path_or_none",
            window_test::the_panels_of_the_window_return_the_chosen_path_or_none,
        ),
        (
            "the_hidden_menu_of_the_window_runs_the_items_of_the_host",
            window_test::the_hidden_menu_of_the_window_runs_the_items_of_the_host,
        ),
        (
            "the_end_of_the_web_views_leaves_no_browser_process",
            window_test::the_end_of_the_web_views_leaves_no_browser_process,
        ),
        (
            "the_main_web_view_registers_with_the_gpui_window",
            window_test::the_main_web_view_registers_with_the_gpui_window,
        ),
        (
            "the_main_web_view_registers_with_the_identity_of_the_host",
            window_test::the_main_web_view_registers_with_the_identity_of_the_host,
        ),
        (
            "the_deep_link_of_a_later_start_arrives_at_the_listening_process",
            window_test::the_deep_link_of_a_later_start_arrives_at_the_listening_process,
        ),
        (
            "the_windows_application_opens_a_gpui_window",
            window_test::the_windows_application_opens_a_gpui_window,
        ),
        (
            "the_window_operations_act_on_the_hwnd_of_the_gpui_window",
            window_test::the_window_operations_act_on_the_hwnd_of_the_gpui_window,
        ),
        (
            "a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size",
            window_test::a_child_web_view_lies_over_the_gpui_drawing_and_follows_the_window_size,
        ),
    ]);
}
