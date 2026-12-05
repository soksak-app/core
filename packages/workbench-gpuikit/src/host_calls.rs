//! The one table through which the workbench calls the host handlers of the Rust language host library
//! ([workbench](../../../docs/spec/hosts.md#workbench)). Its names are the names of the host calls of the page runtime, as the table of
//! the mygo workbench names them, and each handler takes the one argument of its call as JSON, as the mygo workbench passes it.

use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use soksak_host::arguments::decode;
use soksak_host::file_place::{self, FolderSaveRequest};
use soksak_host::framework::{Manager, Window};
use soksak_host::projects::{CloneProject, CreateProject};
use soksak_host::shapes::ShapeRequest;
use soksak_host::sidecars::{RetainedSurface, SidecarSessionsRequest, WindowSidecars};
use soksak_host::surfaces::{CancelRequest, FocusRequest, SyncRequest};
use soksak_host::theme::Theme;
use soksak_host::windows::{OpenProject, ProjectShown};
use soksak_host::{
    account_run, appearance, documents, exposure, menu, motion, performance, program_run,
    project_activity, projects, shapes, surfaces, theme, windows, workspace,
};

/// HostCall runs one host handler for window with the argument of its call and answers its result as JSON.
pub type HostCall = fn(&Window, Value) -> Result<Value, String>;

