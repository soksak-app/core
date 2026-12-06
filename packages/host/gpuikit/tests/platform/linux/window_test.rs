//! Tests of the Linux implementation of the GPUI framework adapter on an X11 display, which the target
//! tests/platform/linux/linux_window_test.rs runs on the main thread of its process.

use gpui_kit as gpui;
use gpui_kit::AppContext as _;

/// What the window of the test reported: the GPU of GPUI and the message of the page of the web view.
#[derive(Default)]
struct Report {
    gpu: Option<gpui::GpuSpecs>,
    message: Option<String>,
    error: Option<String>,
}

/// The size of the web view in the window, in logical pixels.
const VIEW: (f64, f64) = (320.0, 200.0);

/// The time limit of the test, after which it fails; the page answers within a second under Xvfb.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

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

// The display of this test has the default resolution of Xvfb, whose screen size in millimetres gives no 96 dots per inch, so
// a web view that takes the scale factor of the screen size has a size other than its logical size.
// contract: gpuikit.platform.linux-child-web-view-runs-in-the-gpui-window
pub fn a_child_web_view_of_the_gpui_window_loads_its_page_and_answers() -> Result<(), String> {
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
            linux::build_child(builder, &parent, bounds)
                .map(|view| (parent.id(), view))
                .map_err(|error| format!("child web view: {error}"))
        });
        let (id, view) = match built {
            Ok(Ok(built)) => built,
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
            if let Err(error) = end_window(id, vec![view]).await {
                report.borrow_mut().error.get_or_insert(error);
            }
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

/// Ends the process with the failure of the test name when the test has not ended within LIMIT: a main thread that waits for
/// itself never returns to the runner. The watch ends when the test drops the sender that this function returns.
fn end_after_limit(name: &'static str) -> std::sync::mpsc::Sender<()> {
    let (watch, ended) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = ended.recv_timeout(LIMIT) {
            println!("failed {name}: the test did not end within {LIMIT:?}");
            std::process::exit(1);
        }
    });
    watch
}

