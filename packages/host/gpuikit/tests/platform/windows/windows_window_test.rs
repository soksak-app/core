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

fn main() {
    #[cfg(windows)]
    main_thread::run(&[(
        "the_windows_application_opens_a_gpui_window",
        the_windows_application_opens_a_gpui_window,
    )]);
}