/// HOST_CALLS is the one table through which the workbench calls the host handlers. A call of the page runtime that is absent here
/// has no handler of the Rust language host library that runs without the main page of a window.
pub static HOST_CALLS: &[(&str, HostCall)] = &[
    ("workspace", |window, argument| {
        workspace::handle(window.app_handle(), take("request", &argument)?)
    }),
    ("windowNew", |window, _| {
        windows::window_new(window.app_handle().clone()).map(|()| Value::Null)
    }),
    ("folderChoose", |window, _| {
        projects::folder_choose(window).map(|folder| json!(folder))
    }),
    ("folderSave", |window, argument| {
        let request: FolderSaveRequest = take("request", &argument)?;
        file_place::folder_save(window, request).map(|path| json!(path))
    }),
    ("projectCreate", |window, argument| {
        let request: CreateProject = take("request", &argument)?;
        projects::project_create(window.app_handle(), request).map(|folder| json!(folder))
    }),
    ("projectClone", |window, argument| {
        let request: CloneProject = take("request", &argument)?;
        projects::project_clone(window.app_handle(), window, request).map(|folder| json!(folder))
    }),
    ("projectFolder", |window, argument| {
        projects::project_folder(window.app_handle(), take("root", &argument)?)
            .map(|folder| json!(folder))
    }),
    ("projectOpen", |window, argument| {
        let request: OpenProject = take("request", &argument)?;
        windows::project_open(window, request)
    }),
    ("projectShown", |window, argument| {
        let request: ProjectShown = take("request", &argument)?;
        windows::project_shown(window, request).map(|()| Value::Null)
    }),
    ("projectRelease", |window, argument| {
        windows::project_release(window, take("id", &argument)?).map(|()| Value::Null)
    }),
    ("projectRemoveAsk", |window, argument| {
        let id: String = take("id", &argument)?;
        windows::project_remove_ask(window, &id).map(|asked| json!(asked))
    }),
    ("projectRemoveAnswer", |window, argument| {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RemovalAnswer {
            id: String,
            allowed: bool,
        }
        let answer: RemovalAnswer = take("answer", &argument)?;
        windows::project_remove_answer(window, &answer.id, answer.allowed).map(|()| Value::Null)
    }),
    ("projectActivity", |window, argument| {
        let request: project_activity::ProjectActivityRequest = take("request", &argument)?;
        windows::project_activity(window, request).map(|()| Value::Null)
    }),
    ("motion", |window, _| {
        motion::get(window).map(motion::payload)
    }),
    ("appearance", |window, _| {
        exposure::on_main(window, appearance::current).map(|reply| json!(reply))
    }),
    ("exposureReply", |window, argument| {
        exposure::workbench_reply(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("exposureChanged", |window, argument| {
        exposure::workbench_changed(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("windowState", |window, _| {
        windows::window_state(window).map(|state| json!(state))
    }),
    ("windowClose", |window, _| {
        windows::window_close(window).map(|()| Value::Null)
    }),
    ("windowCloseKept", |window, _| {
        windows::window_close_kept(window).map(|()| Value::Null)
    }),
    ("syncSurfaces", |window, argument| {
        let request: SyncRequest = take("request", &argument)?;
        surfaces::sync(window, request).map(|prepared| json!(prepared))
    }),
    ("cancelSurfaces", |window, argument| {
        let request: CancelRequest = take("request", &argument)?;
        surfaces::cancel(window, request).map(|()| Value::Null)
    }),
    ("surfaceFocus", |window, argument| {
        let request: FocusRequest = take("request", &argument)?;
        surfaces::focus(window, request).map(|()| Value::Null)
    }),
    ("viewReload", |window, argument| {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ReloadRequest {
            surface: String,
        }
        let request: ReloadRequest = take("request", &argument)?;
        documents::reload_view(window, &request.surface).map(|()| Value::Null)
    }),
    ("setTheme", |window, argument| {
        let value: Theme = take("theme", &argument)?;
        theme::set(window, value).map(|()| Value::Null)
    }),
    ("setMenuLanguage", |window, argument| {
        let language: String = take("language", &argument)?;
        menu::set_language(window.app_handle(), &language).map(|()| Value::Null)
    }),
    ("theme", |window, _| {
        theme::get(window).map(|value| json!(value))
    }),
    ("windowControls", |window, _| {
        windows::window_chrome(window).map(|chrome| json!(chrome))
    }),
    ("setShape", |window, argument| {
        let request: ShapeRequest = take("request", &argument)?;
        shapes::set(window, request).map(|()| Value::Null)
    }),
    ("clearShape", |window, argument| {
        shapes::clear(window, take("id", &argument)?).map(|()| Value::Null)
    }),
    ("performance", |_, argument| {
        let request: serde_json::Map<String, Value> = take("request", &argument)?;
        performance::command(Value::Object(request))
    }),
    ("sidecarSessions", |window, argument| {
        let request: SidecarSessionsRequest = take("request", &argument)?;
        window
            .state::<WindowSidecars>()
            .sessions_of(request)
            .map(|sessions| json!(sessions))
    }),
    ("sidecarsOutdated", |window, _| {
        Ok(json!(window.state::<WindowSidecars>().outdated()))
    }),
    ("sidecarsReplace", |window, argument| {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ReplaceRequest {
            sidecar: String,
        }
        let request: ReplaceRequest = take("request", &argument)?;
        window
            .state::<WindowSidecars>()
            .replace(&request.sidecar)
            .map(|()| Value::Null)
    }),
    ("sidecarsRetain", |window, argument| {
        #[derive(serde::Deserialize)]
        struct RetainRequest {
            surfaces: Vec<RetainedSurface>,
        }
        let request: RetainRequest = take("request", &argument)?;
        let closed = window
            .state::<WindowSidecars>()
            .retain_sessions(&request.surfaces)?;
        Ok(json!({ "closed": closed }))
    }),
    ("programCancel", |window, argument| {
        let request: program_run::CancelCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        documents::program_cancel(&data, request);
        Ok(Value::Null)
    }),
    ("accountRunCancel", |window, argument| {
        let request: program_run::AccountRunCancelCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        documents::account_run_cancel(&data, request);
        Ok(Value::Null)
    }),
    ("accountHomes", |window, argument| {
        let request: account_run::HomesCall = take("request", &argument)?;
        account_run::homes(
            &window.state::<WindowSidecars>().config_directory(),
            &request.plugin,
        )
    }),
    ("accountHomeCreate", |window, argument| {
        let request: account_run::HomeCall = take("request", &argument)?;
        account_run::create(
            &window.state::<WindowSidecars>().config_directory(),
            &request.plugin,
            &request.id,
        )
        .map(|()| Value::Null)
    }),
    ("accountHomeRemove", |window, argument| {
        let request: account_run::HomeCall = take("request", &argument)?;
        account_run::remove(
            &window.state::<WindowSidecars>().config_directory(),
            &request.plugin,
            &request.id,
        )
        .map(|()| Value::Null)
    }),
];

/// Calls runs a host call of the workbench of one window by the name of HOST_CALLS with the argument of the call and answers its
/// result. The argument is the value that the handler decodes, such as the request object of `workspace` or the root text of
/// `projectFolder`, without the member name under which the page runtime sends it. The shell runs it on a thread of the background
/// executor, as the mygo workbench runs each handler on a goroutine of its own, because a handler can wait for work of the main
/// thread, such as the system folder dialog.
pub type Calls = Arc<dyn Fn(&str, Value) -> Result<Value, String> + Send + Sync>;

/// window_calls returns the calls of the workbench of window, which run the handlers of HOST_CALLS for it.
pub fn window_calls(window: Window) -> Calls {
    Arc::new(move |name, argument| call(&window, name, argument))
}

/// call runs the host handler name of HOST_CALLS for window with argument, and fails for a name that the table does not hold.
pub fn call(window: &Window, name: &str, argument: Value) -> Result<Value, String> {
    let (_, handler) = HOST_CALLS
        .iter()
        .find(|(entry, _)| *entry == name)
        .ok_or_else(|| format!("unknown host call: {name}"))?;
    handler(window, argument)
}

/// take decodes the argument of a call, named key, as T, with the wording of the argument decoder of the host library.
fn take<T: DeserializeOwned>(key: &str, argument: &Value) -> Result<T, String> {
    decode(key, argument)
}
