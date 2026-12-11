//! The GPUI framework adapter of the Rust language host library: `run`, and the Framework and Frontend of the
//! library port on GPUI (docs/spec/hosts.md).

// The main-thread window test gives the root of its GPUI window the drop of files of a window without a main page; only the test-seam
// feature exposes it.
#[cfg(feature = "test-seam")]
pub mod file_drop;
#[cfg(not(feature = "test-seam"))]
mod file_drop;
mod framework;
// The main-thread window test counts the frames of a GPUI window of its own; only the test-seam feature exposes them.
#[cfg(feature = "test-seam")]
pub mod frames;
#[cfg(not(feature = "test-seam"))]
mod frames;
mod frontend;
mod menu;
#[path = "platform/platform.rs"]
pub mod platform;
// The main-thread window test starts the service and updates the application through it; only the test-seam feature exposes it.
#[cfg(feature = "test-seam")]
pub mod service;
#[cfg(not(feature = "test-seam"))]
mod service;
mod transaction_frames;
mod workbench;

use std::sync::Arc;

pub use framework::Framework;
pub use frontend::Frontend;
use gpui::{App, ParentElement as _, Styled as _};
use gpui_kit as gpui;
pub use menu::{Modifier, menu_key};
use soksak_host::assets::Assets;
use soksak_host::framework::{AppHandle, BlockingBody, BlockingTask};
use soksak_host::{RunEvent, Setup};
pub use workbench::{Workbench, WorkbenchAssets};

/// The application of the adapter.
pub(crate) fn app() -> AppHandle {
    framework::application()
}

/// The staged page files of the application in a folder. A key names a file by its path from the folder, with the leading
/// separator of a page address (`/index.html`) or without it, as the library reads the core files of the bundled frontend
/// (`core-root.json`) and as the asset key of Tauri accepts both.
pub struct StagedFrontend(std::path::PathBuf);

impl StagedFrontend {
    /// The page files that the staging step of the application wrote to folder.
    pub fn new(folder: std::path::PathBuf) -> Self {
        Self(folder)
    }
}

impl Assets for StagedFrontend {
    fn get(&self, key: &str) -> Option<std::borrow::Cow<'_, [u8]>> {
        // default: a key without the leading separator names the same file, as the test the_staged_frontend_reads_a_file_named_without_the_leading_separator in packages/host/gpuikit/tests/host/host_test.rs asserts.
        let relative = key.strip_prefix('/').unwrap_or(key);
        match std::fs::read(self.0.join(relative)) {
            Ok(bytes) => Some(std::borrow::Cow::Owned(bytes)),
            // A missing file is a miss, which ReportingAssets reports for its path (packages/host/rust/src/assets.rs:38-44).
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                soksak_host::application_log::log_error(
                    "page asset",
                    format!("{relative}: {error}"),
                );
                None
            }
        }
    }
}

/// The asynchronous runtime of the library, which run starts once and the blocking tasks of the port use.
static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();

/// Runs a blocking task of the library on the asynchronous runtime of the library.
pub(crate) fn blocking(task: BlockingBody) -> BlockingTask {
    let running = runtime().spawn_blocking(task);
    Box::pin(async move {
        running
            .await
            .map_err(|error| soksak_host::framework::Error::from(format!("blocking task: {error}")))
    })
}

/// The asynchronous runtime of the library, which run started.
pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME
        .get()
        .expect("run starts the asynchronous runtime before the framework blocks work")
}

/// The root view of a GPUI window of the host. A window with a main page holds no content: the main web view of the record covers
/// the window, and GPUI draws the background of the window behind it. A window without a main page holds the view of its workbench
/// below the menu bar of the window, at the top inset at which the composition of the window starts (K2).
#[derive(Default)]
pub(crate) struct Shell {
    /// The view of the workbench of the window, which `Workbench::build` gave.
    pub(crate) content: Option<gpui::AnyView>,
    /// The height of the menu bar of the window above the workbench, in window points.
    pub(crate) top: f32,
    /// The frame state of a window without a main page, whose frames the host counts.
    pub(crate) painted: Option<std::rc::Rc<std::cell::RefCell<frames::Painted>>>,
    /// The receiver of the text of each drop of files that no element of the workbench takes, in a window without a main page,
    /// which has no file drop view (crate::file_drop).
    pub(crate) dropped: Option<std::rc::Rc<dyn Fn(String)>>,
    /// The background of a window without a main page, the `bg1` of the stored theme that the host sets before the window is shown
    /// (docs/spec/host-contract.md#contract-cases), which the root draws behind the workbench from the first frame.
    pub(crate) background: Option<frontend::Background>,
}

/// The colour of GPUI of a colour of the port.
fn gpui_colour(colour: soksak_host::framework::Color) -> gpui::Rgba {
    let soksak_host::framework::Color(red, green, blue, alpha) = colour;
    gpui::Rgba {
        r: f32::from(red) / 255.,
        g: f32::from(green) / 255.,
        b: f32::from(blue) / 255.,
        a: f32::from(alpha) / 255.,
    }
}

