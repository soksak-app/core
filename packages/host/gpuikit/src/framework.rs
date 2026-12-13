//! The GPUI application as the Framework port of the language host library.

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, AppContext as _};
use gpui_kit as gpui;
use soksak_host::framework::{self as port, AppHandle, BlockingTask, WindowOptions};

use crate::frontend::{self, Frontend, Record};
use crate::service;

/// The GPUI application of the adapter, which `run` holds.
static APPLICATION: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

/// Binds the application that the Framework reaches.
pub(crate) fn bind(app: &AppHandle) {
    // A second binding of the process keeps the application of the first, which is the only application.
    APPLICATION.get_or_init(|| app.clone());
}

/// The application of the adapter.
pub(crate) fn application() -> AppHandle {
    APPLICATION
        .get()
        .expect("run binds the application before the host calls the framework")
        .clone()
}

/// The item of the dock menu of GPUI, which opens a new window. The dock menu of GPUI is the Dock menu of macOS
/// (`platform/darwin/darwin.rs`).
#[derive(Clone, Debug, PartialEq, Eq, gpui::Action)]
pub(crate) struct DockNewWindow;

// The new window item of the dock menu of GPUI, which install_dock holds on the main thread that the
// dock menu of GPUI runs its items on.
thread_local! {
    pub(crate) static DOCK_NEW_WINDOW: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
}

/// The GPUI application as the Framework port.
pub struct Framework;