// The library runs a command of a page or of the endpoint on the main thread in a step that a thread of its own posts through
// the framework, and the command that opens a project in a new window or opens a new window opens the window inside that step.
// contract: gpuikit.service.main-thread-step-opens-a-window
pub fn a_step_of_the_main_thread_opens_a_window_at_once() -> Result<(), String> {
    use soksak_host::framework::Framework as _;
    use soksak_host_gpuikit::platform::linux;
    use soksak_host_gpuikit::service;
    use std::cell::RefCell;
    use std::rc::Rc;

    let _watch = end_after_limit("a_step_of_the_main_thread_opens_a_window_at_once");
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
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

/// Ends the GPUI window whose X window is window, with the web views views that it holds, as the close of a window ends it
/// (`end_window` of the adapter), and answers when the adapter removes the window; the quit of the application that follows
/// then destroys the X window. GPUI destroys its X window on a connection of its own, and the X server destroys the containers
/// of the web views with it, so an end that leaves the requests of GTK for those containers in the buffer of Xlib, such as the
/// unmap of a dropped web view, makes the next flush of GDK name a destroyed window and end the process with `BadWindow`; the
/// end of the adapter closes the web views through GTK and ends with a round trip of GDK before the removal.
fn end_window(
    window: u32,
    views: Vec<wry::WebView>,
) -> impl std::future::Future<Output = Result<(), String>> {
    let views: Vec<usize> = views
        .into_iter()
        .map(|view| Box::into_raw(Box::new(view)) as usize)
        .collect();
    let (removed, removal) = futures::channel::oneshot::channel::<()>();
    let gpui_closes = soksak_host_gpuikit::platform::linux::end_window(
        window,
        Box::new(move || {
            views
                .into_iter()
                .map(|view| view as *mut wry::WebView)
                .collect()
        }),
        Box::new(move || {
            // default: a receiver that ended keeps no removal, because the test already ended.
            let _ = removed.send(());
        }),
    );
    async move {
        if gpui_closes {
            return Ok(());
        }
        removal
            .await
            .map_err(|_| "the adapter ended without removing the window".to_string())
    }
}

/// The warnings and critical messages of GDK and GTK that the process logged while a test ran (`without_toolkit_warnings`), and
/// `None` while no test runs.
static TOOLKIT_MESSAGES: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

/// Runs test and fails it with each warning and critical message that GDK and GTK logged while it ran. GTK writes its messages
/// as structured log messages, which only the log writer function of GLib receives, not a handler of `g_log_set_handler`. GLib
/// takes one writer function for a process, so the first call sets it, and the function writes every message as GLib writes it.
pub fn without_toolkit_warnings(test: fn() -> Result<(), String>) -> Result<(), String> {
    use gtk::glib;
    use std::sync::PoisonError;

    static WRITER: std::sync::Once = std::sync::Once::new();
    WRITER.call_once(|| {
        glib::log_set_writer_func(|level, fields| {
            let field = |key: &str| {
                fields
                    .iter()
                    .find(|field| field.key() == key)
                    .and_then(|field| field.value_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let domain = field("GLIB_DOMAIN");
            if matches!(level, glib::LogLevel::Warning | glib::LogLevel::Critical)
                && matches!(domain.as_str(), "Gdk" | "Gtk")
                && let Some(messages) = TOOLKIT_MESSAGES
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .as_mut()
            {
                messages.push(format!("{domain}: {}", field("MESSAGE")));
            }
            glib::log_writer_default(level, fields)
        });
    });
    // default: a poisoned lock still holds the list.
    *TOOLKIT_MESSAGES
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(Vec::new());
    let ran = test();
    // default: a poisoned lock still holds the list, and only this function takes the list that it set before the test.
    let messages = TOOLKIT_MESSAGES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .unwrap_or_default();
    match (ran, messages.is_empty()) {
        (ran, true) => ran,
        (Ok(()), false) => Err(format!("GDK and GTK warned: {messages:?}")),
        (Err(error), false) => Err(format!("{error}; GDK and GTK warned: {messages:?}")),
    }
}

/// Runs work with the parent window of a GPUI window on the main thread of a GPUI application whose GLib main context runs, and
/// returns its answer. work puts the web views that it leaves open into its list, and the window ends with them
/// (`end_window`).
fn with_window(
    work: impl FnOnce(
        &soksak_host_gpuikit::platform::linux::ParentWindow,
        &mut Vec<wry::WebView>,
    ) -> Result<(), String>
    + 'static,
) -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let mut views = Vec::new();
        let opened = (|| {
            linux::start_main_context(cx)?;
            let window = cx
                .open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, _| {
                    let parent = linux::parent_window(window)?;
                    Ok((parent.id(), work(&parent, &mut views)))
                })
                .map_err(|error| format!("window update: {error}"))?
        })();
        let ended = match opened {
            Ok((id, answered)) => {
                *shared.borrow_mut() = Some(answered);
                Some(end_window(id, views))
            }
            Err(error) => {
                *shared.borrow_mut() = Some(Err(error));
                None
            }
        };
        // The event loop of GPUI starts after this callback, so the end of the window and the quit run in a task of that loop.
        cx.spawn(async move |cx| {
            if let Some(ended) = ended
                && let Err(error) = ended.await
            {
                let mut answer = shared.borrow_mut();
                if !matches!(*answer, Some(Err(_))) {
                    *answer = Some(Err(error));
                }
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it started".to_string()))
}

/// Runs the task that work makes for the parent window of a GPUI window in the event loop of a GPUI application whose GLib main
/// context runs, and returns its answer. The window ends when the task ends (`end_window`), and the application ends after it.
fn with_window_task<F>(
    work: impl FnOnce(soksak_host_gpuikit::platform::linux::ParentWindow) -> F + 'static,
) -> Result<(), String>
where
    F: std::future::Future<Output = Result<(), String>> + 'static,
{
    with_window_views_task(move |parent, _, _| work(parent))
}

/// The web views that a task of `with_window_views_task` leaves open, which end with its window.
type Views = std::rc::Rc<std::cell::RefCell<Vec<wry::WebView>>>;

/// Runs the task that work makes for the parent window of a GPUI window, as `with_window_task` does; work puts the web views
/// that it leaves open into its list, and the window ends with them (`end_window`). work also receives the background executor
/// of the application, whose timers bound its waits.
fn with_window_views_task<F>(
    work: impl FnOnce(
        soksak_host_gpuikit::platform::linux::ParentWindow,
        Views,
        gpui::BackgroundExecutor,
    ) -> F
    + 'static,
) -> Result<(), String>
where
    F: std::future::Future<Output = Result<(), String>> + 'static,
{
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let parent = (|| {
            linux::start_main_context(cx)?;
            let window = cx
                .open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, _| linux::parent_window(window))
                .map_err(|error| format!("window update: {error}"))?
        })();
        let executor = cx.background_executor().clone();
        // The event loop of GPUI starts after this callback, so the task, the end of the window and the quit run in a task of
        // that loop.
        cx.spawn(async move |cx| {
            let answered = match parent {
                Ok(parent) => {
                    let id = parent.id();
                    let views = Views::default();
                    let answered = work(parent, Rc::clone(&views), executor).await;
                    let ended = end_window(id, views.take()).await;
                    answered.and(ended)
                }
                Err(error) => Err(error),
            };
            *shared.borrow_mut() = Some(answered);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it started".to_string()))
}

/// Runs work with a child web view of a GPUI window on the main thread of a GPUI application and returns its answer.
fn with_child_web_view(
    work: impl FnOnce(&wry::WebView) -> Result<(), String> + 'static,
) -> Result<(), String> {
    with_window(|parent, views| {
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
            size: wry::dpi::LogicalSize::new(VIEW.0, VIEW.1).into(),
        };
        let builder = wry::WebViewBuilder::new().with_html("<!doctype html>");
        let view = soksak_host_gpuikit::platform::linux::build_child(builder, parent, bounds)
            .map_err(|error| format!("child web view: {error}"))?;
        views.push(view);
        work(&views[0])
    })
}

/// What the answer of a panel found: the title of the dialog, the window that its X window names as WM_TRANSIENT_FOR, and the
/// failure of the answer.
#[derive(Default)]
struct PanelReport {
    title: Option<String>,
    transient_for: Option<u32>,
    error: Option<String>,
}

/// Answers the file chooser dialog that the next panel shows, from an idle callback of the GLib main context, which the modal
/// loop of the panel runs after it showed the dialog: the dialog opens folder, and then receives response. The report holds
/// the title of the dialog and its WM_TRANSIENT_FOR window.
fn answer_panel(
    folder: std::path::PathBuf,
    response: gtk::ResponseType,
) -> std::rc::Rc<std::cell::RefCell<PanelReport>> {
    use gtk::prelude::*;
    use std::rc::Rc;

    let report = Rc::new(std::cell::RefCell::new(PanelReport::default()));
    let sink = Rc::clone(&report);
    gtk::glib::idle_add_local_once(move || {
        let answered = (|| {
            let dialog = &shown_dialog()?;
            sink.borrow_mut().title = dialog.title().map(|title| title.to_string());
            sink.borrow_mut().transient_for = Some(transient_for(dialog)?);
            // The file chooser loads a folder before it makes it the current folder, so the answer waits for the change of the
            // current folder when the folder is not the current folder yet. GTK reads the widgets of the dialog after it emitted
            // the change, and the response destroys the dialog, so the answer responds from an idle callback after the
            // emission, as a person responds from an event of the main context.
            if dialog.current_folder().as_deref() == Some(folder.as_path()) {
                dialog.response(response);
            } else {
                let pending = std::cell::Cell::new(Some(folder.clone()));
                dialog.connect_current_folder_changed(move |dialog| {
                    if let Some(folder) = pending.take() {
                        if dialog.current_folder().as_deref() == Some(folder.as_path()) {
                            let dialog = dialog.clone();
                            gtk::glib::idle_add_local_once(move || dialog.response(response));
                        } else {
                            pending.set(Some(folder));
                        }
                    }
                });
                if !dialog.set_current_folder(&folder) {
                    return Err(format!(
                        "the dialog did not take the folder {}",
                        folder.display()
                    ));
                }
            }
            Ok(())
        })();
        if let Err(error) = answered {
            sink.borrow_mut().error = Some(error);
            // The panel ends with a cancel when the test cannot answer it, so the panel answers.
            for window in gtk::Window::list_toplevels() {
                if let Ok(dialog) = window.downcast::<gtk::FileChooserDialog>() {
                    dialog.response(gtk::ResponseType::Cancel);
                }
            }
        }
    });
    report
}

/// The one file chooser dialog that shows.
fn shown_dialog() -> Result<gtk::FileChooserDialog, String> {
    use gtk::prelude::*;

    let dialogs: Vec<gtk::FileChooserDialog> = gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|window| window.downcast::<gtk::FileChooserDialog>().ok())
        .filter(|dialog| dialog.is_visible())
        .collect();
    match <[gtk::FileChooserDialog; 1]>::try_from(dialogs) {
        Ok([dialog]) => Ok(dialog),
        Err(dialogs) => Err(format!(
            "{} file chooser dialogs show, expected one",
            dialogs.len()
        )),
    }
}

/// The answer of a panel as a future that a task of GPUI awaits, and the receiver that the panel gives it to.
fn panel_answer() -> (
    soksak_host_gpuikit::platform::PanelAnswer,
    impl std::future::Future<Output = Result<Option<std::path::PathBuf>, String>>,
) {
    let (sender, receiver) = futures::channel::oneshot::channel();
    let answer: soksak_host_gpuikit::platform::PanelAnswer = Box::new(move |chosen| {
        // default: the task of the test awaits the answer until it ends.
        let _ = sender.send(chosen);
    });
    let answered = async move {
        receiver
            .await
            .map_err(|_| "the panel ended without an answer".to_string())?
    };
    (answer, answered)
}

/// The window that the X window of dialog names as WM_TRANSIENT_FOR, read from the X server.
fn transient_for(dialog: &gtk::FileChooserDialog) -> Result<u32, String> {
    use gtk::prelude::*;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};

    let window = dialog
        .window()
        .ok_or("the dialog has no GdkWindow")?
        .downcast::<gdkx11::X11Window>()
        .map_err(|_| "the GdkWindow of the dialog is not an X11 window".to_string())?;
    let xid = u32::try_from(window.xid()).map_err(|error| format!("dialog window id: {error}"))?;
    let (connection, _) =
        x11rb::connect(None).map_err(|error| format!("the X display does not answer: {error}"))?;
    let property = connection
        .get_property(
            false,
            xid,
            xproto::AtomEnum::WM_TRANSIENT_FOR,
            xproto::AtomEnum::WINDOW,
            0,
            1,
        )
        .map_err(|error| format!("WM_TRANSIENT_FOR: {error}"))?
        .reply()
        .map_err(|error| format!("WM_TRANSIENT_FOR: {error}"))?;
    property
        .value32()
        .and_then(|mut values| values.next())
        .ok_or_else(|| "the dialog window has no WM_TRANSIENT_FOR".to_string())
}

/// Shows a panel through show twice, answered with the chosen place and with a cancel, and checks the dialog of each: its title
/// is title when one is given, it is transient for the GPUI window of parent, and the panel answers expected and then `None`.
/// The panel answers through its response, which the task of the check awaits while the event loop of GPUI runs.
async fn check_panel(
    parent: &soksak_host_gpuikit::platform::linux::ParentWindow,
    folder: &std::path::Path,
    title: Option<&str>,
    expected: &std::path::Path,
    show: impl Fn(soksak_host_gpuikit::platform::PanelAnswer),
) -> Result<(), String> {
    for (response, answer) in [
        (gtk::ResponseType::Accept, Some(expected)),
        (gtk::ResponseType::Cancel, None),
    ] {
        let report = answer_panel(folder.to_path_buf(), response);
        let (give, answered) = panel_answer();
        show(give);
        let chosen = answered.await?;
        let report = report.borrow();
        if let Some(error) = &report.error {
            return Err(error.clone());
        }
        if title.is_some() && report.title.as_deref() != title {
            return Err(format!(
                "the panel has the title {:?}, expected {title:?}",
                report.title
            ));
        }
        if report.transient_for != Some(parent.id()) {
            return Err(format!(
                "the panel is transient for {:?}, not for the GPUI window {}",
                report.transient_for,
                parent.id()
            ));
        }
        if chosen.as_deref() != answer {
            return Err(format!(
                "the panel answered {chosen:?} to {response:?}, expected {answer:?}"
            ));
        }
    }
    Ok(())
}

// Under Xvfb no file chooser portal runs, so GtkFileChooserNative shows the file chooser dialog of GTK, which the test answers
// through the GTK API, as a person answers it.
// contract: gpuikit.platform.linux-folder-panel-answers-the-chosen-folder
pub fn the_folder_panel_answers_the_chosen_folder_and_none_for_a_cancel() -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;

    with_window_task(|parent| async move {
        let held = tempfile::tempdir().map_err(|error| format!("temporary folder: {error}"))?;
        let folder = held
            .path()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        check_panel(&parent, &folder, Some("Open Project"), &folder, |answer| {
            linux::choose_folder(&parent, "Open Project", answer);
        })
        .await
    })
}

// contract: gpuikit.platform.linux-save-panel-answers-the-chosen-path
pub fn the_save_panel_answers_the_chosen_path_and_none_for_a_cancel() -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;

    with_window_task(|parent| async move {
        let held = tempfile::tempdir().map_err(|error| format!("temporary folder: {error}"))?;
        let folder = held
            .path()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        check_panel(
            &parent,
            &folder,
            None,
            &folder.join("new-project"),
            |answer| {
                linux::save_file(&parent, "new-project", Some(folder.clone()), answer);
            },
        )
        .await
    })
}