impl gpui::Render for Shell {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        if let Some(painted) = &self.painted {
            frames::frame_drawn(painted, window, cx);
        }
        let background = self
            .background
            .as_ref()
            .and_then(|background| *frontend::locked(background, "background"));
        let mut root = gpui::div()
            .size_full()
            .pt(gpui::px(self.top))
            .children(self.content.clone());
        if let Some(background) = background {
            root = root.bg(gpui_colour(background));
        }
        match &self.dropped {
            Some(dropped) => file_drop::take_drops(root, std::rc::Rc::clone(dropped)),
            None => root,
        }
    }
}

/// Creates the application and runs it until it exits.
///
/// frontend is the staged workbench page, which the app scheme of the main page of the system serves; the web views of the main
/// page carry the soksak scheme of the start documents and the app scheme of the page files. workbench draws the workbench of
/// each window without a main page.
pub fn run(frontend: Arc<dyn Assets>, workbench: Box<dyn Workbench>) {
    soksak_host::start_process();
    soksak_host::prepare_platform();
    RUNTIME.get_or_init(|| {
        soksak_host::routine::async_runtime().expect(
            "the asynchronous runtime of the library starts before the framework blocks work",
        )
    });
    let app = AppHandle::new(Arc::new(Framework));
    framework::bind(&app);
    soksak_host::manage_start_state(&app);
    let installed_directory = Arc::new(std::sync::OnceLock::new());
    if let Some(page) = platform::current().main_page() {
        page.hold_assets(soksak_host::page_assets(
            Arc::clone(&frontend),
            installed_directory.clone(),
        ));
    }
    let startup_app = app.clone();
    let application = match platform::current().application(workbench.assets()) {
        Ok(application) => application,
        Err(error) => {
            soksak_host::application_log::log_error("application", &error);
            std::process::exit(1);
        }
    };
    application.run(move |cx: &mut App| {
        // The primitives of gpui-base take their theme, their global state and their key bindings here, the copy key of a text
        // selection among them (docs/spec/hosts.md#gpuikit-component-set).
        gpui_kit::init(cx);
        // The reduced motion of the platform, which App::reduce_motion holds for the workbench without a page
        // ([diagnostic builds](../../../../docs/spec/endpoint.md#diagnostic-builds)).
        gpui_kit::base::apply_system_reduce_motion(cx);
        workbench::set(workbench);
        service::start(cx);
        report_setup(soksak_host::startup::exit_on_failure(
            "main context",
            platform::current()
                .start_main_context(cx)
                .map_err(Box::<dyn std::error::Error>::from),
        ));
        report_setup(soksak_host::startup::exit_on_failure(
            "layout transactions",
            transaction_frames::observe().map_err(Box::<dyn std::error::Error>::from),
        ));
        // GPUI runs an action inside an update of the application, and the new window updates the application itself, so
        // the item runs in a task of the event loop after that update.
        cx.on_action::<crate::framework::DockNewWindow>(|_action, cx| {
            cx.spawn(async move |_cx| {
                crate::framework::DOCK_NEW_WINDOW.with(|item| {
                    if let Some(new_window) = item.borrow().as_ref() {
                        new_window();
                    }
                });
            })
            .detach();
        });
        // A platform that cannot provide these steps ends with status 1 before it opens a window.
        report_setup(soksak_host::startup::exit_on_failure(
            "local endpoint",
            soksak_host::start_endpoint(&startup_app),
        ));
        // The main window of the configuration comes from the framework: the application of GPUI has no
        // configuration that declares it, so the adapter creates it before the setup of the library.
        report_setup(soksak_host::startup::exit_on_failure(
            "main window",
            framework::create_main_window(&startup_app, cx)
                .map(|_| ())
                .map_err(Box::<dyn std::error::Error>::from),
        ));
        report_setup(soksak_host::startup::exit_on_failure(
            "setup",
            soksak_host::setup(
                &startup_app,
                Setup {
                    frontend,
                    installed_directory,
                    // On macOS the URL handler that the platform gives the GPUI application receives the link that
                    // launched the application and every link that arrives while it runs; on Linux the installation of the
                    // Dock menu in the setup receives them (docs/spec/hosts.md#linux-deep-links).
                    deep_links: Box::new(|_host| {}),
                },
            ),
        ));
        soksak_host::run_event(&startup_app, RunEvent::Ready);
        platform::current().wake_main_context();
    });
}

/// Receives the setup result of a step after exit_on_failure returned it. exit_on_failure ends the process on a failure, so only
/// a returned failure reaches this function.
fn report_setup(result: Result<(), Box<dyn std::error::Error>>) {
    if let Err(error) = result {
        soksak_host::application_log::log_error("startup", error);
    }
}

#[cfg(test)]
#[path = "../tests/host/host_test.rs"]
mod host_test;
