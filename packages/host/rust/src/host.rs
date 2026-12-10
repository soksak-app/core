//! The Rust language host library that runs the soksak workbench.
//!
//! A framework adapter provides the windows and their web views through the framework port ([`framework`]) and holds
//! `run`. The library provides the project windows, native surfaces, native modals, shapes, the theme, the sidecar channel
//! and the local endpoint. Diagnostic methods are included only by the cargo feature `diagnostics`.
//!
//! At every commit the page declares the area that each surface occupies. The surface synchronization fits the child
//! webviews of the window to those areas. A webview is created for an area that is declared for the first time, an
//! existing webview is moved and resized, and a webview that left the declaration is closed.

// A large json! expression such as the host.window schema exceeds the default recursion limit (128) of the serde_json
// macro.
#![recursion_limit = "256"]

// The support module tests/support/sidecar_recorder.rs names the library as soksak_host, which the unit tests of src include.
#[cfg(test)]
extern crate self as soksak_host;

use std::sync::{Arc, PoisonError};

use framework::{AppHandle, Manager, Webview};

#[cfg(test)]
#[path = "../tests/support/folder.rs"]
mod test_folder;

// The system calls of the tests that the platform interface does not offer; folder.rs and the unit tests name them through this module.
#[cfg(test)]
#[path = "../tests/support/system/platform/platform.rs"]
#[allow(dead_code)]
mod test_system;

// The platform interface under the path that the fixtures shared with the test support crate name it (framework.rs).
#[cfg(test)]
use platform as host_platform;

#[cfg(test)]
#[path = "../tests/support/framework.rs"]
// The fixture is also a module of the test support crate, whose integration tests use the items that these unit tests do not.
#[allow(dead_code)]
mod test_framework;

// The image frames of the platform kind that the image unit tests present (images_test.rs).
#[cfg(test)]
#[path = "../tests/support/platform/image_frame.rs"]
// The fixture is also a module of the test support crate, whose integration tests use the items that these unit tests do not.
#[allow(dead_code)]
mod test_image_frame;

// The recorder of the sidecar unit tests; a test source of this crate names it through this module.
#[cfg(test)]
#[path = "../tests/support/sidecar_recorder.rs"]
mod test_sidecar_recorder;

pub mod app_events;
pub mod app_update;
pub mod application_log;
pub mod arguments;
pub mod assets;
pub mod binding_record;
pub mod bounds;
pub mod buffer_bounds;
pub mod buttons;
pub mod clipboard;
pub mod command_line;
pub mod command_params;
pub mod composition;
pub mod crash_report;
pub mod debug;
pub mod debug_follow;
pub mod deep_link;
#[cfg(feature = "diagnostics")]
pub mod diagnostics;
pub mod dialog;
pub mod documents;
pub mod endpoint;
pub mod endpoint_record;
pub mod event_log;
pub mod file_watches;
pub mod framework;
pub use framework::{Framework, Frontend};
pub mod account_run;
pub mod data_file;
pub mod tab_file;
pub mod appearance;
pub mod event_record;
pub mod event_relay;
pub mod exposure;
pub mod file_place;
pub mod images;
pub mod installed;
pub mod json_write;
pub mod link;
pub mod log_policy;
#[cfg(feature = "diagnostics")]
pub mod log_policy_watch_hook;
pub mod log_query;
pub mod log_retention;
pub mod memory_pressure;
pub mod menu;
pub mod message_body;
pub mod modals;
pub mod notifications;
#[cfg(feature = "diagnostics")]
pub mod object_counts;
pub mod page_process;
pub mod performance;
#[path = "platform/platform.rs"]
pub mod platform;
pub mod plugins;
pub mod presentation_wait;
#[cfg(feature = "diagnostics")]
pub mod process_lock_hook;
pub mod program_run;
pub mod project_activity;
pub mod project_removal;
pub mod projects;
pub mod quit;
#[cfg(feature = "diagnostics")]
pub mod recording;
pub mod responder;
#[path = "routine/routine.rs"]
pub mod routine;
pub mod running_calls;
pub mod secret;
pub mod setup;
pub mod shapes;
pub mod sidecar_grant;
pub mod sidecar_reply;
pub mod sidecar_routes;
pub mod sidecars;
pub mod source_origins;
#[cfg(feature = "diagnostics")]
pub mod stall_dump;
pub mod stall_watch;
pub mod start;
pub mod surface_elements;
pub mod surfaces;
#[cfg(feature = "diagnostics")]
pub mod test_mark;
pub mod top_layer;
pub mod top_layer_page;
pub mod view_lifecycle;
pub mod window_background;
pub mod window_events;
pub mod window_frames;
pub use surfaces::surface_owner_id;
#[cfg(test)]
#[path = "appearance_test.rs"]
mod appearance_test;
pub mod motion;
pub mod role_file;
pub mod role_state;
pub mod roles;
pub mod startup;
pub mod termination;
pub mod theme;
pub mod windows;
#[cfg(test)]
#[path = "windows_front_test.rs"]
mod windows_front_test;
pub mod workspace;