// The library asks for a folder or a save path on the thread of a page call or an endpoint request, and the main thread runs the
// event loop of GPUI meanwhile. A request that another thread sends to a task of GPUI while the dialog of the panel shows is
// answered then, and the task cancels the dialog as a person does.
// contract: gpuikit.platform.linux-panel-keeps-the-event-loop-running
pub fn a_task_of_gpui_runs_while_a_panel_shows() -> Result<(), String> {
    use gtk::prelude::*;
    use soksak_host_gpuikit::platform::linux;

    let _watch = end_after_limit("a_task_of_gpui_runs_while_a_panel_shows");
    with_window_task(|parent| async move {
        let (give, answered) = panel_answer();
        linux::choose_folder(&parent, "Open Project", give);
        let (request, requests) = futures::channel::oneshot::channel::<()>();
        std::thread::spawn(move || {
            // default: the task of the test awaits the request until it ends.
            let _ = request.send(());
        });
        requests
            .await
            .map_err(|_| "the thread of the request ended without sending it".to_string())?;
        shown_dialog()?.response(gtk::ResponseType::Cancel);
        match answered.await? {
            None => Ok(()),
            Some(chosen) => Err(format!("the cancelled panel answered {chosen:?}")),
        }
    })
}

/// Waits for the next window event of the receiver that equals expected, skipping the other events.
async fn next_event(
    events: &mut futures::channel::mpsc::UnboundedReceiver<soksak_host::framework::WindowEvent>,
    expected: soksak_host::framework::WindowEvent,
) -> Result<(), String> {
    loop {
        match futures::StreamExt::next(events).await {
            Some(event) if event == expected => return Ok(()),
            Some(_) => {}
            None => return Err(format!("the window events ended before {expected:?}")),
        }
    }
}

// The window operations of the adapter read and change the X window of GPUI through the foreign top-level window functions of
// the shared native library, on the connection of GDK, and the test checks each of them against a client of its own, as
// another application or a window manager sees the window. Xvfb runs no window manager, so the size, the position and the focus
// are the ones that the adapter requests, and the test sets _NET_WM_STATE as a window manager sets it.
// contract: gpuikit.platform.linux-window-operations-go-through-the-native-library
pub fn the_window_operations_act_on_the_gpui_window_through_the_native_library()
-> Result<(), String> {
    use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};
    use soksak_host_gpuikit::platform::linux::foreign_top;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::wrapper::ConnectionExt as _;

    let _watch =
        end_after_limit("the_window_operations_act_on_the_gpui_window_through_the_native_library");
    with_window_task(|parent| async move {
        let id = parent.id();
        let (connection, _) = x11rb::connect(None)
            .map_err(|error| format!("the X display does not answer: {error}"))?;
        let atom = |name: &str| -> Result<xproto::Atom, String> {
            Ok(connection
                .intern_atom(false, name.as_bytes())
                .map_err(|error| error.to_string())?
                .reply()
                .map_err(|error| error.to_string())?
                .atom)
        };
        let (sender, mut events) = futures::channel::mpsc::unbounded();
        foreign_top::observe(
            id,
            Some(Box::new(move |event: &WindowEvent| {
                // default: the task of the test reads the events until it ends.
                let _ = sender.unbounded_send(*event);
            })),
        )?;

        let title = "Fen\u{ea}tre 1";
        foreign_top::set_title(id, title)?;
        let name = connection
            .get_property(
                false,
                id,
                atom("_NET_WM_NAME")?,
                atom("UTF8_STRING")?,
                0,
                1024,
            )
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        if name.value != title.as_bytes() {
            return Err(format!(
                "_NET_WM_NAME is {:?}, expected {title:?}",
                String::from_utf8_lossy(&name.value)
            ));
        }
        if foreign_top::title(id)? != title {
            return Err("the title does not read _NET_WM_NAME".to_string());
        }

        foreign_top::set_size(id, LogicalSize::new(400.0, 300.0))?;
        next_event(&mut events, WindowEvent::Resized).await?;
        let geometry = connection
            .get_geometry(id)
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        let scale = foreign_top::scale(id)?;
        let size = foreign_top::size(id)?;
        if (f64::from(geometry.width), f64::from(geometry.height)) != (400.0 * scale, 300.0 * scale)
            || (size.width, size.height) != (400.0, 300.0)
        {
            return Err(format!(
                "the window is {}x{} and reads {size:?} after the resize to 400x300 at the scale {scale}",
                geometry.width, geometry.height
            ));
        }
        foreign_top::set_position(id, LogicalPosition::new(30.0, 40.0))?;
        next_event(&mut events, WindowEvent::Moved).await?;
        let position = foreign_top::position(id)?;
        if (position.x, position.y) != (30.0, 40.0) {
            return Err(format!(
                "the window reads {position:?} after the move to (30, 40)"
            ));
        }

        if foreign_top::is_maximized(id)?
            || foreign_top::is_fullscreen(id)?
            || foreign_top::is_minimized(id)?
        {
            return Err("a window without _NET_WM_STATE reads a state".to_string());
        }
        let states = [
            atom("_NET_WM_STATE_MAXIMIZED_VERT")?,
            atom("_NET_WM_STATE_MAXIMIZED_HORZ")?,
            atom("_NET_WM_STATE_FULLSCREEN")?,
            atom("_NET_WM_STATE_HIDDEN")?,
        ];
        connection
            .change_property32(
                xproto::PropMode::REPLACE,
                id,
                atom("_NET_WM_STATE")?,
                xproto::AtomEnum::ATOM,
                &states,
            )
            .map_err(|error| error.to_string())?
            .check()
            .map_err(|error| error.to_string())?;
        if !(foreign_top::is_maximized(id)?
            && foreign_top::is_fullscreen(id)?
            && foreign_top::is_minimized(id)?)
        {
            return Err("the window does not read the states of its _NET_WM_STATE".to_string());
        }
        connection
            .delete_property(id, atom("_NET_WM_STATE")?)
            .map_err(|error| error.to_string())?
            .check()
            .map_err(|error| error.to_string())?;

        foreign_top::focus(id)?;
        next_event(&mut events, WindowEvent::Focused(true)).await?;
        // GPUI names the focus proxy of its window in _GPUI_FOCUS_PROXY, and after the events of a turn in which an XI_FocusIn
        // of the window left the focus on the window itself, it gives the focus to the target of the keyboard, the proxy
        // when the window has no _GPUI_FOCUS_TARGET (docs/spec/hosts.md#gpuikit-host, V2). So the input focus is the window
        // until GPUI handles the XI_FocusIn, and the proxy after it.
        let proxy = connection
            .get_property(
                false,
                id,
                atom("_GPUI_FOCUS_PROXY")?,
                xproto::AtomEnum::WINDOW,
                0,
                2,
            )
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        let proxy = match proxy
            .value32()
            .map(|mut values| (values.next(), values.next()))
        {
            Some((Some(proxy), None)) => proxy,
            _ => {
                return Err(format!(
                    "_GPUI_FOCUS_PROXY of the window {id} names no one window: {:?}",
                    proxy.value
                ));
            }
        };
        let focus = connection
            .get_input_focus()
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?
            .focus;
        if (focus != id && focus != proxy) || !foreign_top::is_focused(id)? {
            return Err(format!(
                "the input focus is {focus} after the focus of the window {id} with the focus proxy {proxy}"
            ));
        }
        connection
            .set_input_focus(
                xproto::InputFocus::POINTER_ROOT,
                x11rb::NONE,
                x11rb::CURRENT_TIME,
            )
            .map_err(|error| error.to_string())?;
        connection.flush().map_err(|error| error.to_string())?;
        next_event(&mut events, WindowEvent::Focused(false)).await?;
        if foreign_top::is_focused(id)? {
            return Err("the window reads the focus after the focus left it".to_string());
        }
        Ok(())
    })
}