impl port::Framework for Framework {
    fn application_name(&self) -> &'static str {
        "gpuikit"
    }

    fn display_name(&self) -> &'static str {
        "GPUI"
    }

    /// A window of the adapter shows the workbench in a main web view only where the platform has no window composition without
    /// one yet; elsewhere GPUI draws the workbench of the application (docs/spec/hosts.md#gpui-framework).
    fn main_page(&self) -> bool {
        crate::platform::current().main_page().is_some()
    }

    /// On the main thread the task runs before post returns, because the library waits there for the result of the
    /// task that it posts; another thread queues it for the main thread.
    fn post(&self, task: Box<dyn FnOnce() + Send>) -> port::Result<()> {
        if service::is_main_thread() {
            task();
            return Ok(());
        }
        service::post_step(task).map_err(port::Error::from)
    }

    fn spawn_blocking(&self, task: port::BlockingBody) -> BlockingTask {
        crate::blocking(task)
    }

    /// Asks the host for the exit, as the event loop of Tauri asks it for `exit(0)`: the host keeps the application running while
    /// a ready window answers its close request or the quit stop of the sidecars runs, and asks for the quit again after them
    /// (docs/spec/hosts.md#process-lifecycle). An exit that the host accepts ends the host with its exit event, which stops the
    /// sidecars and the endpoint and flushes the event log, and then the web views of every window close and the platform ends what
    /// they held, such as the browser processes of WebView2 on Windows, before GPUI ends the application. The request runs outside an update
    /// of the application, because the close requests of the host update the application.
    fn quit(&self) {
        // default: a quit that the service can no longer reach ends nothing, because the application already ended.
        let _ = service::post_step(Box::new(|| {
            let app = application();
            let api = soksak_host::ExitRequestApi::default();
            soksak_host::run_event(
                &app,
                soksak_host::RunEvent::ExitRequested {
                    code: Some(0),
                    api: api.clone(),
                },
            );
            if api.prevented() {
                return;
            }
            soksak_host::run_event(&app, soksak_host::RunEvent::Exit);
            crate::frontend::end_all();
            crate::platform::current().end_application();
            // default: the application ended already when the service can no longer reach it.
            let _ = service::post(Box::new(|cx: &mut App| cx.quit()));
        }));
    }

    /// The user configuration directory of the system, which `dirs` reads as the path API of Tauri does.
    fn config_dir(&self) -> port::Result<PathBuf> {
        dirs::config_dir().ok_or_else(|| {
            port::Error::from("the system names no configuration directory of the user")
        })
    }

    /// The user data directory of the system, which `dirs` reads as the path API of Tauri does.
    fn data_dir(&self) -> port::Result<PathBuf> {
        dirs::data_dir()
            .ok_or_else(|| port::Error::from("the system names no data directory of the user"))
    }

    fn home_dir(&self) -> port::Result<PathBuf> {
        dirs::home_dir()
            .ok_or_else(|| port::Error::from("the system names no home directory of the user"))
    }

    fn choose_folder(&self, window: &port::Window, title: &str) -> port::Result<Option<PathBuf>> {
        let parent = crate::frontend::record(window.label())
            .ok_or_else(|| port::Error::from(format!("window {} is not open", window.label())))?
            .window_handle() as usize;
        let title = title.to_string();
        panel(move |answer| {
            crate::platform::current().choose_folder(parent as *mut c_void, &title, answer);
        })
    }

    fn save_file(
        &self,
        window: &port::Window,
        name: &str,
        directory: Option<&std::path::Path>,
    ) -> port::Result<Option<PathBuf>> {
        let parent = crate::frontend::record(window.label())
            .ok_or_else(|| port::Error::from(format!("window {} is not open", window.label())))?
            .window_handle() as usize;
        let name = name.to_string();
        let directory = directory.map(std::path::Path::to_path_buf);
        panel(move |answer| {
            crate::platform::current().save_file(parent as *mut c_void, &name, directory, answer);
        })
    }

    fn set_menu(&self, menus: Vec<soksak_host::menu::Menu>) -> port::Result<()> {
        let app = application();
        service::on_main(move || crate::platform::current().set_menu(&app, menus))
            .map_err(port::Error::from)?
            .map_err(port::Error::from)
    }

    fn install_dock(
        &self,
        new_window_title: &str,
        new_window: Box<dyn Fn()>,
        open_link: Box<dyn Fn(String)>,
    ) -> port::Result<()> {
        crate::platform::current()
            .install_dock(new_window_title, new_window, open_link)
            .map_err(port::Error::from)
    }

    fn new_window(&self, options: WindowOptions) -> port::Result<Arc<dyn port::Frontend>> {
        soksak_host::platform::current()?;
        let app = application();
        service::update(move |cx| open_window(&app, options, cx)).map_err(port::Error::from)?
    }

    fn windows(&self) -> Vec<Arc<dyn port::Frontend>> {
        let labels = frontend::labels();
        labels
            .iter()
            .filter_map(|label| frontend::record(label))
            .map(|record| Arc::new(Frontend::new(record)) as Arc<dyn port::Frontend>)
            .collect()
    }

    fn get_webview(&self, label: &str) -> Option<(Arc<dyn port::Frontend>, String)> {
        for window in frontend::labels() {
            if let Some(record) = frontend::record(&window)
                && record
                    .webview_labels()
                    .iter()
                    .any(|webview| webview == label)
            {
                return Some((Arc::new(Frontend::new(record)), label.to_string()));
            }
        }
        None
    }
}

/// Shows a panel through show on the main thread and waits on the calling thread for its answer. The panel answers when the
/// person closes it, and the main thread runs the event loop of GPUI meanwhile, so a panel of the main thread is refused.
fn panel(
    show: impl FnOnce(crate::platform::PanelAnswer) + Send + 'static,
) -> port::Result<Option<PathBuf>> {
    service::answer_later("a panel", show)
        .map_err(port::Error::from)?
        .map_err(port::Error::from)
}

/// Creates the main window of the application on the main thread of the launch, before the setup of the library
/// registers it. A failure ends the process with its error.
pub(crate) fn create_main_window(
    app: &AppHandle,
    cx: &mut App,
) -> Result<Arc<dyn port::Frontend>, String> {
    open_window(app, main_window_options(), cx).map_err(|error| error.to_string())
}

/// The options of the main window at its creation. The window is hidden until setup applies the background of the stored theme
/// (docs/spec/host-contract.md#contract-cases), so the creation sets no colour.
fn main_window_options() -> WindowOptions {
    WindowOptions {
        label: "main".into(),
        url: String::new(),
        title: "soksak / GPUI".into(),
        width: 1200.0,
        height: 760.0,
        background: None,
    }
}