use application_log::{log_error, log_failure};
use sidecars::WindowSidecars;

/// The publisher of the notices of changes of the event log (docs/spec/debug.md#following). It is the value of the host status
/// `host.log`, and the application stops its thread at exit.
pub struct LogNoticeState(pub std::sync::Arc<debug_follow::LogNotices>);

/// The stop of the thread that brings the index of the event files up to date after the writer wrote.
struct LogIndexStop(std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>);

/// The stop of the watch of the main thread, which waits for its running sample (docs/spec/logging.md, stalls).
struct StallWatchStop(std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>);

/// The watch of the plugins folder that counts its folders, which ends with the application (docs/spec/installation.md#plugin-operations-in-the-application).
struct PluginFolderWatch(std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>);

/// The watch of the policy file of the event log, which ends with the application.
struct LogPolicyStop(std::sync::Mutex<Option<log_policy::LogPolicyWatch>>);

/// The application arguments that were read at startup (docs/spec/hosts.md#application-arguments).
static ARGUMENTS: std::sync::OnceLock<command_line::Arguments> = std::sync::OnceLock::new();

/// The application arguments. run sets them before it opens a window.
fn arguments() -> &'static command_line::Arguments {
    ARGUMENTS
        .get()
        .expect("run reads the application arguments before any window opens")
}

/// The deep link of the start: the address of the deep link scheme among the application arguments, which Windows gives
/// when it starts the program of the scheme (docs/spec/hosts.md#application-arguments). The framework adapter that receives
/// the deep links of the system delivers it.
pub fn launch_deep_link() -> Option<&'static str> {
    arguments().deep_link.as_deref()
}

/// Sets the application arguments of a main-thread test of the feature host-test, which runs the host without the process
/// arguments of the application: its configuration directory is config_dir. The arguments are set once per process.
#[cfg(feature = "host-test")]
pub fn set_arguments_for_tests(config_dir: &std::path::Path) {
    // The diagnostic arguments exist only with the feature diagnostics, so each is named under that feature; a struct update
    // would have no field to fill without it.
    let arguments = command_line::Arguments {
        config_dir: Some(config_dir.to_string_lossy().into_owned()),
        deep_link: None,
        #[cfg(feature = "diagnostics")]
        registry_ca: None,
        #[cfg(feature = "diagnostics")]
        system_notifications: None,
    };
    if ARGUMENTS.set(arguments).is_err() {
        panic!("the application arguments of the test process are set once");
    }
}

/// The configuration directory. Without `--config-dir`, it is the identifier directory of this build under the user
/// configuration directory (docs/spec/projects.md#persistence). It creates the directory and returns the canonical
/// path.
pub fn config_directory(app: &AppHandle) -> framework::Result<std::path::PathBuf> {
    let directory = match &arguments().config_dir {
        Some(directory) => std::path::PathBuf::from(directory),
        None => workspace::default_config_directory_in(&app.path().config_dir()?),
    };
    workspace::prepare_config_directory(&directory, |path| {
        platform::current()?.create_private_directories(path)
    })
    .map_err(framework::Error::from)
}

/// The keychain service of the secret settings of the configuration directory of the application
/// (docs/spec/settings.md#secret-settings). A system that names no user configuration directory gives no default
/// directory, so the service is the hashed one.
pub fn secret_service(app: &AppHandle) -> Result<String, String> {
    let directory = config_directory(app).map_err(|error| error.to_string())?;
    // default: a system that names no user configuration directory gives no default directory, so the service is the hashed one.
    let default = app
        .path()
        .config_dir()
        // default: a system without a user config directory has no default directory.
        .ok()
        .map(|base| workspace::default_config_directory_in(&base));
    Ok(secret::service_of(&directory, default.as_deref()))
}