// The adapter reports each change of the X window that the shared native library observes, and the end of the window, to the
// listener of the window that the host library gives it, as the window events of the Frontend port.
// contract: application.framework.window-events-are-port-events
pub fn each_change_of_the_gpui_window_is_an_event_of_the_frontend() -> Result<(), String> {
    use soksak_host::framework::{LogicalPosition, LogicalSize, WindowEvent};
    use soksak_host_gpuikit::platform::linux::foreign_top;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};

    let _watch = end_after_limit("each_change_of_the_gpui_window_is_an_event_of_the_frontend");
    let (all_sender, mut all) = futures::channel::mpsc::unbounded();
    with_window_task(move |parent| async move {
        let id = parent.id();
        let (sender, mut events) = futures::channel::mpsc::unbounded();
        foreign_top::observe(
            id,
            Some(Box::new(move |event: &WindowEvent| {
                // default: the receivers read the events until the test ends.
                let _ = sender.unbounded_send(*event);
                let _ = all_sender.unbounded_send(*event);
            })),
        )?;
        foreign_top::set_size(id, LogicalSize::new(400.0, 300.0))?;
        next_event(&mut events, WindowEvent::Resized).await?;
        foreign_top::set_position(id, LogicalPosition::new(30.0, 40.0))?;
        next_event(&mut events, WindowEvent::Moved).await?;
        foreign_top::focus(id)?;
        next_event(&mut events, WindowEvent::Focused(true)).await?;
        let (connection, _) = x11rb::connect(None)
            .map_err(|error| format!("the X display does not answer: {error}"))?;
        connection
            .set_input_focus(
                xproto::InputFocus::POINTER_ROOT,
                x11rb::NONE,
                x11rb::CURRENT_TIME,
            )
            .map_err(|error| error.to_string())?;
        connection.flush().map_err(|error| error.to_string())?;
        next_event(&mut events, WindowEvent::Focused(false)).await
    })?;
    // The end of the window runs after the task, so its event is read from the events that the listener received.
    let mut received = Vec::new();
    while let Ok(event) = all.try_recv() {
        received.push(event);
    }
    for expected in [
        WindowEvent::Resized,
        WindowEvent::Moved,
        WindowEvent::Focused(true),
        WindowEvent::Focused(false),
    ] {
        if !received.contains(&expected) {
            return Err(format!(
                "the listener received {received:?}, without {expected:?}"
            ));
        }
    }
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

// The window that the host library reads for a web view is the GtkWindow that holds it, so a web view that no window holds has no
// window, which is an error that its callers propagate.
// contract: gpuikit.platform.view-outside-a-window-has-no-window
pub fn a_web_view_outside_a_window_has_no_native_window() -> Result<(), String> {
    use gtk::prelude::{ContainerExt as _, GtkWindowExt as _, WidgetExtManual as _};
    use soksak_host_gpuikit::platform::linux;

    let _watch = end_after_limit("a_web_view_outside_a_window_has_no_native_window");
    with_window_task(|_| async move {
        let view = webkit2gtk::WebView::new();
        if let Ok(window) = linux::gtk_window_for_test(&view) {
            return Err(format!(
                "a web view outside a window has the window {:?}",
                window.title()
            ));
        }
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.add(&view);
        let held = linux::gtk_window_for_test(&view);
        let answer = match held {
            Ok(holder) if holder == window => Ok(()),
            other => Err(format!(
                "a web view in a window has the window {:?}, want the window that holds it",
                other.map(|holder| holder.title())
            )),
        };
        // SAFETY: the window is a top level that this test made and no other code holds.
        unsafe { window.destroy() };
        answer
    })
}

// A task of GPUI ends a window outside a dispatch of the GLib main context, and the end of the window queues the close of its
// web views on the main-thread queue of the shared native library, which attaches a source to that context. The task here
// fails right after the window took the focus, so no event of the X server follows the end, and the test answers the error
// of the task only when the end itself makes the main context run the queued close.
// contract: gpuikit.platform.linux-window-end-runs-without-another-event
pub fn a_window_task_that_fails_after_the_focus_ends_its_window_and_answers_its_error()
-> Result<(), String> {
    use soksak_host::framework::WindowEvent;
    use soksak_host_gpuikit::platform::linux::foreign_top;

    const FAILURE: &str = "the task failed after the focus of its window";
    let _watch = end_after_limit(
        "a_window_task_that_fails_after_the_focus_ends_its_window_and_answers_its_error",
    );
    let answered = with_window_task(|parent| async move {
        let id = parent.id();
        let (sender, mut events) = futures::channel::mpsc::unbounded();
        foreign_top::observe(
            id,
            Some(Box::new(move |event: &WindowEvent| {
                // default: the task of the test reads the events until it ends.
                let _ = sender.unbounded_send(*event);
            })),
        )?;
        foreign_top::focus(id)?;
        next_event(&mut events, WindowEvent::Focused(true)).await?;
        Err(FAILURE.to_string())
    });
    match answered {
        Err(error) if error == FAILURE => Ok(()),
        other => Err(format!(
            "the window task answered {other:?}, expected the error {FAILURE:?}"
        )),
    }
}

// The shared native library finds the main web view in the widget tree of the window that it receives, so the window that the
// adapter gives the host library is the GtkWindow that wry made for the container of the web view, not the X window of GPUI.
// contract: gpuikit.platform.linux-main-web-view-registers-its-gtk-window
pub fn the_main_web_view_registers_the_gtk_window_that_holds_it() -> Result<(), String> {
    with_child_web_view(|view| {
        // The library answers the registration only after it found the web view in the tree of the window and registered it
        // as the main web view of that window.
        soksak_host_gpuikit::platform::linux::register_main(view).map(drop)
    })
}

// GTK gives an event of a GdkWindow to the widget that is registered on it, so the GtkWindow that wry made around the X window
// of the container must be that widget: the focus change that the shared native library sends for the virtual key window,
// and the keys of the window, arrive only then.
// contract: gpuikit.platform.linux-container-window-takes-focus
pub fn the_gtk_window_of_the_container_takes_the_focus_of_its_x_window() -> Result<(), String> {
    use gtk::glib::translate::ToGlibPtr as _;
    use gtk::prelude::*;
    use soksak_host_gpuikit::platform::linux;

    with_child_web_view(|view| {
        let host_window = linux::register_main(view)?;
        // SAFETY: register_main returned the address of the GtkWindow that the web view holds while it lives.
        let window: gtk::Window = unsafe {
            gtk::glib::translate::from_glib_none(host_window as *mut gtk::ffi::GtkWindow)
        };
        let gdk_window = window
            .window()
            .ok_or("the GtkWindow of the container has no GdkWindow")?;
        let gdk_pointer: *mut gtk::gdk::ffi::GdkWindow = gdk_window.to_glib_none().0;
        let mut owner: gtk::glib::ffi::gpointer = std::ptr::null_mut();
        // SAFETY: gdk_window_get_user_data writes one pointer into owner for a live GdkWindow.
        unsafe { gtk::gdk::ffi::gdk_window_get_user_data(gdk_pointer, &mut owner) };
        if owner != host_window {
            return Err(format!(
                "the GdkWindow of the X window gives its events to {owner:?}, not to its GtkWindow {host_window:?}"
            ));
        }
        // GDK gives the focus change of an X window the keyboard of its seat, so the event of the test carries it too.
        let keyboard = gdk_window
            .display()
            .default_seat()
            .and_then(|seat| seat.keyboard())
            .ok_or("the display of GDK has no keyboard")?;
        // SAFETY: the event is a new focus-change event that holds its own reference of the window and is freed after GTK
        // handled it; gdk_event_set_device keeps the device of the seat, which outlives the event. gtk_main_do_event runs on
        // the main thread of GTK, which runs this callback.
        unsafe {
            let event = gtk::gdk::ffi::gdk_event_new(gtk::gdk::ffi::GDK_FOCUS_CHANGE);
            let focus = event as *mut gtk::gdk::ffi::GdkEventFocus;
            (*focus).window = gtk::glib::gobject_ffi::g_object_ref(gdk_pointer as *mut _) as *mut _;
            (*focus).send_event = 1;
            (*focus).in_ = 1;
            gtk::gdk::ffi::gdk_event_set_device(event, keyboard.to_glib_none().0);
            gtk::ffi::gtk_main_do_event(event);
            gtk::gdk::ffi::gdk_event_free(event);
        }
        if !window.is_active() {
            return Err(
                "the focus change of the X window did not make its GtkWindow active".to_string(),
            );
        }
        Ok(())
    })
}

/// The page of the main web view of `the_field_of_the_main_web_view_receives_the_keys_that_a_person_types`: a text field at
/// FIELD, which reports its focus and each value, and the load of the page.
const KEYS_PAGE: &str = "<!doctype html><input id=\"field\" style=\"position:fixed;left:20px;top:20px;width:200px;height:30px\">\
     <script>const field = document.getElementById('field'); const say = (message) => window.ipc.postMessage(message); \
     field.addEventListener('focus', () => say('focus')); \
     field.addEventListener('input', () => say('value:' + field.value)); \
     addEventListener('load', () => say('loaded'));</script>";

/// A point inside the field of KEYS_PAGE, in logical pixels of the web view.
const FIELD: (f64, f64) = (120.0, 35.0);

/// The text that the test types into the field.
const TYPED: &str = "abc";