/// Opens one window of the host: the GPUI window, the main web view of the main page of the system or its window composition with
/// the workbench of the application, and the record of the port.
fn open_window(
    app: &AppHandle,
    options: WindowOptions,
    cx: &mut App,
) -> port::Result<Arc<dyn port::Frontend>> {
    let bounds = gpui::Bounds {
        origin: gpui::Point::new(gpui::px(0.), gpui::px(0.)),
        size: gpui::Size::new(
            gpui::px(options.width as f32),
            gpui::px(options.height as f32),
        ),
    };
    let handle = cx
        .open_window(
            gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(options.title.clone().into()),
                    // The content extends under the title bar and the page draws its first row there, as the
                    // other hosts place their windows (docs/spec/hosts.md#window-buttons).
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                // The window is shown after register has prepared the presentation of the first screen.
                show: false,
                kind: gpui::WindowKind::Normal,
                is_movable: true,
                app_owns_titlebar_drag: false,
                is_resizable: true,
                is_minimizable: true,
                window_background: gpui::WindowBackgroundAppearance::Opaque,
                ..Default::default()
            },
            |_, cx| cx.new(|_| crate::Shell::default()),
        )
        .map_err(|error| port::Error::from(format!("open window: {error}")))?;
    let record = Arc::new(Record::new(options.label.clone()));
    record.set_root(handle);
    record.set_address(&options.url);
    let main_page = crate::platform::current().main_page();
    match main_page {
        Some(page) => open_main_page(page, app, &options, handle, &record, cx)?,
        None => {
            // A new window takes the background of the stored theme at its creation, as a main web view does.
            if let Some(background) = options.background {
                record.set_background(background);
            }
            open_composition(handle, &record, cx)?
        }
    }
    frontend::register(options.label.clone(), Arc::clone(&record));
    if main_page.is_none() {
        build_workbench(app, &record, cx)?;
    }
    handle
        .update(cx, |_shell, window, cx| {
            crate::platform::current().watch_window(record.window_handle(), window, cx);
            window.on_window_should_close(cx, {
                let record = Arc::clone(&record);
                let app = app.clone();
                move |window, cx| {
                    if record.closing_kept() {
                        return false;
                    }
                    if main_page.is_none() {
                        let port_window =
                            app.window_of(Arc::new(Frontend::new(Arc::clone(&record))));
                        match crate::workbench::current() {
                            Ok(workbench) => workbench.close(&port_window, window, cx),
                            Err(error) => {
                                soksak_host::application_log::log_error("window close", error)
                            }
                        }
                    }
                    let label = record.label().to_string();
                    let ended = label.clone();
                    let remove = Box::new(move || {
                        let removed = service::post(Box::new(move |cx: &mut App| {
                            frontend::end(&ended);
                            // default: a window that already ended needs no removal.
                            let _ = handle.update(cx, |_, window, _| window.remove_window());
                        }));
                        if let Err(error) = removed {
                            soksak_host::application_log::log_error("window close", error);
                        }
                    });
                    // A platform that closes the window at once ends it here; another ends it in its removal.
                    let closes =
                        crate::platform::current().end_window(record.window_handle(), remove);
                    if closes {
                        frontend::end(&label);
                    }
                    closes
                }
            });
        })
        .map_err(|_| port::Error::from("the window ended before it opened"))?;
    Ok(Arc::new(Frontend::new(record)))
}

/// Creates the main web view of page in the GPUI window handle at the address of options and fills record with it, its native
/// window and the window of the main web view.
fn open_main_page(
    page: &'static dyn crate::platform::MainPage,
    app: &AppHandle,
    options: &WindowOptions,
    handle: gpui::WindowHandle<crate::Shell>,
    record: &Record,
    cx: &mut App,
) -> port::Result<()> {
    let created = handle
        .update(cx, |_shell, window, _cx| {
            let platform = crate::platform::current();
            let view = page.main_webview(
                window,
                app.clone(),
                &options.label,
                &options.url,
                options.background,
            );
            let window = platform.native_window(window);
            let host_window = view
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|view| page.platform_webview(*view))
                .map(|view| view.window);
            (view, window, host_window)
        })
        .map_err(|_| port::Error::from("the window ended before it opened"))?;
    let (view, window, host_window) = created;
    let view = view.map_err(|error| {
        soksak_host::application_log::log_error("new window", error.clone());
        port::Error::from("the main web view of the window could not be created")
    })?;
    let window = window.map_err(|error| {
        soksak_host::application_log::log_error("new window", error.clone());
        port::Error::from("the native window of the window could not be read")
    })?;
    let host_window = host_window.map_err(|error| {
        soksak_host::application_log::log_error("new window", error.clone());
        port::Error::from("the window of the main web view could not be read")
    })?;
    record.set_window(window);
    record.set_host_window(host_window);
    record.add_webview(options.label.clone(), view);
    Ok(())
}

