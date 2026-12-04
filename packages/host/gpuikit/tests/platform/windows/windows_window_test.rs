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

fn main() {
    #[cfg(windows)]
    main_thread::run(&[
        (
            "the_windows_application_opens_a_gpui_window",
            the_windows_application_opens_a_gpui_window,
        ),
        (
            "the_window_operations_act_on_the_hwnd_of_the_gpui_window",
            the_window_operations_act_on_the_hwnd_of_the_gpui_window,
        ),
    ]);
}