/// The time for which the test waits for the X input focus and for the text of the field after a click or a key. No event
/// reports that the X server gave a key to a window other than the container of the web view, so the wait ends at this bound.
const KEYS_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

/// A focus change of the X server that the test reads on a connection of its own: the focus entered or left the container of the
/// main web view, or moved from the GPUI window into one of its child windows.
#[derive(Debug, PartialEq)]
enum FocusChange {
    ContainerIn,
    ContainerOut,
    IntoChild,
}

/// Reads the reports of the page until one equals expected, and answers false when the reports end first.
async fn report_of(
    reports: &mut futures::channel::mpsc::UnboundedReceiver<String>,
    expected: &str,
    last: &mut Option<String>,
) -> bool {
    while let Some(report) = futures::StreamExt::next(reports).await {
        let found = report == expected;
        *last = Some(report);
        if found {
            return true;
        }
    }
    false
}

/// Reads the focus changes until one equals expected, keeps in container whether the focus lies on the container, and answers
/// the failure of the reading thread or the end of the changes.
async fn focus_change(
    changes: &mut futures::channel::mpsc::UnboundedReceiver<Result<FocusChange, String>>,
    expected: &FocusChange,
    container: &mut bool,
) -> Result<(), String> {
    while let Some(change) = futures::StreamExt::next(changes).await {
        let change = change?;
        match change {
            FocusChange::ContainerIn => *container = true,
            FocusChange::ContainerOut => *container = false,
            FocusChange::IntoChild => {}
        }
        if change == *expected {
            return Ok(());
        }
    }
    Err(format!("the focus changes ended before {expected:?}"))
}

// The page workbench of the gpuikit application on Linux runs in the main web view, whose container X window is a child window
// of the GPUI window. GPUI moves the X input focus of its window to the target of the keyboard that _GPUI_FOCUS_TARGET names,
// and the X server gives a key to the focus window alone when the window under the pointer lies outside it, so the field of the
// page receives the keys of a person only while that target is the container of the web view (docs/spec/hosts.md#gpuikit-host,
// K2). XTEST stands for the person: the test clicks the field and types into it as a mouse and a keyboard do.
// contract: gpuikit.platform.linux-main-web-view-receives-the-keys
pub fn the_field_of_the_main_web_view_receives_the_keys_that_a_person_types() -> Result<(), String>
{
    use futures::FutureExt as _;
    use gtk::prelude::*;
    use soksak_host_gpuikit::platform::linux::{self, foreign_top};
    use wry::WebViewExtUnix as _;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::wrapper::ConnectionExt as _;

    let _watch =
        end_after_limit("the_field_of_the_main_web_view_receives_the_keys_that_a_person_types");
    with_window_views_task(|parent, views, executor| async move {
        let id = parent.id();
        let (pages, mut reports) = futures::channel::mpsc::unbounded::<String>();
        let builder = wry::WebViewBuilder::new()
            .with_ipc_handler(move |request| {
                // default: a receiver that ended keeps no report, because the test already ended.
                let _ = pages.unbounded_send(request.body().clone());
            })
            .with_html(KEYS_PAGE);
        let size = foreign_top::size(id)?;
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
            size: wry::dpi::LogicalSize::new(size.width, size.height).into(),
        };
        let view = linux::build_child(builder, &parent, bounds)
            .map_err(|error| format!("child web view: {error}"))?;
        linux::register_main(&view)?;
        let container = view
            .webview()
            .toplevel()
            .ok_or("the web view is in no window")?
            .window()
            .ok_or("the GtkWindow of the container has no GdkWindow")?
            .downcast::<gdkx11::X11Window>()
            .map_err(|_| "the GdkWindow of the container is no X11 window".to_string())?
            .xid() as u32;
        views.borrow_mut().push(view);

        let (connection, screen) = x11rb::connect(None)
            .map_err(|error| format!("the X display does not answer: {error}"))?;
        let connection = std::sync::Arc::new(connection);
        let root = connection.setup().roots[screen].root;
        let failed = |error: &dyn std::fmt::Display| error.to_string();
        let focus_events =
            xproto::ChangeWindowAttributesAux::new().event_mask(xproto::EventMask::FOCUS_CHANGE);
        for window in [id, container] {
            connection
                .change_window_attributes(window, &focus_events)
                .map_err(|error| failed(&error))?
                .check()
                .map_err(|error| failed(&error))?;
        }
        // The reading thread ends at a client message to a window of its own connection, which the X server gives the client
        // that created the window when the event mask of the send is empty.
        let own = connection.generate_id().map_err(|error| failed(&error))?;
        connection
            .create_window(
                0,
                own,
                root,
                -1,
                -1,
                1,
                1,
                0,
                xproto::WindowClass::INPUT_ONLY,
                x11rb::COPY_FROM_PARENT,
                &xproto::CreateWindowAux::new(),
            )
            .map_err(|error| failed(&error))?
            .check()
            .map_err(|error| failed(&error))?;
        let (sender, mut changes) =
            futures::channel::mpsc::unbounded::<Result<FocusChange, String>>();
        let reader = std::sync::Arc::clone(&connection);
        let reading = std::thread::spawn(move || {
            loop {
                let change = match reader.wait_for_event() {
                    Ok(Event::FocusIn(event))
                        if event.event == container && event.mode == xproto::NotifyMode::NORMAL =>
                    {
                        Ok(FocusChange::ContainerIn)
                    }
                    Ok(Event::FocusOut(event))
                        if event.event == container && event.mode == xproto::NotifyMode::NORMAL =>
                    {
                        Ok(FocusChange::ContainerOut)
                    }
                    Ok(Event::FocusOut(event))
                        if event.event == id && event.detail == xproto::NotifyDetail::INFERIOR =>
                    {
                        Ok(FocusChange::IntoChild)
                    }
                    Ok(Event::ClientMessage(event)) if event.window == own => return,
                    Ok(_) => continue,
                    Err(error) => Err(format!("the X connection of the test failed: {error}")),
                };
                let end = change.is_err();
                if sender.unbounded_send(change).is_err() || end {
                    return;
                }
            }
        });

        let typed = async {
            let mut last = None;
            if !report_of(&mut reports, "loaded", &mut last).await {
                return Err("the page ended before its load".to_string());
            }
            let mut on_container = false;
            foreign_top::focus(id)?;
            focus_change(&mut changes, &FocusChange::IntoChild, &mut on_container).await?;

            let scale = foreign_top::scale(id)?;
            let point = connection
                .translate_coordinates(
                    container,
                    root,
                    (FIELD.0 * scale) as i16,
                    (FIELD.1 * scale) as i16,
                )
                .map_err(|error| failed(&error))?
                .reply()
                .map_err(|error| failed(&error))?;
            for (kind, detail) in [
                (xproto::MOTION_NOTIFY_EVENT, 0),
                (xproto::BUTTON_PRESS_EVENT, 1),
                (xproto::BUTTON_RELEASE_EVENT, 1),
            ] {
                connection
                    .xtest_fake_input(kind, detail, 0, root, point.dst_x, point.dst_y, 0)
                    .map_err(|error| failed(&error))?;
            }
            connection.sync().map_err(|error| failed(&error))?;
            if !report_of(&mut reports, "focus", &mut last).await {
                return Err("the page ended before the field took the focus".to_string());
            }
            // The keys go to the field only after the focus entered the container; a key typed before it would test the order of
            // two clients of the X server.
            if !on_container {
                let entered =
                    focus_change(&mut changes, &FocusChange::ContainerIn, &mut on_container);
                futures::select! {
                    entered = Box::pin(entered.fuse()) => entered?,
                    _ = executor.timer(KEYS_BOUND).fuse() => {}
                }
            }

            let setup = connection.setup();
            let first = setup.min_keycode;
            let mapping = connection
                .get_keyboard_mapping(first, setup.max_keycode - first + 1)
                .map_err(|error| failed(&error))?
                .reply()
                .map_err(|error| failed(&error))?;
            let per_keycode = usize::from(mapping.keysyms_per_keycode);
            for character in TYPED.chars() {
                let keycode = mapping
                    .keysyms
                    .chunks(per_keycode)
                    .position(|keysyms| keysyms.first() == Some(&u32::from(character)))
                    .ok_or_else(|| {
                        format!("the keyboard of the display has no key for {character:?}")
                    })?;
                let keycode = first + keycode as u8;
                for kind in [xproto::KEY_PRESS_EVENT, xproto::KEY_RELEASE_EVENT] {
                    connection
                        .xtest_fake_input(kind, keycode, 0, root, 0, 0, 0)
                        .map_err(|error| failed(&error))?;
                }
            }
            connection.sync().map_err(|error| failed(&error))?;
            let expected = format!("value:{TYPED}");
            let received = report_of(&mut reports, &expected, &mut last);
            let received = futures::select! {
                received = Box::pin(received.fuse()) => received,
                _ = executor.timer(KEYS_BOUND).fuse() => false,
            };
            if received {
                return Ok(());
            }
            let focus = connection
                .get_input_focus()
                .map_err(|error| failed(&error))?
                .reply()
                .map_err(|error| failed(&error))?
                .focus;
            Err(format!(
                "the field received no {TYPED:?} within {KEYS_BOUND:?} after the keys; the last report of the page is {last:?}, \
                 the input focus is 0x{focus:x}, the GPUI window 0x{id:x} and the container of the web view 0x{container:x}"
            ))
        };
        let answered = typed.await;
        let ended = connection
            .send_event(
                false,
                own,
                xproto::EventMask::NO_EVENT,
                xproto::ClientMessageEvent::new(32, own, xproto::AtomEnum::NONE, [0u32; 5]),
            )
            .map_err(|error| failed(&error))
            .and_then(|_| connection.sync().map_err(|error| failed(&error)))
            .and_then(|()| {
                reading
                    .join()
                    .map_err(|_| "the thread that reads the focus changes panicked".to_string())
            });
        answered.and(ended)
    })
}