/// Creates the window composition of the GPUI window handle and fills record with its native window and the window of the
/// composition. The root of the window takes the height of the menu bar above the composition as its top inset.
fn open_composition(
    handle: gpui::WindowHandle<crate::Shell>,
    record: &Arc<Record>,
    cx: &mut App,
) -> port::Result<()> {
    let inset = Box::new(move |top: f64| {
        let placed = service::post(Box::new(move |cx: &mut App| {
            // default: a window that ended has no root to place.
            let _ = handle.update(cx, |shell, _, cx| {
                if shell.top != top as f32 {
                    shell.top = top as f32;
                    cx.notify();
                }
            });
        }));
        if let Err(error) = placed {
            soksak_host::application_log::log_error("composition window", error);
        }
    });
    let frames = record.frames();
    let created = handle
        .update(cx, |shell, window, _cx| {
            // The root draws the background of the window, which has no web view to colour (docs/spec/hosts.md#gpui-framework).
            shell.background = Some(record.background());
            // The root counts each frame of the workbench of the window (crate::frames).
            shell.painted = Some(std::rc::Rc::new(std::cell::RefCell::new(
                crate::frames::Painted::new(frames),
            )));
            // The window has no file drop view, so its root gives the workbench each drop of files that no element of the workbench
            // takes (crate::file_drop).
            let dropping = Arc::clone(record);
            shell.dropped = Some(std::rc::Rc::new(move |text: String| {
                let frontend = Frontend::new(Arc::clone(&dropping));
                if let Err(error) = port::Frontend::emit(
                    &frontend,
                    "files-dropped",
                    serde_json::Value::String(text),
                ) {
                    soksak_host::application_log::log_error("files-dropped", error);
                }
            }));
            let platform = crate::platform::current();
            platform
                .native_window(window)
                .and_then(|native| Ok((native, platform.composition_window(window, inset)?)))
        })
        .map_err(|_| port::Error::from("the window ended before it opened"))?;
    let (window, host_window) = created.map_err(|error| {
        soksak_host::application_log::log_error("new window", error.clone());
        port::Error::from("the window composition of the window could not be created")
    })?;
    record.set_window(window);
    record.set_host_window(host_window);
    Ok(())
}

/// Builds the workbench of the window of record and makes its view the content of the root of the window. Call it on the main
/// thread.
pub(crate) fn build_workbench(
    app: &AppHandle,
    record: &Arc<Record>,
    cx: &mut App,
) -> port::Result<()> {
    let workbench = crate::workbench::current().map_err(port::Error::from)?;
    let handle = record
        .root()
        .ok_or_else(|| port::Error::from(format!("window {} has no root", record.label())))?;
    let port_window = app.window_of(Arc::new(Frontend::new(Arc::clone(record))));
    handle
        .update(cx, |shell, window, cx| {
            let view = workbench.build(&port_window, window, cx)?;
            shell.content = Some(view);
            cx.notify();
            Ok(())
        })
        .map_err(|_| port::Error::from("the window ended before its workbench was built"))?
        .map_err(|error: String| port::Error::from(format!("workbench build: {error}")))
}

#[cfg(test)]
mod main_window_tests {
    use super::*;

    // contract: page.start.window-background-from-stored-theme
    #[test]
    fn the_main_window_is_created_without_a_colour() {
        assert!(main_window_options().background.is_none());
    }
}
