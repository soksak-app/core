//! Tests of the Linux implementation of the GPUI framework adapter on an X11 display, which the target
//! tests/platform/linux/linux_window_test.rs runs on the main thread of its process.

use gpui_kit as gpui;
use gpui_kit::AppContext as _;

/// The time limit of a test, after which it fails.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The toolkit reads of the native test interface of the host tests (packages/native/tests/platform/linux/support/host_test_api.h),
/// which the tests call in place of a binding of GTK in Rust. The library lies in the folder of the pkg-config package soksak-linux,
/// whose path the build script gives the tests (`make -C packages/native build-host-test`).
mod native {
    use std::ffi::{CStr, CString, c_char, c_int, c_ulong, c_void};

    #[link(name = "soksak-linux-host-test")]
    unsafe extern "C" {
        fn sp_host_test_toolkit_messages_watch() -> *const c_char;
        fn sp_host_test_toolkit_messages_take(
            messages: *mut c_char,
            size: usize,
            count: *mut u64,
        ) -> *const c_char;
        fn sp_host_test_toolkit_events_read() -> *const c_char;
        fn sp_host_test_main_context_iterate(wait: bool) -> *const c_char;
        fn sp_host_test_panel_answer(folder: *const c_char, accept: bool) -> *const c_char;
        fn sp_host_test_panel_report(
            title: *mut c_char,
            transient: *mut c_ulong,
            refusal: *mut c_char,
            size: usize,
        ) -> *const c_char;
        fn sp_host_test_panel_cancel() -> *const c_char;
        fn sp_host_test_application_open(
            name: *const c_char,
            path: *const c_char,
            uri: *const c_char,
            timeout: c_int,
        ) -> *const c_char;
        fn sp_host_test_application_open_reply(
            replied: *mut bool,
            refusal: *mut c_char,
            size: usize,
        ) -> *const c_char;
        fn sp_host_test_composition_menu_bar(
            window: *mut c_void,
            children: *mut u64,
            y: *mut c_int,
            height: *mut c_int,
        ) -> *const c_char;
        fn sp_host_test_composition_menu_item_activate(window: *mut c_void) -> *const c_char;
        fn sp_host_test_window_accelerator(
            window: *mut c_void,
            accelerator: *const c_char,
            pressed: *mut bool,
        ) -> *const c_char;
        fn sp_host_test_object_watch(object: *mut c_void, slot: *mut *mut c_void) -> *const c_char;
        fn sp_host_test_composition_webview(
            window: *mut c_void,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
        ) -> *const c_char;
        fn sp_host_test_composition_drags(motions: *mut u64, drops: *mut u64) -> *const c_char;
        fn sp_host_test_file_drag_source(
            x: c_int,
            y: c_int,
            width: c_int,
            height: c_int,
            uris: *const c_char,
            window: *mut c_ulong,
        ) -> *const c_char;
        fn sp_host_test_file_drag_report(ended: *mut bool, failed: *mut bool) -> *const c_char;
        fn sp_host_test_file_drag_close() -> *const c_char;
        fn sp_host_test_end() -> *const c_char;
    }

    /// The size of the text buffers that the interface writes.
    const TEXT: usize = 4096;

    /// The answer of a function of the interface: NULL or the error message that it returned.
    fn answer(error: *const c_char) -> Result<(), String> {
        if error.is_null() {
            return Ok(());
        }
        // SAFETY: the interface returns a NUL-terminated static text or the buffer of the caller.
        Err(unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned())
    }