/// Requests the main page of the main application window to run a command. Menu events are handled on the main thread.
/// When there is no main window, the frontmost visible window is the target, and it is an error when there is none.
fn run_menu_command(app: &AppHandle, command: &str) -> Result<(), String> {
    let platform = platform::current()?;
    let main = platform.main_window()?;
    for window in app.windows().into_values() {
        if main != 0 && platform.window_handle(&window)? == main {
            return windows::emit_window(
                &window,
                "menu-command",
                serde_json::json!({ "name": command }),
            )
            .map_err(|e| e.to_string());
        }
    }
    Err("no main window".into())
}

/// Starts the process before the framework runs: the variables of an agent, the panic hook and the application arguments.
pub fn start_process() {
    // The host removes the variables of an agent before it starts any process or thread (docs/spec/cli.md#the-window-of-an-agent).
    remove_agent_variables();
    // The panic hook is the first action of the process after that removal, which cannot panic, so a panic before the writer
    // exists is recorded in the start buffer and stored when the writer opens (docs/spec/hosts.md#process-lifecycle).
    application_log::install_panic_hook();
    // The arguments are read before a window opens. An invalid argument ends with status 2
    // (docs/spec/hosts.md#application-arguments).
    match command_line::parse_arguments(std::env::args().skip(1))
        .and_then(|parsed| command_line::apply_arguments(&parsed).map(|()| parsed))
    {
        Ok(parsed) => {
            ARGUMENTS
                .set(parsed)
                .expect("run reads the application arguments once");
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}

/// Removes SOKSAK_CONFIG_DIR from the environment of the process. An application started from a process of another application
/// inherits it, and a sok that the host starts, such as the sok of an application update, would act on the configuration directory
/// of that application.
fn remove_agent_variables() {
    // SAFETY: start_process runs at the start of main before the panic hook starts the first thread of the process, so no other
    // thread reads or writes the environment during the removal.
    unsafe { std::env::remove_var(soksak_sok::CONFIG_DIR_VARIABLE) };
}

/// The page files of the application: the bundled frontend under the installed plugins, which report a file that neither
/// holds (docs/spec/diagnostics.md). setup decides the configuration folder of the installed plugins.
pub fn page_assets(
    frontend: std::sync::Arc<dyn assets::Assets>,
    installed_directory: std::sync::Arc<std::sync::OnceLock<std::path::PathBuf>>,
) -> assets::ReportingAssets {
    let installed_assets = installed::InstalledAssets {
        frontend,
        config_dir: installed_directory,
        diagnostics: cfg!(feature = "diagnostics"),
    };
    // A page file that neither the application nor an installed plugin holds is an error line (docs/spec/diagnostics.md).
    assets::ReportingAssets::new(
        Box::new(installed_assets),
        Box::new(|path| application_log::log_error("page asset", format!("{path}: not found"))),
    )
}

/// Prepares the platform before a window opens.
pub fn prepare_platform() {
    // The window zoom animation moves only the window frame, and the web document follows it. This shortens its
    // duration before AppKit reads the default. A platform that cannot provide this step ends with status 1 before it
    // opens a window (docs/spec/hosts.md#windows-state).
    if let Err(error) = platform::current().and_then(|platform| platform.instant_window_resize()) {
        eprintln!("{error}");
        std::process::exit(1);
    }
    // The operating system names the windows, the jump list and the toasts of the process by the application identifier,
    // which is set before the first window (docs/spec/hosts.md#windows-state).
    if let Err(error) = platform::current()
        .and_then(|platform| platform.set_application_identifier(soksak_sok::identity::identity()))
    {
        eprintln!("application identifier: {error}");
        std::process::exit(1);
    }
}

/// Adds the state values that the start of the endpoint reads to the application.
pub fn manage_start_state(app: &AppHandle) {
    app.manage(windows::Windows::default());
    app.manage(exposure::Exposure::default());
    app.manage(surfaces::Background);
}

/// Opens the endpoint, the event log and the stderr file. The framework adapter calls it before the window of the settings
/// file is created. Its return ends the start of the host, with the writer attached or, after a failure before the writer
/// exists, without it; a panic that waits for the writer ends its wait there (docs/spec/hosts.md#process-lifecycle).
pub fn start_endpoint(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let started = open_endpoint(app);
    crate::routine::notify_start_ended();
    started
}

/// Runs the update of the installed plugins on its own thread, so the start does not wait for the registry, and stores each
/// outcome in the event log: a failure is an error record and an update is the event host.plugins.update. The setup adds the
/// plugins state, so the state is read here, on the calling thread, and an application without it is refused before any thread
/// starts (docs/spec/installation.md#update-at-start).
pub fn start_plugin_updates(app: &AppHandle) -> Result<std::thread::JoinHandle<()>, String> {
    let plugins = app
        .try_state::<plugins::Plugins>()
        .ok_or("the update at start requires the plugins state, which the setup adds")?;
    Ok(crate::routine::spawn_named("plugin-updates", move || {
        for update in plugins.update_at_start() {
            if update.plugin.is_empty() {
                match update.error {
                    None => application_log::log_info("plugins", "no registry is configured"),
                    Some(error) => log_error("plugins update", error),
                }
            } else if let Some(error) = update.error {
                if update.held {
                    // The update waits for the person, who ends the services that hold it from the card of the plugin.
                    application_log::log_info(&format!("plugin update {}", update.plugin), error);
                } else {
                    log_error(&format!("plugin update {}", update.plugin), error);
                }
            } else {
                event_record::emit_host(
                    crate::event_log::Level::Info,
                    "host.plugins.update",
                    serde_json::json!({"plugin": update.plugin, "from": update.from, "to": update.to}),
                );
            }
        }
    }))
}

/// The steps of [`start_endpoint`].
fn open_endpoint(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // Termination signals are received from before the endpoint opens. The first one requests the normal quit
    // that host.quit requests; the event loop runs it and ends after the ready windows saved and the sidecars
    // stopped. When a save stalls, the next signal ends the process with the default action (docs/spec/hosts.md).
    let quit = app.clone();
    let state = std::sync::Arc::clone(&app.state::<windows::Windows>().quit);
    termination::on_termination(state, Box::new(move || quit.quit()))?;
    // The end of a layout transaction ends the waits inside the presentation request of its window
    // (docs/spec/native-surfaces.md#layout-transaction).
    platform::current()?.enqueue_ui(Box::new(|| {
        log_failure(
            "surface layout",
            platform::current()
                .and_then(|platform| platform.watch_layout_ends(Box::new(surfaces::layout_ended))),
        );
    }))?;
    let directory = config_directory(app)?;
    exposure::start(app, &directory)?;
    // The event log and the stderr file are opened after the endpoint holds the process lock, so no other run writes the same
    // files (docs/spec/hosts.md#application-log). The run record waits in the start buffer until the writer exists.
    let events = std::sync::Arc::new(event_log::start_host(&directory)?);
    event_record::use_host_event_log(Some(std::sync::Arc::clone(&events)));
    // An owner that an earlier run left in process.lock marks an end of that run without its exit path
    // (docs/spec/endpoint.md#discovery). The event is stored once the writer exists.
    if let Some(end) = exposure::unrecorded_end(app) {
        endpoint::report_unrecorded_end(&end);
    }
    // The policy of the event log is the file log-policy.json, which the host and every process watch
    // (docs/spec/logging.md#classes-and-policy). The activity observers start after the first policy is applied, so their
    // registration records meet that policy.
    let policy_app = app.clone();
    let policy_watch = event_log::start_host_log_policy(
        &events,
        Some(log_policy::log_policy_announcer(
            &events,
            move |name, payload| windows::notify_windows(&policy_app, name, payload),
        )),
    )
    .map_err(|error| format!("log policy: {error}"))?;
    app.manage(LogPolicyStop(std::sync::Mutex::new(Some(policy_watch))));
    // The debug view follows the event files: every window and every watcher of host.log learns that a line announced
    // a change (docs/spec/debug.md#following). The index covers the lines before the notice, so the notice follows
    // the indexer and the queries that update an index, and not the writer.
    let notices_app = app.clone();
    let notices = std::sync::Arc::new(debug_follow::LogNotices::start(
        debug_follow::LOG_NOTICE_INTERVAL,
        move |notice| windows::notify_log_notice(&notices_app, &notice),
    ));
    debug_follow::use_log_notices(Some(std::sync::Arc::clone(&notices)));
    // The index of each event file follows the writer (docs/spec/logging.md#index).
    let (index_writes, stop_indexer) = log_query::start_log_indexer(log_query::index_reporter());
    events.set_on_write(Box::new(move |path: &std::path::Path, size: u64| {
        index_writes(path, size);
    }));
    installed::apply_plugin_event_classes(&events, &directory);
    app.manage(LogIndexStop(std::sync::Mutex::new(Some(stop_indexer))));
    app.manage(LogNoticeState(notices));
    app.manage(events);
    application_log::start_standard_error(&directory, soksak_sok::identity::identity())?;
    // The crash reports of the earlier runs are announced once, after the writer exists
    // (docs/spec/logging.md#entrances).
    if let Err(error) = crash_report::announce_crash_reports_at_start(&directory) {
        application_log::log_error("crash reports", error);
    }
    Ok(())
}

/// The values of the setup of the host that the framework adapter passes.
pub struct Setup {
    /// The bundled frontend.
    pub frontend: std::sync::Arc<dyn assets::Assets>,
    /// The configuration folder of the installed plugins, which the setup decides.
    pub installed_directory: std::sync::Arc<std::sync::OnceLock<std::path::PathBuf>>,
    /// Connects the deep links of the framework: a link that arrives while the application runs and the link that launched
    /// the application each go to [`deep_link::open`] (docs/spec/native-host.md#deep-links).
    pub deep_links: Box<dyn FnOnce(&AppHandle)>,
}

/// Sets up the host once the framework created the application and its main window.
pub fn setup(app: &AppHandle, setup: Setup) -> Result<(), Box<dyn std::error::Error>> {
    let Setup {
        frontend: core_frontend,
        installed_directory,
        deep_links,
    } = setup;
    // When the notification center cannot be used, the application does not start (docs/spec/hosts.md).
    notifications::start(app)?;
    deep_links(app);
    // A termination request of the operating system runs the same termination as host.quit and answers after
    // the exit has finished the save (docs/spec/hosts.md#process-lifecycle).
    let quit = app.clone();
    // A request that the native work of an endpoint request causes, such as the Quit menu item that host.menu.select
    // performs, quits after the response of that request.
    platform::current()?.on_quit_request(Box::new(move |sender_pid: i32, sender: String| {
        let quit = quit.clone();
        crate::quit::after_owner_response(move || {
            event_record::quit_with_cause(
                "quit-request",
                event_record::apple_event_quit_source(sender_pid, &sender),
                || quit.quit(),
            )
        })
    }))?;
    // The one memory pressure source of the process starts with the host, and each report goes to every window
    // (docs/spec/hosts.md#memory-pressure).
    let pressure = app.clone();
    memory_pressure::start(
        |report| platform::current()?.on_memory_pressure(report),
        move |name, payload| windows::notify_windows(&pressure, name, payload),
    )?;
    // The one observer of the application appearance of the process starts with the host, and the host sends each change to every
    // window (docs/spec/hosts.md#application-appearance).
    let appearance_app = app.clone();
    appearance::start(
        |changed| platform::current()?.watch_appearance(changed),
        move |name, payload| windows::notify_windows(&appearance_app, name, payload),
    )?;
    // Before the page sends the setting language, the menu is built in the system language. The language state
    // is shared by set_menu_language and the host.menu report (docs/spec/host-contract.md).
    let language = menu::initial_language()?;
    let dock = app.clone();
    // The new window item of the Dock menu has the title of the menu table in that language. On Linux the installation of the Dock
    // menu also receives the deep links of the desktop, which wait in the deep link queue until the first window is ready
    // (docs/spec/hosts.md#linux-deep-links).
    let links = app.clone();
    app.install_dock(
        &menu::dock_new_window_title(&language)?,
        move || {
            if let Err(error) = windows::window_new_on_main(dock.clone()) {
                log_error("window new", error);
            }
        },
        move |address| deep_link::open(&links, address),
    )?;
    let menu = menu::build(&language)?;
    app.manage(menu::MenuLanguage(std::sync::Mutex::new(language)));
    app.set_menu(menu)?;
    let directory = config_directory(app)?;
    installed_directory
        .set(directory.clone())
        .map_err(|_| "the configuration directory of installed plugins is already set")?;
    // The core root of a view serves the core files from the bundled frontend, which the page reads too
    // (docs/spec/plugin-processes.md, rule 4).
    let core_root_frontend = std::sync::Arc::clone(&core_frontend);
    // Each view configuration runs the view channel script of the bundled frontend before its page
    // (docs/spec/native-surfaces.md#view-surfaces).
    let channel = core_frontend
        .get("modules/@soksak/plugin-api/view-start.js")
        .ok_or("modules/@soksak/plugin-api/view-start.js is missing from the bundled frontend")?;
    let channel = String::from_utf8(channel.into_owned())
        .map_err(|error| format!("view channel script is not UTF-8: {error}"))?;
    documents::set_view_channel(&channel)?;
    installed::register_core_root(
        platform::current()?,
        directory.clone(),
        std::sync::Arc::new(move |name: &str| {
            core_root_frontend.get(name).map(|bytes| bytes.into_owned())
        }),
    )?;
    // The view import map is inserted into each view page, so the application does not start when the platform cannot set it.
    let view_import_frontend = std::sync::Arc::clone(&core_frontend);
    installed::register_view_import_map(
        platform::current()?,
        std::sync::Arc::new(move |name: &str| {
            view_import_frontend
                .get(name)
                .map(|bytes| bytes.into_owned())
        }),
    )?;
    app.manage(workspace::Workspace::new(directory.clone()));
    // A stall of the main thread is recorded without a window check (docs/spec/logging.md, stalls). The exit
    // stops the watch and waits for its running sample.
    let stop_stall_watch = stall_watch::start_stall_watch(stall_watch::StallWatchOptions {
        heartbeat: Box::new(|| {
            let (now, answered) = platform::current()?.stall_heartbeat()?;
            Ok((
                std::time::Duration::from_nanos(now),
                std::time::Duration::from_nanos(answered),
            ))
        }),
        await_awake: Box::new(|| platform::current()?.stall_await_awake()),
        schedule: Box::new(|| platform::current()?.stall_schedule()),
        sample: Arc::new(|path| platform::current()?.sample_threads(path)),
        moment: Some(Arc::new(|path| {
            let main = platform::current()?.stall_main_stack();
            let text = match &main {
                Ok(state) => state.clone(),
                Err(error) => serde_json::json!({ "error": error }).to_string(),
            };
            std::fs::write(path, text + "\n").map_err(|error| error.to_string())?;
            main.map(|_| ())
        })),
        folder: directory.join("logs"),
        emit_host: Arc::new(event_record::emit_host),
        stop_waits: None,
    });
    app.manage(StallWatchStop(std::sync::Mutex::new(Some(Box::new(
        stop_stall_watch,
    )))));
    let handle = app.clone();
    // Applies an operation to the sidecars: a changed sidecar is replaced and a removed one stopped, so a page
    // that reloads uses the installed executables (docs/spec/installation.md#applying-a-change).
    let applying = app.clone();
    let installed = directory.clone();
    // The sidecars are added to the application before the first plugin operation runs; without them no persistent service
    // runs.
    let serving = app.clone();
    app.manage(plugins::Plugins::new(
        directory.clone(),
        Box::new(move || {
            serving
                .try_state::<WindowSidecars>()
                .map(|sidecars| sidecars.plugin_services())
        }),
        Box::new(move || {
            installed::apply_plugin_event_classes(
                &applying.state::<std::sync::Arc<event_log::EventLog>>(),
                &installed,
            );
            let declarations = installed::installed_sidecars(&installed)
                .map_err(|error| format!("installed plugins: {error}"))?;
            applying.state::<WindowSidecars>().declare(&declarations)
        }),
        Box::new(move |change| windows::notify_plugins(&handle, change)),
    )?);
    // The watch of the plugins folder notifies the windows of each change of its folder count (docs/spec/installation.md#plugin-operations-in-the-application).
    let counting = app.clone();
    let folder_watch = app
        .state::<plugins::Plugins>()
        .watch_folders(std::sync::Arc::new(move |folders| {
            windows::notify_folders(&counting, plugins::FoldersChanged { folders })
        }))?;
    app.manage(PluginFolderWatch(std::sync::Mutex::new(Some(folder_watch))));
    // The setup operations use the sok of the application bundle, next to the executable
    // (docs/spec/cli.md#agents-in-the-application).
    let executable = std::env::current_exe()
        .and_then(dunce::canonicalize)
        .map_err(|error| {
            format!(
                "setup: the location of the application is unknown: {}",
                setup::os_reason(&error)
            )
        })?;
    // default: an executable path always has a folder.
    let bundle = executable.parent().unwrap_or(std::path::Path::new("/"));
    let notifying = app.clone();
    let identifier = soksak_sok::identity::identity().to_string();
    let start = setup::setup_start_of(&identifier, arguments().config_dir.as_deref(), &executable);
    let setups = setup::Setups::new(
        bundle.join("sok"),
        identifier,
        start,
        Box::new(setup::SystemProcesses(platform::current()?)),
        Box::new(move || windows::notify_setup(&notifying)),
    )?;
    // The environment of the login shell is the base of every sidecar, so its read starts with the host, off the start path.
    setups.start();
    app.manage(setups.clone());
    let sidecars: WindowSidecars = installed::new_installed_sidecars(directory)?;
    sidecars.set_environment(Box::new(move || setups.sidecar_environment()))?;
    let reporting = app.clone();
    sidecars.on_status_changed(move |value| {
        crate::exposure::sidecars_status_changed(&reporting, value)
    });
    let changed = app.clone();
    sidecars.on_closing_changed(move || crate::exposure::sidecars_changed(&changed));
    // A retain keeps the sessions of the services of the open windows (docs/spec/plugins.md#services).
    let windows = app.clone();
    sidecars.on_window_open(move |name| windows.get_window(name).is_some());
    app.manage(sidecars);
    // The dialogs of a window are held from its registration, whose close ends them.
    exposure::hold_dialogs(app);
    let main = app
        .get_window("main")
        .ok_or("the configuration has no main window")?;
    // The main window takes the background of the stored theme before it is registered, as a project window does
    // (docs/spec/host-contract.md#contract-cases).
    let (background, snapshot) = windows::read_window_start(app);
    windows::keep_first_start(app, "main", snapshot);
    main.set_background(background)?;
    windows::register(main)?;
    // host.buttons holds the value of the operating system before endpoint.json is written. When it cannot be
    // watched, the application does not start.
    exposure::watch_buttons(app)?;
    // A client sends a request to the first window as soon as it reads endpoint.json, so the file is written
    // after the window is registered.
    exposure::publish(app, "main")?;
    // The update at start follows the open event log and the plugins and sidecars states of this setup, which its apply step reads
    // (docs/spec/installation.md#update-at-start).
    start_plugin_updates(app)?;
    Ok(())
}

/// Handles the end of the WebContent process of webview, which leaves the web view without a page. The host writes the end as
/// an error line (docs/spec/diagnostics.md) and loads the page again, as the Wails host does through its framework.
pub fn web_content_process_terminated(webview: &Webview) {
    let quitting = windows::is_quitting(webview.app_handle());
    let Some((place, text)) = page_process::page_process_ended(webview.label(), quitting) else {
        return;
    };
    log_error(&place, text);
    // Only the main webview holds the subscriptions of document streams (docs/spec/native-surfaces.md#document-streams).
    // A window that the application did not register has no streams.
    let window = webview.window();
    if webview.label() == window.label()
        && let Ok(data) = windows::window_data(&window)
    {
        // The requests that wait for the page end: a reload that waits for its ready page and a presented wait.
        data.end_waits("the page process ended");
        log_failure("page process", documents::main_page_process_ended(&window));
        // The workbench ended with the process of its page, so what the page owed ends now.
        log_failure("page end", windows::end_page(&window));
        log_failure("key wait", crate::surfaces::keys_page_ended(&window));
        log_failure(
            "surface layout cancel",
            crate::surfaces::page_layout_ended(&window),
        );
        // The native waits of the window end with its page (docs/spec/endpoint.md).
        #[cfg(feature = "diagnostics")]
        crate::diagnostics::end_native_waits(window.label(), crate::diagnostics::WAIT_END_PAGE);
    } else if crate::modals::is_modal_of(webview.label(), window.label()) {
        log_failure(
            "modal key wait",
            crate::modals::modal_process_ended(&window),
        );
    } else {
        exposure::surface_process_ended(&window, webview.label());
    }
    if let Err(error) = webview.reload() {
        log_error(&place, format!("{}: reload: {error}", webview.label()));
    }
}

/// The type of the event that the application handles now, which names a quit of the menu or a key equivalent; -1 when the
/// platform cannot be read.
fn quit_event_type() -> i32 {
    match platform::current() {
        Ok(platform) => platform.quit_event_type(),
        Err(error) => {
            eprintln!("exit request: the current event cannot be read: {error}");
            -1
        }
    }
}

/// Runs the menu item with id.
pub fn menu_event(app: &AppHandle, id: &str) {
    if id == "quit" {
        // The Quit item of the host runs the host quit, whose exit request records it with the event of the click or the key
        // that chose it (log.closed exit-request); a quit that the native work of an endpoint request causes follows the
        // response of that request.
        event_record::request_quit_source(event_record::menu_quit_source(quit_event_type()));
        let quit = app.clone();
        crate::quit::after_owner_response(move || quit.quit());
    } else if id == "new-window" {
        if let Err(error) = windows::window_new_on_main(app.clone()) {
            log_error("window new", error);
        }
    } else if menu::runs_page_command(id)
        && let Err(error) = run_menu_command(app, id)
    {
        log_error(&format!("menu command {id}"), error);
    }
}

/// An event of the run of the application.
pub enum RunEvent {
    /// The event loop runs.
    Ready,
    /// The application is asked to exit, with the code of an exit that the host requested.
    ExitRequested {
        code: Option<i32>,
        api: ExitRequestApi,
    },
    /// The event loop ends.
    Exit,
}

/// The answer to an exit request.
#[derive(Clone, Debug, Default)]
pub struct ExitRequestApi(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl ExitRequestApi {
    /// Keeps the application running.
    pub fn prevent_exit(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether the host kept the application running.
    pub fn prevented(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Handles an event of the run of the application.
pub fn run_event(app: &AppHandle, event: RunEvent) {
    // The quit request that the host makes at the end of the quit stop is accepted without a second record
    // (docs/spec/hosts.md#process-lifecycle).
    if matches!(event, RunEvent::ExitRequested { .. })
        && app.state::<WindowSidecars>().quit_stop_ended()
    {
        return;
    }
    match &event {
        RunEvent::Ready => app_events::record_app_event("started"),
        RunEvent::ExitRequested { .. } => {
            app_events::record_app_event("exit_requested");
            let (windows, ready) = windows::window_counts(&app.state::<windows::Windows>());
            event_record::emit_exit_request(windows, ready, quit_event_type);
        }
        RunEvent::Exit => {
            app_events::record_app_event("exit");
            event_record::emit_closed("exit", serde_json::Map::new());
        }
    }
    if let RunEvent::ExitRequested {
        code: None,
        ref api,
    } = event
    {
        let stays = platform::current().is_ok_and(|platform| platform.stays_open_without_windows());
        if stays && app.windows().is_empty() {
            api.prevent_exit();
            return;
        }
    }
    // The shutdown ends the update at start: it starts no further plugin and changes no installation step after this
    // (docs/spec/installation.md#update-at-start).
    if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
        app.state::<plugins::Plugins>().stop();
    }
    if let RunEvent::Exit = event {
        // The exit ends the watch of the main thread before its own work on the main thread, and the stop waits for
        // the running sample, so its `host.stall.sampled` reaches the flush below and no sample process outlives the
        // host (docs/spec/logging.md, stalls).
        if let Some(stop) = app
            .state::<StallWatchStop>()
            .0
            .lock()
            // default: a lock that a panicking thread poisoned still holds the stop of the watch, which the exit
            // takes; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            stop();
        }
        let update = app
            .state::<windows::Windows>()
            .update
            .lock()
            // default: a lock that a panicking thread poisoned still holds the pending update, which the exit
            // takes; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(pending) = update {
            // The command waits for the end of this process, so it starts here, before the flush that stores its event
            // and the error of a start that fails.
            pending.start();
        }
        // The exit request ended the quit stop before the event loop ended, so this stop finds no sidecar that runs then
        // (docs/spec/hosts.md#process-lifecycle).
        app.state::<WindowSidecars>().stop();
        exposure::stop(app);
        if let Some(stop) = app
            .state::<PluginFolderWatch>()
            .0
            .lock()
            // default: a lock that a panicking thread poisoned still holds the stop of the folder watch, which the exit
            // takes; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            stop();
        }
        if let Some(stop) = app
            .state::<LogIndexStop>()
            .0
            .lock()
            // default: a lock that a panicking thread poisoned still holds the stop of the log index, which the
            // exit takes; the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            stop();
        }
        debug_follow::use_log_notices(None);
        app.state::<LogNoticeState>().0.stop();
        // Dropping the watch stops it and waits until its thread ended.
        drop(
            app.state::<LogPolicyStop>()
                .0
                .lock()
                // default: a lock that a panicking thread poisoned still holds the stop of the policy watch,
                // which the exit takes; the panic hook records the panic.
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
        if let Err(error) =
            event_log::flush_event_log(&app.state::<std::sync::Arc<event_log::EventLog>>(), || {
                platform::current()?.flush_native_observers()
            })
        {
            log_error("event log flush", error);
        }
        // The save and cleanup are finished, so the termination request of the operating system that was
        // received is answered.
        match platform::current() {
            Ok(platform) => platform.answer_quit_requests(),
            Err(error) => log_error("quit request answer", error),
        }
    }
    if let RunEvent::ExitRequested { api, .. } = event {
        windows::quit(app, api);
    }
}
