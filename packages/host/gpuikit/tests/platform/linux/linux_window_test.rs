//! Tests of the Linux implementation of the GPUI framework adapter on an X11 display. GTK and GPUI run on the main thread of
//! the process, so this target runs its tests there through the runner of tests/support. The target exists on every system,
//! because Cargo declares a test target for all of them, and holds its tests only on Linux, where `make test-gpuikit-linux`
//! runs it under Xvfb.

#[cfg(target_os = "linux")]
#[path = "../../support/main_thread.rs"]
mod main_thread;

#[cfg(target_os = "linux")]
use gpui_kit as gpui;
#[cfg(target_os = "linux")]
use gpui_kit::AppContext as _;

/// What the window of the test reported: the GPU of GPUI and the message of the page of the web view.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Report {
    gpu: Option<gpui::GpuSpecs>,
    message: Option<String>,
    error: Option<String>,
}

/// The size of the web view in the window, in logical pixels.
#[cfg(target_os = "linux")]
const VIEW: (f64, f64) = (320.0, 200.0);

/// The time limit of the test, after which it fails; the page answers within a second under Xvfb.
#[cfg(target_os = "linux")]
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The empty root view of the GPUI window.
#[cfg(target_os = "linux")]
struct Empty;

#[cfg(target_os = "linux")]
impl gpui::Render for Empty {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        gpui::div()
    }
}

// The display of this test has the default resolution of Xvfb, whose screen size in millimetres gives no 96 dots per inch, so
// a web view that takes the scale factor of the screen size has a size other than its logical size.
// contract: gpuikit.platform.linux-child-web-view-runs-in-the-gpui-window
#[cfg(target_os = "linux")]
fn a_child_web_view_of_the_gpui_window_loads_its_page_and_answers() -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let report = Rc::new(RefCell::new(Report::default()));
    let application = linux::application()?;
    let shared = Rc::clone(&report);
    application.run(move |cx: &mut gpui::App| {
        let report = shared;
        let fail = |report: &Rc<RefCell<Report>>, cx: &mut gpui::App, error: String| {
            report.borrow_mut().error = Some(error);
            cx.quit();
        };
        if let Err(error) = linux::start_main_context(cx) {
            return fail(&report, cx, error);
        }
        let bounds = gpui::Bounds {
            origin: gpui::Point::new(gpui::px(0.), gpui::px(0.)),
            size: gpui::Size::new(gpui::px(640.), gpui::px(480.)),
        };
        let window = cx.open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Empty),
        );
        let window = match window {
            Ok(window) => window,
            Err(error) => return fail(&report, cx, format!("open window: {error}")),
        };
        let (sender, mut answers) = futures::channel::mpsc::unbounded::<String>();
        let built = window.update(cx, |_, window, _| {
            report.borrow_mut().gpu = window.gpu_specs();
            let parent = linux::parent_window(window)?;
            let builder = wry::WebViewBuilder::new()
                .with_ipc_handler(move |request| {
                    // default: a receiver that ended keeps no answer, because the test already ended.
                    let _ = sender.unbounded_send(request.body().clone());
                })
                .with_html(
                    "<!doctype html><script>const report = () => \
                     window.ipc.postMessage(`${innerWidth}x${innerHeight}`); \
                     addEventListener('load', report); addEventListener('resize', report);</script>",
                );
            let bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(10.0, 10.0).into(),
                size: wry::dpi::LogicalSize::new(VIEW.0, VIEW.1).into(),
            };
            linux::build_child(builder, &parent, bounds).map_err(|error| format!("child web view: {error}"))
        });
        let view = match built {
            Ok(Ok(view)) => view,
            Ok(Err(error)) => return fail(&report, cx, error),
            Err(error) => return fail(&report, cx, format!("window update: {error}")),
        };
        let limit = cx.background_executor().timer(LIMIT);
        let expected = format!("{}x{}", VIEW.0, VIEW.1);
        cx.spawn(async move |cx| {
            use futures::FutureExt as _;
            // The web process can lay out the page before the size of the placement reaches it, so the page reports its
            // size at its load and at each resize, and the test ends at the size of the placement or at the time limit.
            let settled = async {
                while let Some(answer) = futures::StreamExt::next(&mut answers).await {
                    let done = answer == expected;
                    report.borrow_mut().message = Some(answer);
                    if done {
                        return;
                    }
                }
            };
            futures::select! {
                _ = Box::pin(settled.fuse()) => {}
                _ = limit.fuse() => {
                    report.borrow_mut().error = Some(format!(
                        "the page did not report {expected} within {LIMIT:?}; its last report: {:?}",
                        report.borrow().message
                    ));
                }
            }
            drop(view);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    let report = report.borrow();
    if let Some(error) = &report.error {
        return Err(error.clone());
    }
    let gpu = report
        .gpu
        .as_ref()
        .ok_or("GPUI gave no GPU of the window")?;
    println!(
        "gpu: {} / {} / {} (software: {})",
        gpu.device_name, gpu.driver_name, gpu.driver_info, gpu.is_software_emulated
    );
    // The checks declare the Mesa Vulkan software driver (lavapipe), whose driver name is llvmpipe; the GL adapter of wgpu
    // reports no driver name (docs/spec/hosts.md#linux-state).
    if gpu.driver_name != "llvmpipe" {
        return Err(format!(
            "GPUI renders with the driver {:?} ({}), not with the declared lavapipe",
            gpu.driver_name, gpu.driver_info
        ));
    }
    let expected = format!("{}x{}", VIEW.0, VIEW.1);
    match &report.message {
        Some(message) if *message == expected => Ok(()),
        other => Err(format!("the page answered {other:?}, expected {expected}")),
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    main_thread::run(&[(
        "a_child_web_view_of_the_gpui_window_loads_its_page_and_answers",
        a_child_web_view_of_the_gpui_window_loads_its_page_and_answers,
    )]);
}