// A GtkWindow freezes the frame clock of its GdkWindow when it asks for a size that its GdkWindow does not have, at its show and
// at each later layout of its widgets, and GDK gives no frame clock to a foreign GdkWindow, the wrapper of an X window that GDK
// did not create. So the container of a child web view is a GdkWindow with a frame clock, and GDK logs no critical message when
// the web view is created and its widgets ask for a size larger than its container.
// contract: gpuikit.platform.linux-child-web-view-shows-without-gdk-critical
pub fn a_child_web_view_shows_without_a_gdk_critical_message() -> Result<(), String> {
    use gtk::prelude::*;
    use wry::WebViewExtUnix as _;

    with_child_web_view(|view| {
        let window = view
            .webview()
            .toplevel()
            .ok_or("the web view is in no window")?;
        let gdk_window = window
            .window()
            .ok_or("the GtkWindow of the container has no GdkWindow")?;
        // The web view asks for a size larger than its container, so the GtkWindow asks its GdkWindow for a new size.
        view.webview()
            .set_size_request(VIEW.0 as i32 * 2, VIEW.1 as i32 * 2);
        window
            .downcast_ref::<gtk::Window>()
            .ok_or("the top level widget of the web view is not a window")?
            .check_resize();
        if gdk_window.frame_clock().is_none() {
            return Err(
                "the GdkWindow of the container of the child web view has no frame clock"
                    .to_string(),
            );
        }
        Ok(())
    })
}

// The GtkWindow that wry made for the container of a child web view owns the X window of the container, so the drop of the web
// view destroys the GtkWindow through GTK, which destroys that X window, and no GtkWindow stays for a closed web view.
// contract: gpuikit.platform.linux-closed-child-web-view-frees-its-gtk-window
pub fn a_closed_child_web_view_frees_its_gtk_window() -> Result<(), String> {
    use gtk::glib;
    use gtk::prelude::*;
    use wry::WebViewExtUnix as _;

    with_window(|parent, _| {
        let toplevels = gtk::Window::list_toplevels().len();
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
            size: wry::dpi::LogicalSize::new(VIEW.0, VIEW.1).into(),
        };
        let builder = wry::WebViewBuilder::new().with_html("<!doctype html>");
        let view = soksak_host_gpuikit::platform::linux::build_child(builder, parent, bounds)
            .map_err(|error| format!("child web view: {error}"))?;
        let window = view
            .webview()
            .toplevel()
            .ok_or("the web view is in no window")?
            .downcast::<gtk::Window>()
            .map_err(|_| "the top level widget of the web view is not a window".to_string())?
            .downgrade();
        drop(view);
        let context = glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
        if window.upgrade().is_some() {
            return Err("the GtkWindow of the closed child web view still exists".to_string());
        }
        let remaining = gtk::Window::list_toplevels().len();
        if remaining != toplevels {
            return Err(format!(
                "{remaining} GtkWindows exist after the close of the child web view, {toplevels} before its creation"
            ));
        }
        Ok(())
    })
}