    fn text(buffer: &[u8]) -> String {
        CStr::from_bytes_until_nul(buffer)
            .map(|text| text.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn c_text(text: &str) -> Result<CString, String> {
        CString::new(text).map_err(|error| format!("{text:?}: {error}"))
    }

    pub fn toolkit_messages_watch() -> Result<(), String> {
        // SAFETY: the call takes no argument.
        answer(unsafe { sp_host_test_toolkit_messages_watch() })
    }

    /// The warnings and critical messages of GDK and GTK since the watch, one a line.
    pub fn toolkit_messages_take() -> Result<Vec<String>, String> {
        let mut buffer = vec![0u8; TEXT];
        let mut count = 0u64;
        // SAFETY: the buffer and the count outlive the call, which writes at most TEXT bytes.
        answer(unsafe {
            sp_host_test_toolkit_messages_take(buffer.as_mut_ptr().cast(), TEXT, &mut count)
        })?;
        if count == 0 {
            return Ok(Vec::new());
        }
        Ok(text(&buffer).lines().map(str::to_string).collect())
    }

    pub fn toolkit_events_read() -> Result<(), String> {
        // SAFETY: the call takes no argument.
        answer(unsafe { sp_host_test_toolkit_events_read() })
    }

    pub fn main_context_iterate(wait: bool) -> Result<(), String> {
        // SAFETY: the call takes a value.
        answer(unsafe { sp_host_test_main_context_iterate(wait) })
    }

    pub fn panel_answer(folder: &std::path::Path, accept: bool) -> Result<(), String> {
        let folder = c_text(&folder.to_string_lossy())?;
        // SAFETY: the interface copies the folder during the call.
        answer(unsafe { sp_host_test_panel_answer(folder.as_ptr(), accept) })
    }

    /// The title of the dialog that the last answer answered and its WM_TRANSIENT_FOR window.
    pub fn panel_report() -> Result<(String, u32), String> {
        let mut title = vec![0u8; TEXT];
        let mut refusal = vec![0u8; TEXT];
        let mut transient: c_ulong = 0;
        // SAFETY: the buffers and the window outlive the call, which writes at most TEXT bytes into each.
        answer(unsafe {
            sp_host_test_panel_report(
                title.as_mut_ptr().cast(),
                &mut transient,
                refusal.as_mut_ptr().cast(),
                TEXT,
            )
        })?;
        let transient =
            u32::try_from(transient).map_err(|error| format!("transient window: {error}"))?;
        Ok((text(&title), transient))
    }

    pub fn panel_cancel() -> Result<(), String> {
        // SAFETY: the call takes no argument.
        answer(unsafe { sp_host_test_panel_cancel() })
    }

    pub fn application_open(
        name: &str,
        path: &str,
        uri: &str,
        timeout: std::time::Duration,
    ) -> Result<(), String> {
        let (name, path, uri) = (c_text(name)?, c_text(path)?, c_text(uri)?);
        let timeout = c_int::try_from(timeout.as_millis()).map_err(|error| error.to_string())?;
        // SAFETY: the interface copies the texts during the call.
        answer(unsafe {
            sp_host_test_application_open(name.as_ptr(), path.as_ptr(), uri.as_ptr(), timeout)
        })
    }

    /// Whether the reply of the Open call arrived, or its error.
    pub fn application_open_reply() -> Result<bool, String> {
        let mut replied = false;
        let mut refusal = vec![0u8; TEXT];
        // SAFETY: the flag and the buffer outlive the call, which writes at most TEXT bytes.
        answer(unsafe {
            sp_host_test_application_open_reply(&mut replied, refusal.as_mut_ptr().cast(), TEXT)
        })?;
        Ok(replied)
    }

    /// The number of children of the box of a composition window and the place of its menu bar, y and height.
    pub fn composition_menu_bar(window: *mut c_void) -> Result<(u64, i32, i32), String> {
        let (mut children, mut y, mut height) = (0u64, 0, 0);
        // SAFETY: the window is a composition window that lives during the call, and the results outlive it.
        answer(unsafe {
            sp_host_test_composition_menu_bar(window, &mut children, &mut y, &mut height)
        })?;
        Ok((children, y, height))
    }

    pub fn composition_menu_item_activate(window: *mut c_void) -> Result<(), String> {
        // SAFETY: the window is a composition window that lives during the call.
        answer(unsafe { sp_host_test_composition_menu_item_activate(window) })
    }

    pub fn window_accelerator(window: *mut c_void, accelerator: &str) -> Result<bool, String> {
        let accelerator = c_text(accelerator)?;
        let mut pressed = false;
        // SAFETY: the window lives during the call, and the flag outlives it.
        answer(unsafe {
            sp_host_test_window_accelerator(window, accelerator.as_ptr(), &mut pressed)
        })?;
        Ok(pressed)
    }

    /// Watches object, so the returned slot holds NULL once GLib finalized it. The slot stays allocated for the process, because
    /// GLib writes it at the finalization of object.
    pub fn object_watch(
        object: *mut c_void,
    ) -> Result<&'static std::cell::Cell<*mut c_void>, String> {
        let slot: &'static std::cell::Cell<*mut c_void> =
            Box::leak(Box::new(std::cell::Cell::new(std::ptr::null_mut())));
        // SAFETY: the slot lives for the process, and the object lives during the call.
        answer(unsafe { sp_host_test_object_watch(object, slot.as_ptr()) })?;
        Ok(slot)
    }

    /// Puts a web view in a surface of the composition of the composition window window at x, y with width and height.
    pub fn composition_webview(
        window: *mut c_void,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Result<(), String> {
        // SAFETY: the window is a composition window that lives during the call.
        answer(unsafe { sp_host_test_composition_webview(window, x, y, width, height) })
    }

    /// The drag-motion and drag-drop signals that the web view of composition_webview received.
    pub fn composition_drags() -> Result<(u64, u64), String> {
        let (mut motions, mut drops) = (0u64, 0u64);
        // SAFETY: the counts outlive the call.
        answer(unsafe { sp_host_test_composition_drags(&mut motions, &mut drops) })?;
        Ok((motions, drops))
    }

    /// Shows a GTK drag source of the URIs uris at x, y of the screen with width and height and returns its X window.
    pub fn file_drag_source(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        uris: &str,
    ) -> Result<u32, String> {
        let uris = c_text(uris)?;
        let mut window: c_ulong = 0;
        // SAFETY: the interface copies the URIs during the call, and the window outlives it.
        answer(unsafe {
            sp_host_test_file_drag_source(x, y, width, height, uris.as_ptr(), &mut window)
        })?;
        u32::try_from(window).map_err(|error| format!("drag source window: {error}"))
    }

    /// Whether the drag of the source ended and whether GTK reported its failure.
    pub fn file_drag_report() -> Result<(bool, bool), String> {
        let (mut ended, mut failed) = (false, false);
        // SAFETY: the flags outlive the call.
        answer(unsafe { sp_host_test_file_drag_report(&mut ended, &mut failed) })?;
        Ok((ended, failed))
    }

    pub fn file_drag_close() -> Result<(), String> {
        // SAFETY: the call takes no argument.
        answer(unsafe { sp_host_test_file_drag_close() })
    }

    /// Ends the web context of the web views of the interface and waits for the end of each child process.
    pub fn end() -> Result<(), String> {
        // SAFETY: the call takes no argument.
        answer(unsafe { sp_host_test_end() })
    }
}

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

// The checks declare the Mesa Vulkan software driver (lavapipe), whose driver name is llvmpipe; the GL adapter of wgpu reports no
// driver name (docs/spec/hosts.md#linux-state).
// contract: gpuikit.platform.linux-gpui-renders-with-lavapipe
pub fn the_gpui_window_renders_with_the_declared_lavapipe_driver() -> Result<(), String> {
    with_window_task(|_, _| async { Ok(()) })?;
    let specs = GPU
        .with(|gpu| gpu.borrow_mut().take())
        .ok_or("GPUI gave no GPU of the window")?;
    println!(
        "gpu: {} / {} / {} (software: {})",
        specs.device_name, specs.driver_name, specs.driver_info, specs.is_software_emulated
    );
    if specs.driver_name != "llvmpipe" {
        return Err(format!(
            "GPUI renders with the driver {:?} ({}), not with the declared lavapipe",
            specs.driver_name, specs.driver_info
        ));
    }
    Ok(())
}

thread_local! {
    /// The GPU of the last window that `with_window_task` opened.
    static GPU: std::cell::RefCell<Option<gpui::GpuSpecs>> = const { std::cell::RefCell::new(None) };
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

/// Ends the GPUI window whose X window is window as the close of a window ends it (`end_window` of the adapter), and answers
/// when the adapter removes the window; the quit of the application that follows then destroys the X window.
fn end_window(window: u32) -> impl std::future::Future<Output = Result<(), String>> {
    let (removed, removal) = futures::channel::oneshot::channel::<()>();
    let gpui_closes = soksak_host_gpuikit::platform::linux::end_window(
        window,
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

/// Runs test and fails it with each warning and critical message that GDK and GTK logged while it ran
/// (`sp_host_test_toolkit_messages_watch`).
pub fn without_toolkit_warnings(test: fn() -> Result<(), String>) -> Result<(), String> {
    native::toolkit_messages_watch()?;
    let ran = test();
    let messages = native::toolkit_messages_take()?;
    match (ran, messages.is_empty()) {
        (ran, true) => ran,
        (Ok(()), false) => Err(format!("GDK and GTK warned: {messages:?}")),
        (Err(error), false) => Err(format!("{error}; GDK and GTK warned: {messages:?}")),
    }
}

/// Runs the task that work makes for the parent window of a GPUI window in the event loop of a GPUI application whose GLib main
/// context runs, and returns its answer. work also receives the background executor of the application, whose timers bound its
/// waits. The window ends when the task ends (`end_window`), and the application ends after it.
fn with_window_task<F>(
    work: impl FnOnce(soksak_host_gpuikit::platform::linux::ParentWindow, gpui::BackgroundExecutor) -> F
    + 'static,
) -> Result<(), String>
where
    F: std::future::Future<Output = Result<(), String>> + 'static,
{
    with_view_task(|_, _| Empty, work)
}

/// Runs work as `with_window_task` runs it, for a GPUI window whose root view view builds.
fn with_view_task<V, F>(
    view: impl FnOnce(&mut gpui::Window, &mut gpui::Context<V>) -> V + 'static,
    work: impl FnOnce(soksak_host_gpuikit::platform::linux::ParentWindow, gpui::BackgroundExecutor) -> F
    + 'static,
) -> Result<(), String>
where
    V: gpui::Render + 'static,
    F: std::future::Future<Output = Result<(), String>> + 'static,
{
    use soksak_host_gpuikit::platform::linux;
    use std::cell::RefCell;
    use std::rc::Rc;

    let answer: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
    let application = linux::application()?;
    let shared = Rc::clone(&answer);
    application.run(move |cx: &mut gpui::App| {
        // The service runs the steps that a thread of the test posts to the main thread, as the library posts its work.
        soksak_host_gpuikit::service::start(cx);
        let parent = (|| {
            linux::start_main_context(cx)?;
            let window = cx
                .open_window(gpui::WindowOptions::default(), |window, cx| {
                    cx.new(|cx| view(window, cx))
                })
                .map_err(|error| format!("open window: {error}"))?;
            window
                .update(cx, |_, window, _| {
                    GPU.with(|gpu| *gpu.borrow_mut() = window.gpu_specs());
                    linux::parent_window(window)
                })
                .map_err(|error| format!("window update: {error}"))?
        })();
        let executor = cx.background_executor().clone();
        // The event loop of GPUI starts after this callback, so the task, the end of the window and the quit run in a task of
        // that loop.
        cx.spawn(async move |cx| {
            let answered = match parent {
                Ok(parent) => {
                    let id = parent.id();
                    let answered = work(parent, executor).await;
                    let ended = end_window(id).await;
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

/// What the answer of a panel found: the title of the dialog, the window that its X window names as WM_TRANSIENT_FOR, and the
/// failure of the answer.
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
    for (accept, answer) in [(true, Some(expected)), (false, None)] {
        native::panel_answer(folder, accept)?;
        let (give, answered) = panel_answer();
        show(give);
        let chosen = answered.await?;
        let (shown_title, transient_for) = native::panel_report()?;
        if let Some(title) = title
            && shown_title != title
        {
            return Err(format!(
                "the panel has the title {shown_title:?}, expected {title:?}"
            ));
        }
        if transient_for != parent.id() {
            return Err(format!(
                "the panel is transient for {transient_for}, not for the GPUI window {}",
                parent.id()
            ));
        }
        if chosen.as_deref() != answer {
            return Err(format!(
                "the panel answered {chosen:?} to the accept {accept}, expected {answer:?}"
            ));
        }
    }
    Ok(())
}

// Under Xvfb no file chooser portal runs, so GtkFileChooserNative shows the file chooser dialog of GTK, which the test answers
// through the GTK API of the native test interface, as a person answers it.
// contract: gpuikit.platform.linux-folder-panel-answers-the-chosen-folder
pub fn the_folder_panel_answers_the_chosen_folder_and_none_for_a_cancel() -> Result<(), String> {
    use soksak_host_gpuikit::platform::linux;

    with_window_task(|parent, _| async move {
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

    with_window_task(|parent, _| async move {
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
    use soksak_host_gpuikit::platform::linux;

    let _watch = end_after_limit("a_task_of_gpui_runs_while_a_panel_shows");
    with_window_task(|parent, _| async move {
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
        native::panel_cancel()?;
        match answered.await? {
            None => Ok(()),
            Some(chosen) => Err(format!("the cancelled panel answered {chosen:?}")),
        }
    })
}

// The framework shows a panel in a step of the main thread and waits for its answer on the thread of the page call or the endpoint
// request that asked for it, while the main thread runs the event loop of GPUI. The main thread cannot wait for an answer that
// arrives only after it returned to that loop, so a panel that the main thread asks for is refused with an error.
// contract: gpuikit.platform.linux-panel-keeps-the-event-loop-running
pub fn a_panel_answers_the_thread_that_waits_and_refuses_the_main_thread() -> Result<(), String> {
    use soksak_host_gpuikit::platform::{PanelAnswer, linux};
    use soksak_host_gpuikit::service;

    let _watch =
        end_after_limit("a_panel_answers_the_thread_that_waits_and_refuses_the_main_thread");
    with_window_task(|parent, _| async move {
        let shown = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let shown_on_main = std::sync::Arc::clone(&shown);
        match service::answer_later("a panel", move |_: PanelAnswer| {
            shown_on_main.store(true, std::sync::atomic::Ordering::SeqCst);
        }) {
            Err(error) if error.contains("the main thread cannot wait for it") => {}
            other => {
                return Err(format!(
                    "a panel of the main thread answered {:?}, expected the refusal",
                    other.map(|_| ())
                ));
            }
        }
        if shown.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("the refused panel of the main thread showed".to_string());
        }
        let held = tempfile::tempdir().map_err(|error| format!("temporary folder: {error}"))?;
        let folder = held
            .path()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        native::panel_answer(&folder, true)?;
        let (answer, answered) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let chosen = service::answer_later("a panel", move |give: PanelAnswer| {
                linux::choose_folder(&parent, "Open Project", give);
            });
            // default: the task of the test awaits the answer until it ends.
            let _ = answer.send(chosen);
        });
        // The thread receives the answer of the service, which holds the answer of the panel.
        let chosen = answered
            .await
            .map_err(|_| "the waiting thread ended without an answer".to_string())???;
        if chosen.as_deref() != Some(folder.as_path()) {
            return Err(format!(
                "the waiting thread received {chosen:?}, expected {folder:?}"
            ));
        }
        Ok(())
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
    with_window_task(|parent, _| async move {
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
            Box::new(move |event: &WindowEvent| {
                // default: the task of the test reads the events until it ends.
                let _ = sender.unbounded_send(*event);
            }),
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
    with_window_task(move |parent, _| async move {
        let id = parent.id();
        let (sender, mut events) = futures::channel::mpsc::unbounded();
        foreign_top::observe(
            id,
            Box::new(move |event: &WindowEvent| {
                // default: the receivers read the events until the test ends.
                let _ = sender.unbounded_send(*event);
                let _ = all_sender.unbounded_send(*event);
            }),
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

// A task of GPUI ends a window outside a dispatch of the GLib main context, and the end of the window queues the close of its
// composition window on the main-thread queue of the shared native library, which attaches a source to that context. The task here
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
    let answered = with_window_task(|parent, _| async move {
        let id = parent.id();
        let (sender, mut events) = futures::channel::mpsc::unbounded();
        foreign_top::observe(
            id,
            Box::new(move |event: &WindowEvent| {
                // default: the task of the test reads the events until it ends.
                let _ = sender.unbounded_send(*event);
            }),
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

// GPUI destroys its X window when it removes a window, and the X server destroys the X window of the composition window with it,
// behind GDK. The adapter closes the composition window first, through GTK, so GDK destroys the windows of its widgets itself,
// and the close of the GPUI window that follows ends no process with an X error and makes GDK and GTK warn nothing.
// contract: gpuikit.platform.linux-window-close-ends-the-composition-window-first
pub fn the_close_of_a_gpui_window_closes_its_composition_window_first_and_warns_nothing()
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
            linux::composition_window(&parent, Box::new(|_| {}))?;
            Ok::<_, String>(parent.id())
        });
        let id = match built {
            Ok(Ok(built)) => built,
            Ok(Err(error)) => return fail(&answer, cx, error),
            Err(error) => return fail(&answer, cx, format!("window update: {error}")),
        };
        // A connection of the test hears the DestroyNotify of the X window of GPUI, after which the X server has destroyed its
        // child windows too.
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
        let gpui_closes = linux::end_window(id, remove);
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
                native::toolkit_events_read()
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
    let started = std::time::Instant::now();
    while opened.get() == 0 {
        if started.elapsed() > LIMIT {
            return Err(format!(
                "the new window action did not run within {LIMIT:?}"
            ));
        }
        native::main_context_iterate(true)?;
    }
    let identifier = soksak_sok::identity::identity();
    let path = format!("/{}", identifier.replace('.', "/").replace('-', "_"));
    native::application_open(identifier, &path, LINK, LIMIT)?;
    while !native::application_open_reply()? {
        native::main_context_iterate(true)?;
    }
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
// height that GTK gives the bar. An item of the host in the bar runs its call when it is chosen and when the composition window
// receives its key. The close of the GPUI window destroys the composition window before GPUI destroys its X window.
// contract: gpuikit.platform.linux-composition-window-holds-the-menu-bar
pub fn a_window_without_a_main_page_holds_the_menu_bar_above_its_composition() -> Result<(), String>
{
    use soksak_host::menu::{Menu, MenuItem};
    use soksak_host_gpuikit::platform::linux;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    unsafe extern "C" {
        fn sp_composition_window_is(window: *mut std::ffi::c_void) -> bool;
    }
    let chosen = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = Rc::clone(&chosen);
    let _watch =
        end_after_limit("a_window_without_a_main_page_holds_the_menu_bar_above_its_composition");
    let watched = Rc::new(Cell::new(None::<&'static Cell<*mut std::ffi::c_void>>));
    let ended = Rc::clone(&watched);
    with_window_task(move |parent, executor| async move {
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
            move |id| sink.borrow_mut().push(id.to_string()),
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
        watched.set(Some(native::object_watch(created)?));
        let step = std::time::Duration::from_millis(10);
        let mut waited = std::time::Duration::ZERO;
        while inset.get().is_none_or(|top| top < 1.0) && waited < LIMIT {
            executor.timer(step).await;
            waited += step;
        }
        let (children, bar_y, bar_height) = native::composition_menu_bar(created)?;
        if children != 2 {
            return Err(format!(
                "the box holds {children} children, not the bar and the composition"
            ));
        }
        match inset.get() {
            Some(top) if bar_height > 1 && top == f64::from(bar_y + bar_height) => {}
            top => {
                return Err(format!(
                    "the root of the workbench starts at {top:?}, not below the menu bar at {:?}",
                    (bar_y, bar_height)
                ));
            }
        }
        native::composition_menu_item_activate(created)?;
        if !native::window_accelerator(created, "<Control>comma")? {
            return Err(
                "the composition window has no accelerator for control and comma".to_string(),
            );
        }
        let ids = chosen.borrow().clone();
        if ids != ["core.settings.open", "core.settings.open"] {
            return Err(format!(
                "the menu ran {ids:?}, expected the settings item twice"
            ));
        }
        Ok(())
    })?;
    match ended.get() {
        Some(slot) if slot.get().is_null() => Ok(()),
        Some(_) => Err("the composition window outlives the end of its GPUI window".to_string()),
        None => Err("the test watched no composition window".to_string()),
    }
}

/// The root view of a GPUI window that holds the focus of the window, as a field of the workbench holds it, and sends the key of
/// each key down that it receives.
struct Field {
    focus: gpui::FocusHandle,
    typed: futures::channel::mpsc::UnboundedSender<String>,
}

impl gpui::Render for Field {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{InteractiveElement as _, Styled as _};

        let typed = self.typed.clone();
        gpui::div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(move |event: &gpui::KeyDownEvent, _, _| {
                // default: the test ended and reads no more keys.
                let _ = typed.unbounded_send(event.keystroke.key.clone());
            })
    }
}

// A key typed while the pointer lies over a view goes to the focused element of the workbench: GPUI keeps the X input focus on
// the focus proxy of its window while the composition window has no focus widget, and the X server gives a key to the focus window
// alone when the window under the pointer lies outside it. The view is a child window of another client inside the GPUI window,
// as the X window of a web view lies there, and receives no key.
// contract: gpuikit.platform.linux-keys-over-a-view-go-to-the-workbench
pub fn a_key_typed_over_a_view_goes_to_the_focused_field_of_the_workbench() -> Result<(), String> {
    use soksak_host::framework::WindowEvent;
    use soksak_host_gpuikit::platform::linux::{self, foreign_top};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;

    /// The keysym of the letter a.
    const KEYSYM_A: u32 = 0x61;

    let _watch =
        end_after_limit("a_key_typed_over_a_view_goes_to_the_focused_field_of_the_workbench");
    let (typed, mut keys) = futures::channel::mpsc::unbounded::<String>();
    with_view_task(
        move |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            Field { focus, typed }
        },
        move |parent, executor| async move {
            let id = parent.id();
            linux::composition_window(&parent, Box::new(|_| {}))?;
            let (connection, screen) = x11rb::connect(None)
                .map_err(|error| format!("the X display does not answer: {error}"))?;
            let failed = |error: &dyn std::fmt::Display| error.to_string();
            let root = connection.setup().roots[screen].root;
            let view = connection.generate_id().map_err(|e| failed(&e))?;
            connection
                .create_window(
                    x11rb::COPY_DEPTH_FROM_PARENT,
                    view,
                    id,
                    40,
                    80,
                    120,
                    90,
                    0,
                    xproto::WindowClass::INPUT_OUTPUT,
                    x11rb::COPY_FROM_PARENT,
                    &xproto::CreateWindowAux::new()
                        .event_mask(xproto::EventMask::KEY_PRESS | xproto::EventMask::KEY_RELEASE),
                )
                .map_err(|e| failed(&e))?
                .check()
                .map_err(|e| failed(&e))?;
            connection
                .map_window(view)
                .map_err(|e| failed(&e))?
                .check()
                .map_err(|e| failed(&e))?;

            let (sender, mut events) = futures::channel::mpsc::unbounded();
            foreign_top::observe(
                id,
                Box::new(move |event: &WindowEvent| {
                    // default: the task of the test reads the events until it ends.
                    let _ = sender.unbounded_send(*event);
                }),
            )?;
            foreign_top::focus(id)?;
            next_event(&mut events, WindowEvent::Focused(true)).await?;
            // GPUI moves the input focus from its window to the focus proxy after it handled the XI_FocusIn of the window.
            let proxy_atom = connection
                .intern_atom(false, b"_GPUI_FOCUS_PROXY")
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?
                .atom;
            let proxy = connection
                .get_property(false, id, proxy_atom, xproto::AtomEnum::WINDOW, 0, 1)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?
                .value32()
                .and_then(|mut values| values.next())
                .ok_or_else(|| format!("_GPUI_FOCUS_PROXY of the window {id} names no window"))?;
            let step = std::time::Duration::from_millis(10);
            let mut waited = std::time::Duration::ZERO;
            loop {
                let focus = connection
                    .get_input_focus()
                    .map_err(|e| failed(&e))?
                    .reply()
                    .map_err(|e| failed(&e))?
                    .focus;
                if focus == proxy {
                    break;
                }
                if waited >= LIMIT {
                    return Err(format!(
                        "the input focus is {focus}, not the focus proxy {proxy} of the GPUI window {id}"
                    ));
                }
                executor.timer(step).await;
                waited += step;
            }

            let setup = connection.setup();
            let (first, last) = (setup.min_keycode, setup.max_keycode);
            let mapping = connection
                .get_keyboard_mapping(first, last - first + 1)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?;
            let per = usize::from(mapping.keysyms_per_keycode);
            let code = mapping
                .keysyms
                .chunks(per)
                .position(|keysyms| keysyms.first() == Some(&KEYSYM_A))
                .and_then(|index| u8::try_from(index).ok())
                .map(|index| first + index)
                .ok_or("the keyboard has no key of the letter a")?;
            let center = connection
                .translate_coordinates(view, root, 60, 45)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?;
            for (kind, detail) in [
                (xproto::MOTION_NOTIFY_EVENT, 0),
                (xproto::KEY_PRESS_EVENT, code),
                (xproto::KEY_RELEASE_EVENT, code),
            ] {
                connection
                    .xtest_fake_input(
                        kind,
                        detail,
                        x11rb::CURRENT_TIME,
                        root,
                        center.dst_x,
                        center.dst_y,
                        0,
                    )
                    .map_err(|e| failed(&e))?
                    .check()
                    .map_err(|e| failed(&e))?;
            }
            let pointer = connection
                .query_pointer(id)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?;
            if pointer.child != view {
                return Err(format!(
                    "the pointer lies over the child {} of the GPUI window, not over the view {view}",
                    pointer.child
                ));
            }
            let key = futures::StreamExt::next(&mut keys)
                .await
                .ok_or("the field ended before it received a key")?;
            if key != "a" {
                return Err(format!("the field received the key {key:?}, not a"));
            }
            // The check above made a round trip after the keys, so the connection holds each key that the X server gave the view.
            while let Some(event) = connection.poll_for_event().map_err(|e| failed(&e))? {
                if let x11rb::protocol::Event::KeyPress(press) = event {
                    return Err(format!(
                        "the view received the key {} that the field received",
                        press.detail
                    ));
                }
            }
            // The focus returns to the root, so no window of a later test receives the keys of this focus.
            connection
                .set_input_focus(
                    xproto::InputFocus::POINTER_ROOT,
                    x11rb::NONE,
                    x11rb::CURRENT_TIME,
                )
                .map_err(|e| failed(&e))?
                .check()
                .map_err(|e| failed(&e))?;
            Ok(())
        },
    )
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

/// The root view of a GPUI window without a main page: its root takes the drops of files as the root of the adapter takes them
/// (`file_drop::take_drops`) and sends the text of each, inside an element that sends the paths of each drop that the root did not
/// take.
struct Dropping {
    texts: futures::channel::mpsc::UnboundedSender<String>,
    untaken: futures::channel::mpsc::UnboundedSender<Vec<std::path::PathBuf>>,
}

impl gpui::Render for Dropping {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{InteractiveElement as _, ParentElement as _, Styled as _};

        let texts = self.texts.clone();
        let untaken = self.untaken.clone();
        let root = soksak_host_gpuikit::file_drop::take_drops(
            gpui::div().size_full(),
            std::rc::Rc::new(move |text| {
                // default: the test ended and reads no more drops.
                let _ = texts.unbounded_send(text);
            }),
        );
        gpui::div()
            .size_full()
            .on_drop(move |paths: &gpui::ExternalPaths, _, _| {
                // default: the test ended and reads no more drops.
                let _ = untaken.unbounded_send(paths.paths().to_vec());
            })
            .child(root)
    }
}

// A file manager drags files with GTK, which finds the top-level window under the pointer and speaks XDND to it. A window manager
// marks the window of a client with WM_STATE, and Xvfb runs none, so GTK takes the child of the root window under the pointer, the
// GPUI window, which GPUI marks XdndAware. The composition window lies inside the GPUI window, and a web view in it is a drag
// destination of GTK, yet the drop reaches GPUI and not GTK: GTK sends each XDND message to the GPUI window, whose client alone
// receives it. GPUI delivers the drop to the elements under the pointer, and the root of a window without a main page gives the
// workbench the text of the file drop view with the URL of each file and the drop point in window points.
// contract: gpuikit.platform.linux-file-drop-reaches-the-workbench
pub fn a_file_dragged_from_another_application_reaches_the_root_of_the_window() -> Result<(), String>
{
    use soksak_host_gpuikit::platform::linux;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{self, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;

    /// The side of the drag source in pixels.
    const SOURCE: i32 = 100;

    let _watch =
        end_after_limit("a_file_dragged_from_another_application_reaches_the_root_of_the_window");
    let folder = tempfile::tempdir().map_err(|error| format!("test folder: {error}"))?;
    let base = folder
        .path()
        .canonicalize()
        .map_err(|error| format!("test folder: {error}"))?;
    let file = base.join("a b.txt");
    std::fs::write(&file, b"").map_err(|error| format!("test file: {error}"))?;
    let inner = base.join("inner");
    std::fs::create_dir(&inner).map_err(|error| format!("test folder: {error}"))?;
    let address = |path: &std::path::Path, folder: bool| {
        if folder {
            url::Url::from_directory_path(path)
        } else {
            url::Url::from_file_path(path)
        }
        .map(|url| url.to_string())
        .map_err(|()| format!("{} is no absolute path", path.display()))
    };
    let urls = vec![address(&file, false)?, address(&inner, true)?];
    let (texts, mut dropped) = futures::channel::mpsc::unbounded::<String>();
    let (untaken, mut passed) = futures::channel::mpsc::unbounded::<Vec<std::path::PathBuf>>();
    with_view_task(
        move |_, _| Dropping { texts, untaken },
        move |parent, executor| async move {
            let id = parent.id();
            let composition = linux::composition_window(&parent, Box::new(|_| {}))?;
            let (connection, screen) = x11rb::connect(None)
                .map_err(|error| format!("the X display does not answer: {error}"))?;
            let failed = |error: &dyn std::fmt::Display| error.to_string();
            let root = connection.setup().roots[screen].root;
            let (screen_width, screen_height) = (
                i32::from(connection.setup().roots[screen].width_in_pixels),
                i32::from(connection.setup().roots[screen].height_in_pixels),
            );
            let geometry = connection
                .get_geometry(id)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?;
            let (width, height) = (i32::from(geometry.width), i32::from(geometry.height));
            let origin = connection
                .translate_coordinates(id, root, 0, 0)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?;
            let (left, top) = (i32::from(origin.dst_x), i32::from(origin.dst_y));
            native::composition_webview(
                composition,
                0.0,
                0.0,
                f64::from(width),
                f64::from(height),
            )?;
            let (target_x, target_y) = (width / 2, height / 2);
            let target = (left + target_x, top + target_y);
            // The source lies beside the GPUI window, where no part of the window covers it. GPUI clips its default window size to
            // the screen, so on a screen that the window fills the source lies over the top-left corner of the window that the
            // screen shows; the source is mapped after the window, so it stands above it, and the target lies outside it.
            let (source_x, source_y) = [
                (left - SOURCE - 10, top),
                (left, top - SOURCE - 10),
                (left + width + 10, top),
                (left, top + height + 10),
                (left.max(0), top.max(0)),
            ]
            .into_iter()
            .find(|&(x, y)| {
                x >= 0
                    && y >= 0
                    && x + SOURCE <= screen_width
                    && y + SOURCE <= screen_height
                    && !((x..x + SOURCE).contains(&target.0) && (y..y + SOURCE).contains(&target.1))
            })
            .ok_or("the screen has no room for the drag source outside the target of the drop")?;
            let source =
                native::file_drag_source(source_x, source_y, SOURCE, SOURCE, &urls.join("\n"))?;
            let step = std::time::Duration::from_millis(20);
            let input = |kind: u8, detail: u8, x: i32, y: i32| -> Result<(), String> {
                let point = |value: i32| i16::try_from(value).map_err(|e| failed(&e));
                connection
                    .xtest_fake_input(
                        kind,
                        detail,
                        x11rb::CURRENT_TIME,
                        root,
                        point(x)?,
                        point(y)?,
                        0,
                    )
                    .map_err(|e| failed(&e))?
                    .check()
                    .map_err(|e| failed(&e))
            };
            let start = (source_x + SOURCE / 2, source_y + SOURCE / 2);
            // Before the drag the pointer at the target lies over the composition window: during the drag it lies over the drag icon
            // of GTK, a top-level window that follows the pointer, which the X server names instead.
            input(xproto::MOTION_NOTIFY_EVENT, 0, target.0, target.1)?;
            executor.timer(step * 5).await;
            let pointer = connection
                .query_pointer(id)
                .map_err(|e| failed(&e))?
                .reply()
                .map_err(|e| failed(&e))?;
            if pointer.child == x11rb::NONE {
                return Err(format!(
                    "the pointer lies over the GPUI window {id} itself, not over its composition window"
                ));
            }
            input(xproto::MOTION_NOTIFY_EVENT, 0, start.0, start.1)?;
            executor.timer(step).await;
            input(xproto::BUTTON_PRESS_EVENT, 1, start.0, start.1)?;
            executor.timer(step).await;
            // The pointer moves to the target in steps, as a person drags, so GTK starts the drag past its threshold and sends XDND
            // positions over the GPUI window.
            let steps = 20;
            for index in 1..=steps {
                input(
                    xproto::MOTION_NOTIFY_EVENT,
                    0,
                    start.0 + (target.0 - start.0) * index / steps,
                    start.1 + (target.1 - start.1) * index / steps,
                )?;
                executor.timer(step).await;
            }
            for offset in [1, 0, 1, 0] {
                input(xproto::MOTION_NOTIFY_EVENT, 0, target.0 + offset, target.1)?;
                executor.timer(step * 5).await;
            }
            input(xproto::BUTTON_RELEASE_EVENT, 1, target.0, target.1)?;
            let mut waited = std::time::Duration::ZERO;
            let text = loop {
                if let Ok(text) = dropped.try_recv() {
                    break Some(text);
                }
                let (ended, _) = native::file_drag_report()?;
                if waited >= LIMIT / 2 || (ended && waited >= step * 25) {
                    break None;
                }
                executor.timer(step).await;
                waited += step;
            };
            let (motions, drops) = native::composition_drags()?;
            let (ended, drag_failed) = native::file_drag_report()?;
            let passed = passed.try_recv().ok();
            native::file_drag_close()?;
            let measured = format!(
                "the GTK web view under the pointer received {motions} drag motions and {drops} drops, the element around the \
                 root received {passed:?}, the drag of the source {source} ended: {ended}, failed: {drag_failed}"
            );
            let Some(text) = text else {
                return Err(format!(
                    "the root of the window gave no text of the drop; {measured}"
                ));
            };
            let drop: serde_json::Value = serde_json::from_str(&text)
                .map_err(|error| format!("the text {text} is no JSON: {error}"))?;
            let expected = serde_json::json!({
                "urls": urls,
                "x": f64::from(target_x),
                "y": f64::from(target_y),
            });
            if drop != expected || motions != 0 || drops != 0 || !ended || drag_failed {
                return Err(format!("the root gave {text}, not {expected}; {measured}"));
            }
            Ok(())
        },
    )?;
    native::end()
}