// The menu bar sits above the web view in the GtkWindow of the main web view; an item of the host runs its call when it is
// chosen and when the window receives its key.
// contract: gpuikit.platform.linux-menu-bar-runs-the-host-items
pub fn the_menu_bar_of_the_window_runs_the_items_of_the_host() -> Result<(), String> {
    use gtk::prelude::*;
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::linux;
    use std::sync::{Arc, Mutex, PoisonError};

    with_child_web_view(|view| {
        let host_window = linux::register_main(view)?;
        // SAFETY: register_main returned the address of the GtkWindow that the web view holds while it lives.
        let window: gtk::Window = unsafe {
            gtk::glib::translate::from_glib_none(host_window as *mut gtk::ffi::GtkWindow)
        };
        let chosen = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&chosen);
        linux::menu::set_menu(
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
        let container = window
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .ok_or("the window holds no box")?;
        let children = container.children();
        let bar = children
            .first()
            .and_then(|child| child.clone().downcast::<gtk::MenuBar>().ok())
            .ok_or("the first child of the box is not a menu bar")?;
        // The registration of the main web view puts it into the window composition, a GtkOverlay that takes its place in the
        // box (docs/spec/hosts.md#linux-state), so the page is the web view or the overlay that holds it.
        let web_view = children
            .iter()
            .find(|child| {
                child.is::<webkit2gtk::WebView>()
                    || (*child)
                        .clone()
                        .downcast::<gtk::Overlay>()
                        .ok()
                        .and_then(|overlay| overlay.child())
                        .is_some_and(|inner| inner.is::<webkit2gtk::WebView>())
            })
            .ok_or("the box holds no web view and no composition of one")?;
        // wry lays out the window only when it places the web view, so the menu bar has a place only when the adapter lays
        // the window out again after it added the bar.
        let (bar_place, view_place) = (bar.allocation(), web_view.allocation());
        if bar_place.height() <= 1 || view_place.y() != bar_place.y() + bar_place.height() {
            return Err(format!(
                "the menu bar lies at {:?} and the web view at {:?}, not the web view below the bar",
                (
                    bar_place.x(),
                    bar_place.y(),
                    bar_place.width(),
                    bar_place.height()
                ),
                (
                    view_place.x(),
                    view_place.y(),
                    view_place.width(),
                    view_place.height()
                ),
            ));
        }
        let file = bar
            .children()
            .first()
            .and_then(|item| item.clone().downcast::<gtk::MenuItem>().ok())
            .ok_or("the menu bar holds no menu")?;
        let item = file
            .submenu()
            .and_then(|menu| menu.downcast::<gtk::Menu>().ok())
            .and_then(|menu| menu.children().first().cloned())
            .and_then(|item| item.downcast::<gtk::MenuItem>().ok())
            .ok_or("the File menu holds no item")?;
        item.activate();
        let pressed = gtk::accel_groups_activate(
            &window,
            *gtk::gdk::keys::constants::comma,
            gtk::gdk::ModifierType::CONTROL_MASK,
        );
        if !pressed {
            return Err("the window has no accelerator for control and comma".to_string());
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

/// The keystrokes that the test dispatches to its window and whether GPUI handled each, in the order of the dispatch.
type Dispatched = Vec<(&'static str, bool)>;

/// Dispatches each keystroke of keys to window, as GPUI dispatches a key that it read, after window drew a frame: GPUI matches a
/// key against the dispatch tree of the last frame.
fn dispatch_after_frame(
    window: &gpui::Window,
    keys: &'static [&'static str],
    done: impl FnOnce(&mut gpui::Window, &mut gpui::App, Result<Dispatched, String>) + 'static,
) {
    // The window draws in the frame after its open, so the second frame dispatches against a drawn tree.
    window.on_next_frame(move |window, _cx| {
        window.on_next_frame(move |window, cx| {
            let dispatched = keys
                .iter()
                .map(|key| {
                    gpui::Keystroke::parse(key)
                        .map(|keystroke| (*key, window.dispatch_keystroke(keystroke, cx)))
                        .map_err(|error| format!("keystroke {key}: {error}"))
                })
                .collect();
            done(window, cx, dispatched);
        });
    });
}

// GPUI holds the keyboard of the workbench at its focus proxy, where GTK receives no key, so the key of an item of the host runs
// the item through a key binding of GPUI, the command key as the control key of Linux; a key that the next menu no longer holds
// runs nothing.
// contract: gpuikit.platform.linux-menu-keys-are-gpui-key-bindings
pub fn the_keys_of_the_menu_run_the_items_of_the_host_in_gpui() -> Result<(), String> {
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let _watch = end_after_limit("the_keys_of_the_menu_run_the_items_of_the_host_in_gpui");
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let (sender, mut chosen) = futures::channel::mpsc::unbounded::<String>();
        let menu = |items| {
            vec![Menu {
                id: "file",
                title: Some("File".to_string()),
                items,
            }]
        };
        let (pressed, mut presses) = futures::channel::mpsc::unbounded::<Result<Dispatched, String>>();
        let started = (|| {
            let first = sender.clone();
            linux::menu::set_menu(
                menu(vec![
                    MenuItem::Command {
                        id: "core.settings.open",
                        title: "Settings".to_string(),
                        key: Some("cmd+,"),
                    },
                    MenuItem::Command {
                        id: "core.window.new",
                        title: "New Window".to_string(),
                        key: Some("shift+cmd+n"),
                    },
                ]),
                // default: a receiver that ended keeps no id, because the test already ended.
                move |id| drop(first.unbounded_send(id.to_string())),
            )?;
            linux::menu::bind_keys(cx)?;
            let window = cx
                .open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, _| {
                    dispatch_after_frame(window, &["ctrl-,", "ctrl-shift-n"], move |window, cx, first| {
                        let second = sender.clone();
                        let menu = linux::menu::set_menu(
                            menu(vec![MenuItem::Command {
                                id: "core.settings.open",
                                title: "Settings".to_string(),
                                key: None,
                            }]),
                            // default: a receiver that ended keeps no id, because the test already ended.
                            move |id| drop(second.unbounded_send(id.to_string())),
                        )
                        .and_then(|()| linux::menu::bind_keys(cx));
                        if let Err(error) = menu {
                            // default: the receiver lives until the test task read its answer.
                            let _ = pressed.unbounded_send(Err(error));
                            return;
                        }
                        dispatch_after_frame(window, &["ctrl-,"], move |_, _, again| {
                            let both = first.and_then(|mut first| {
                                first.extend(again?);
                                Ok(first)
                            });
                            // default: the receiver lives until the test task read its answer.
                            let _ = pressed.unbounded_send(both);
                        });
                    });
                })
                .map_err(|error| format!("window update: {error}"))
        })();
        let limit = cx.background_executor().timer(LIMIT);
        cx.spawn(async move |cx| {
            use futures::FutureExt as _;
            use futures::StreamExt as _;
            let judged = async {
                started?;
                let dispatched = presses
                    .next()
                    .await
                    .ok_or("the window ended before it dispatched the keys")??;
                let expected = [("ctrl-,", true), ("ctrl-shift-n", true), ("ctrl-,", false)];
                if dispatched != expected {
                    return Err(format!(
                        "GPUI handled the keys {dispatched:?}, expected {expected:?}"
                    ));
                }
                let mut ids = Vec::new();
                while ids.len() < 2 {
                    match chosen.next().await {
                        Some(id) => ids.push(id),
                        None => break,
                    }
                }
                if ids != ["core.settings.open", "core.window.new"] {
                    return Err(format!(
                        "the keys ran the items {ids:?}, expected the settings item and the new window item"
                    ));
                }
                Ok(())
            };
            let answered = futures::select! {
                judged = Box::pin(judged.fuse()) => judged,
                _ = limit.fuse() => Err(format!("the keys ran no items within {LIMIT:?}")),
            };
            *shared.borrow_mut() = Some(answered);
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

// GPUI destroys its X window when it removes a window, and the X server destroys the containers of the web views with it,
// behind GDK. The adapter closes the web views first, through GTK, so GDK destroys the windows of their widgets itself, and the
// close of the GPUI window that follows ends no process with an X error and makes GDK and GTK warn nothing.
// contract: gpuikit.platform.linux-window-close-ends-the-web-views-first
pub fn the_close_of_a_gpui_window_closes_its_web_views_first_and_warns_nothing()
-> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let answer = shared;
        let fail = |answer: &Rc<RefCell<Option<Result<(), String>>>>, cx: &mut gpui::App, error: String| {
            *answer.borrow_mut() = Some(Err(error));
            cx.quit();
        };
        if let Err(error) = linux::start_main_context(cx) {
            return fail(&answer, cx, error);
        }
        let open = |cx: &mut gpui::App| {
            cx.open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                .map_err(|error| format!("open window: {error}"))
        };
        // The second window keeps the application running after the first closes.
        let (closing, staying) = match (open(cx), open(cx)) {
            (Ok(closing), Ok(staying)) => (closing, staying),
            (Err(error), _) | (_, Err(error)) => return fail(&answer, cx, error),
        };
        let built = closing.update(cx, |_, window, _| {
            let parent = linux::parent_window(window)?;
            let bounds = wry::Rect {
                position: wry::dpi::LogicalPosition::new(0.0, 0.0).into(),
                size: wry::dpi::LogicalSize::new(VIEW.0, VIEW.1).into(),
            };
            let builder = wry::WebViewBuilder::new().with_html("<!doctype html>");
            let view = linux::build_child(builder, &parent, bounds)
                .map_err(|error| format!("child web view: {error}"))?;
            linux::register_main(&view)?;
            let id = match raw_window_handle::HasWindowHandle::window_handle(window)
                .map_err(|error| error.to_string())?
                .as_raw()
            {
                raw_window_handle::RawWindowHandle::Xcb(handle) => handle.window.get(),
                _ => return Err("the GPUI window is not an X11 window".to_string()),
            };
            Ok::<_, String>((id, Box::into_raw(Box::new(view)) as usize))
        });
        let (id, view) = match built {
            Ok(Ok(built)) => built,
            Ok(Err(error)) => return fail(&answer, cx, error),
            Err(error) => return fail(&answer, cx, format!("window update: {error}")),
        };
        // A connection of the test hears the DestroyNotify of the X window of GPUI, after which the X server has destroyed the
        // containers too.
        let watched = (|| {
            let (connection, _) = x11rb::connect(None).map_err(|error| error.to_string())?;
            connection
                .change_window_attributes(
                    id,
                    &xproto::ChangeWindowAttributesAux::new()
                        .event_mask(xproto::EventMask::STRUCTURE_NOTIFY),
                )
                .map_err(|error| error.to_string())?
                .check()
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(connection)
        })();
        let connection = match watched {
            Ok(connection) => connection,
            Err(error) => return fail(&answer, cx, format!("X connection of the test: {error}")),
        };
        let (removed, mut removals) = futures::channel::mpsc::unbounded::<()>();
        let remove = Box::new(move || {
            // default: a receiver that ended keeps no removal, because the test already ended.
            let _ = removed.unbounded_send(());
        });
        let gpui_closes = linux::end_window(id, Box::new(move || vec![view as *mut wry::WebView]), remove);
        cx.spawn(async move |cx| {
            let ended = async {
                if !gpui_closes {
                    futures::StreamExt::next(&mut removals)
                        .await
                        .ok_or("the adapter ended without removing the window")?;
                }
                closing
                    .update(cx, |_, window, _| window.remove_window())
                    .map_err(|error| format!("remove window: {error}"))?;
                loop {
                    let event = connection.wait_for_event().map_err(|error| error.to_string())?;
                    if matches!(event, x11rb::protocol::Event::DestroyNotify(event) if event.window == id) {
                        break;
                    }
                }
                // GDK reads the events that the X server sent before the answer of its sync, so the main context then holds
                // the DestroyNotify of every window of GDK that the destruction ended, and GDK and GTK log each warning of
                // the close while the test runs (`without_toolkit_warnings`).
                gtk::gdk::Display::default()
                    .ok_or("GDK has no display")?
                    .sync();
                let context = gtk::glib::MainContext::default();
                while context.pending() {
                    context.iteration(false);
                }
                Ok(())
            };
            let result: Result<(), String> = ended.await;
            *answer.borrow_mut() = Some(result);
            // default: the last window ends the application, and a window that already ended needs no removal.
            let _ = staying.update(cx, |_, window, _| window.remove_window());
        })
        .detach();
    });
    // default: an application that ended before its start callback ran gave no answer, which is the failure of the test.
    answer
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the application ended before it answered".to_string()))
}

// The gpuikit host installs the Dock menu of Linux, the launcher actions, through the host platform operation, as its start does; the
// platform then reads the new window action from the desktop entry and runs it through the session bus of the display session, as a
// launcher does, and a call of Open under the identifier of the build passes its address to the deep link function of the
// installation, as a desktop opens a link (docs/spec/hosts.md#linux-deep-links).
// contract: gpuikit.platform.linux-launcher-actions-and-deep-links-arrive-through-the-session-bus
pub fn the_framework_receives_the_launcher_actions_and_the_deep_links_through_the_session_bus()
-> Result<(), String> {
    use gtk::gio;
    use gtk::glib;
    use gtk::prelude::*;
    use soksak_host::framework::Framework as _;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    // The title that the test passes, as the host passes the title of its menu table.
    const NEW_WINDOW: &str = "Open a Window";
    const LINK: &str = "soksak://core/open?path=%2Ftmp";
    // The start prepares GTK on the X11 display before it installs the Dock menu, and GTK names the program of the desktop entry.
    let _gpui = soksak_host_gpuikit::platform::linux::application()?;
    let opened = Rc::new(Cell::new(0));
    let count = Rc::clone(&opened);
    let received = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = Rc::clone(&received);
    soksak_host_gpuikit::Framework
        .install_dock(
            NEW_WINDOW,
            Box::new(move || count.set(count.get() + 1)),
            Box::new(move |address| sink.borrow_mut().push(address)),
        )
        .map_err(|error| error.to_string())?;
    let platform = soksak_host::platform::current()?;
    let items = platform.dock_items()?;
    if items != serde_json::json!([NEW_WINDOW]) {
        return Err(format!("the launcher actions are {items}"));
    }
    platform.dock_select(NEW_WINDOW)?;
    let context = glib::MainContext::default();
    let started = std::time::Instant::now();
    while opened.get() == 0 {
        if started.elapsed() > LIMIT {
            return Err(format!(
                "the new window action did not run within {LIMIT:?}"
            ));
        }
        context.iteration(true);
    }
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")
        .map_err(|error| format!("the session bus of the display session: {error}"))?;
    let desktop = gio::DBusConnection::for_address_sync(
        &address,
        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        gio::Cancellable::NONE,
    )
    .map_err(|error| format!("the desktop connection: {error}"))?;
    let identifier = soksak_sok::identity::identity();
    let path = format!("/{}", identifier.replace('.', "/").replace('-', "_"));
    let parameters = (
        vec![LINK.to_string()],
        std::collections::HashMap::<String, glib::Variant>::new(),
    )
        .to_variant();
    let replied: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let reply = Rc::clone(&replied);
    desktop.call(
        Some(identifier),
        &path,
        "org.freedesktop.Application",
        "Open",
        Some(&parameters),
        None,
        gio::DBusCallFlags::NONE,
        LIMIT.as_millis() as i32,
        gio::Cancellable::NONE,
        move |result| {
            *reply.borrow_mut() = Some(result.map(|_| ()).map_err(|error| error.to_string()));
        },
    );
    while replied.borrow().is_none() {
        context.iteration(true);
    }
    let reply = replied.borrow_mut().take();
    reply.ok_or("the Open call gave no reply")??;
    let received = received.borrow();
    if *received != [LINK] {
        return Err(format!(
            "the deep link function received {received:?}, expected [{LINK}]"
        ));
    }
    Ok(())
}

// A gpuikit window has no main web view, so the library creates the composition window of the GPUI window: a GtkWindow inside the
// X window of GPUI that holds the menu bar of the application above the composition, and the root of the workbench starts at the
// height that GTK gives the bar. The close of the GPUI window destroys the composition window before GPUI destroys its X window.
// contract: gpuikit.platform.linux-composition-window-holds-the-menu-bar
pub fn a_window_without_a_main_page_holds_the_menu_bar_above_its_composition() -> Result<(), String>
{
    use gtk::prelude::*;
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::linux;
    use std::cell::Cell;
    use std::rc::Rc;

    unsafe extern "C" {
        fn sp_composition_window_is(window: *mut std::ffi::c_void) -> bool;
    }
    let _watch =
        end_after_limit("a_window_without_a_main_page_holds_the_menu_bar_above_its_composition");
    let weak = Rc::new(std::cell::RefCell::new(
        None::<gtk::glib::WeakRef<gtk::Window>>,
    ));
    let ended = Rc::clone(&weak);
    with_window_views_task(move |parent, _, executor| async move {
        linux::menu::set_menu(
            vec![Menu {
                id: "file",
                title: Some("File".to_string()),
                items: vec![MenuItem::Command {
                    id: "core.settings.open",
                    title: "Settings".to_string(),
                    key: Some("cmd+,"),
                }],
            }],
            |_| {},
        )?;
        let inset = Rc::new(Cell::new(None::<f64>));
        let reported = Rc::clone(&inset);
        let created =
            linux::composition_window(&parent, Box::new(move |top| reported.set(Some(top))))?;
        // SAFETY: the adapter holds the composition window until the GPUI window ends, after this task.
        if !unsafe { sp_composition_window_is(created) } {
            return Err(
                "the window of the GPUI window is no composition window of the library".to_string(),
            );
        }
        // SAFETY: the composition window lives until the end of the GPUI window, after this task.
        let window: gtk::Window =
            unsafe { gtk::glib::translate::from_glib_none(created as *mut gtk::ffi::GtkWindow) };
        *weak.borrow_mut() = Some(window.downgrade());
        let children = window
            .child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .ok_or("the composition window holds no box")?
            .children();
        let bar = children
            .first()
            .and_then(|child| child.clone().downcast::<gtk::MenuBar>().ok())
            .ok_or("the first child of the box of the composition window is not a menu bar")?;
        if children.len() != 2
            || children
                .iter()
                .any(|child| child.is::<webkit2gtk::WebView>())
        {
            return Err(format!(
                "the box holds {} children, not the bar and the composition",
                children.len()
            ));
        }
        let step = std::time::Duration::from_millis(10);
        let mut waited = std::time::Duration::ZERO;
        while inset.get().is_none_or(|top| top < 1.0) && waited < LIMIT {
            executor.timer(step).await;
            waited += step;
        }
        let bar_place = bar.allocation();
        match inset.get() {
            Some(top)
                if bar_place.height() > 1
                    && top == f64::from(bar_place.y() + bar_place.height()) =>
            {
                Ok(())
            }
            top => Err(format!(
                "the root of the workbench starts at {top:?}, not below the menu bar at {:?}",
                (bar_place.y(), bar_place.height())
            )),
        }
    })?;
    match ended
        .borrow_mut()
        .take()
        .and_then(|window| window.upgrade())
    {
        None => Ok(()),
        Some(_) => Err("the composition window outlives the end of its GPUI window".to_string()),
    }
}

/// The root view of a GPUI window whose frames the adapter counts, as the root of a window without a main page counts them.
struct Counted(std::rc::Rc<std::cell::RefCell<soksak_host_gpuikit::frames::Painted>>);

impl gpui::Render for Counted {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        soksak_host_gpuikit::frames::frame_drawn(&self.0, window, cx);
        gpui::div()
    }
}

// The root of a GPUI window on X11 counts each frame that the window draws: a notice that waits for the next frame is answered after
// a frame that the window drew for it presented, and the frame requests of the display that follow leave the window settled, which
// the counters report to the window status.
// contract: gpuikit.frames.notice-after-the-next-frame
pub fn the_frames_of_a_gpui_window_answer_the_notices_and_settle() -> Result<(), String> {
    use soksak_host_gpuikit::frames::{self, Painted};
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    let _watch = end_after_limit("the_frames_of_a_gpui_window_answer_the_notices_and_settle");
    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        let counters = Arc::new(soksak_host::window_frames::WindowFrames::new("main"));
        let (settled, mut settles) = futures::channel::mpsc::unbounded::<()>();
        counters.on_settled(move || {
            // default: the test ended and reads no more notices.
            let _ = settled.unbounded_send(());
        });
        let painted = Rc::new(RefCell::new(Painted::new(Arc::clone(&counters))));
        let root = Rc::clone(&painted);
        let opened = linux::start_main_context(cx).and_then(|()| {
            cx.open_window(gpui::WindowOptions::default(), |_, cx| {
                cx.new(|_| Counted(root))
            })
            .map_err(|error| format!("open window: {error}"))
        });
        cx.spawn(async move |cx| {
            let answered = async {
                let window = opened?;
                let (noticed, notice) = futures::channel::oneshot::channel();
                window
                    .update(cx, |_, window, _| {
                        frames::after_frame(
                            &painted,
                            Box::new(move |answer| {
                                // default: the test ended and reads no answer.
                                let _ = noticed.send(answer);
                            }),
                            window,
                        )
                    })
                    .map_err(|error| format!("window update: {error}"))?;
                notice
                    .await
                    .map_err(|_| "the notice ended without an answer".to_string())??;
                // The notice runs before the next frame request judges the frame of the notice, so that frame is not counted yet.
                let drawn = counters.counters();
                loop {
                    let counted = counters.counters();
                    if counted.settled && counted.frames > drawn.frames {
                        break;
                    }
                    if futures::StreamExt::next(&mut settles).await.is_none() {
                        return Err("the counters ended without settling".to_string());
                    }
                }
                let counted = counters.counters();
                if counted.command_buffers != counted.frames {
                    return Err(format!("the counters read {counted:?}"));
                }
                window
                    .update(cx, |_, window, _| window.remove_window())
                    .map_err(|error| format!("window removal: {error}"))
            }
            .await;
            *shared.borrow_mut() = Some(answered);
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
