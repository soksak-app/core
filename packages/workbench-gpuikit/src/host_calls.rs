//! The one table through which the workbench calls the host handlers of the Rust language host library
//! ([workbench](../../../docs/spec/hosts.md#workbench)). Its names are the names of the host calls of the page runtime, as the table of
//! the mygo workbench names them, and each handler takes the one argument of its call as JSON, as the mygo workbench passes it.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

use futures::executor::block_on;

use serde::de::DeserializeOwned;
use serde_json::{Value, json, value::RawValue};
use soksak_host::arguments::decode;
use soksak_host::event_log::EventLog;
use soksak_host::file_place::{self, FolderSaveRequest};
use soksak_host::framework::{Manager, Window};
use soksak_host::plugins::Plugins;
use soksak_host::projects::{CloneProject, CreateProject};
use soksak_host::setup::Setups;
use soksak_host::sidecars::{RetainedSurface, SidecarSessionsRequest, WindowSidecars};
use soksak_host::surfaces::{CancelRequest, FocusRequest, PresentRequest, SyncRequest};
use soksak_host::theme::Theme;
use soksak_host::windows::{OpenProject, ProjectShown, Windows};
use soksak_host::workspace::Workspace;
use soksak_host::{
    account_run, app_update, appearance, clipboard, composition, data_file, debug, documents,
    event_record, event_relay, exposure, images, link, menu, motion, notifications, performance,
    plugins, program_run, project_activity, projects, secret, setup, sidecar_routes, surfaces,
    theme, windows, workspace,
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
    // The workbench tells the host of the debug view, the dialog that it draws itself (docs/spec/hosts.md#gpuikit-decisions).
    ("setDialogBackground", |window, argument| {
        let request: soksak_host::modals::DialogBackground = take("request", &argument)?;
        soksak_host::modals::set_dialog_background(window, request).map(|()| Value::Null)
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
            &account_run::root_of(window.app_handle())?,
            &window.state::<WindowSidecars>().config_directory(),
            &request.plugin,
            &request.accounts,
        )
    }),
    ("accountHomeCreate", |window, argument| {
        let request: account_run::HomeCall = take("request", &argument)?;
        account_run::create(
            &account_run::root_of(window.app_handle())?,
            &request.plugin,
            &request.id,
            &request.kind,
        )
        .map(|()| Value::Null)
    }),
    ("accountRun", |window, argument| {
        let request: program_run::AccountRunCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        let sidecars = window.state::<WindowSidecars>();
        let environment = sidecars.program_environment()?;
        documents::account_run(&data, environment, &sidecars.config_directory(), request)
            .map(|reply| json!(reply))
    }),
    ("programRun", |window, argument| {
        let request: program_run::RunCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        let sidecars = window.state::<WindowSidecars>();
        let environment = sidecars.program_environment()?;
        documents::program_run(&data, environment, &sidecars.config_directory(), request)
            .map(|reply| json!(reply))
    }),
    // The data files of the plugin of a view surface ([data files](../../../docs/spec/native-surfaces.md#data-files)).
    ("dataFileAppend", |window, argument| {
        let request: data_file::AppendCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        let config = window.state::<WindowSidecars>().config_directory();
        data_file::append_call(&data, &config, request)
    }),
    ("dataFileRead", |window, argument| {
        let request: data_file::ReadCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        let config = window.state::<WindowSidecars>().config_directory();
        data_file::read_call(&data, &config, request)
    }),
    ("dataFileRemove", |window, argument| {
        let request: data_file::RemoveCall = take("request", &argument)?;
        let data = windows::window_data(window)?;
        let config = window.state::<WindowSidecars>().config_directory();
        data_file::remove_call(&data, &config, request).map(|()| Value::Null)
    }),
    ("appUpdateState", |window, _| {
        app_update::state(&workspace_directory(window)).map(|state| json!(state))
    }),
    ("appUpdateStage", |window, argument| {
        let request: app_update::StageRequest = take("request", &argument)?;
        app_update::stage_call(&workspace_directory(window), request).map(|staged| json!(staged))
    }),
    ("appUpdateApply", |window, argument| {
        let request: app_update::ApplyRequest = take("request", &argument)?;
        let command = app_update::apply_call(&workspace_directory(window), request)?;
        *window
            .state::<Windows>()
            .update
            .lock()
            // default: a lock that a panicking thread poisoned still holds the pending update, which the call replaces; the panic
            // hook records the panic.
            .unwrap_or_else(PoisonError::into_inner) = Some(app_update::PendingStart {
            command,
            relaunch: false,
        });
        event_record::quit_with_cause("update", event_record::host_quit_source("update"), || {
            window.app_handle().quit()
        });
        Ok(Value::Null)
    }),
    ("clipboardRead", |window, argument| {
        clipboard::read(window, take("request", &argument)?).map(|read| json!(read))
    }),
    ("clipboardWriteText", |window, argument| {
        clipboard::write_text(window, take("text", &argument)?).map(|()| Value::Null)
    }),
    ("clipboardReadViewPNG", |window, argument| {
        clipboard::read_view_png(window, take("request", &argument)?).map(|read| json!(read))
    }),
    ("clipboardPersistViewPNG", |window, argument| {
        let request: clipboard::ViewPersistRequest = take("request", &argument)?;
        clipboard::persist_view_png(window.app_handle(), window, request)
            .map(|path| json!({ "path": path }))
    }),
    ("clipboardPersistPNG", |window, argument| {
        let request: clipboard::PersistRequest = take("request", &argument)?;
        clipboard::persist_png(window.app_handle(), request.data)
            .map(|path| json!({ "path": path }))
    }),
    ("debugFiles", |window, _| {
        debug::list(&workspace_directory(window)).map(|files| json!(files))
    }),
    ("debugRead", |window, argument| {
        debug::read_file(window, take("request", &argument)?).map(|read| json!(read))
    }),
    ("debugRecord", |window, argument| {
        debug::record(window.app_handle(), take("request", &argument)?)
    }),
    ("debugSave", |window, argument| {
        debug::save(window, take("request", &argument)?).map(|saved| json!(saved))
    }),
    ("debugSaveText", |window, argument| {
        debug::save_text(window, take("request", &argument)?).map(|saved| json!(saved))
    }),
    ("debugSaveAll", |window, _| {
        debug::save_all(window).map(|started| json!(started))
    }),
    ("debugFollow", |window, argument| {
        windows::debug_follow(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("logQuery", |window, argument| {
        debug::log_query(window.app_handle(), take("request", &argument)?).map(|page| json!(page))
    }),
    ("log", |window, argument| {
        let request: serde_json::Map<String, Value> = take("request", &argument)?;
        let reply =
            event_relay::log_command(&window.state::<Arc<EventLog>>(), Value::Object(request))?;
        for line in reply.lines {
            exposure::log(window, &line);
        }
        match reply.classes {
            Some(classes) => Ok(json!({ "classes": classes })),
            None => Ok(json!(reply.clock)),
        }
    }),
    ("filePlace", |window, argument| {
        file_place::place(window, take("request", &argument)?).map(|placed| json!(placed))
    }),
    ("linkOpen", |window, argument| {
        link::open(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("notify", |window, argument| {
        notifications::notify(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("notificationRemove", |window, argument| {
        notifications::remove(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("notificationState", |_, _| {
        notifications::state().map(|state| json!(state))
    }),
    ("pluginsState", |window, _| {
        window.state::<Plugins>().state().map(|state| json!(state))
    }),
    ("pluginsRun", |window, argument| {
        let request: plugins::RunRequest = take("request", &argument)?;
        window
            .state::<Plugins>()
            .run(request)
            .map(|result| json!(result))
    }),
    ("pluginsUseRegistry", |window, argument| {
        let request: plugins::RegistryRequest = take("request", &argument)?;
        window.state::<Plugins>().use_registry(request)
    }),
    ("pluginsStarter", |window, argument| {
        let request: plugins::StarterRequest = take("request", &argument)?;
        window
            .state::<Plugins>()
            .set_starter(request)
            .map(|job| json!(job))
    }),
    ("setupState", |window, _| {
        window.state::<Setups>().state().map(|parts| json!(parts))
    }),
    ("setupInstall", |window, argument| {
        let request: setup::InstallRequest = take("request", &argument)?;
        window
            .state::<Setups>()
            .install(request)
            .map(|parts| json!(parts))
    }),
    ("setupChange", |window, argument| {
        let request: setup::ChangeRequest = take("request", &argument)?;
        window
            .state::<Setups>()
            .change(request)
            .map(|parts| json!(parts))
    }),
    ("windowReady", |window, _| {
        windows::window_ready(window).map(|()| Value::Null)
    }),
    ("waitPresented", |window, _| {
        exposure::page_presented(window)
            .map(|presented| json!(presented))
            .map_err(|error| error.message)
    }),
    ("presentSurfaces", |window, argument| {
        let request: PresentRequest = take("request", &argument)?;
        // The handler runs on a thread of the background executor, which the wait for the presentation mark holds.
        block_on(surfaces::present(window.clone(), request)).map(|placed| json!(placed))
    }),
    // The workbench is the main caller of its window, so the secret calls, which the host serves to the main page only, run for it,
    // under the keychain service of the configuration directory of the application (`settings.secret.host-calls`).
    ("secretSet", |window, argument| {
        let request: SecretRequest = take("request", &argument)?;
        let value = request.value.ok_or("argument request.value is missing")?;
        let service = soksak_host::secret_service(window.app_handle())?;
        secret::set(&service, &request.plugin, &request.key, &value).map(|()| Value::Null)
    }),
    ("secretGet", |window, argument| {
        let request: SecretRequest = take("request", &argument)?;
        let service = soksak_host::secret_service(window.app_handle())?;
        secret::get(&service, &request.plugin, &request.key).map(|value| json!(value))
    }),
    ("secretDelete", |window, argument| {
        let request: SecretRequest = take("request", &argument)?;
        let service = soksak_host::secret_service(window.app_handle())?;
        secret::delete(&service, &request.plugin, &request.key).map(|()| Value::Null)
    }),
    // The key of an account of a custom provider, which the host serves to the main page only, as the secret calls
    // (docs/spec/native-surfaces.md#account-runs).
    ("accountKeySet", |window, argument| {
        let request: AccountKeyRequest = take("request", &argument)?;
        let service = soksak_host::secret_service(window.app_handle())?;
        // default: a call without a value is refused by the host as a value that is not a non-empty text.
        let value = request.value.unwrap_or(Value::Null);
        secret::account_key_set(&service, &request.plugin, &request.id, &value).map(|()| Value::Null)
    }),
    ("accountKeyGet", |window, argument| {
        let request: AccountKeyRequest = take("request", &argument)?;
        let service = soksak_host::secret_service(window.app_handle())?;
        secret::account_key_get(&service, &request.plugin, &request.id).map(|value| json!(value))
    }),
    ("accountKeyDelete", |window, argument| {
        let request: AccountKeyRequest = take("request", &argument)?;
        let service = soksak_host::secret_service(window.app_handle())?;
        secret::account_key_delete(&service, &request.plugin, &request.id).map(|()| Value::Null)
    }),
    ("sidecarSend", |window, argument| {
        let request: SendRequest = take("request", &argument)?;
        let data = windows::window_data(window)?;
        data.images.pending_detach_error(&request.surface)?;
        let sidecars = window.state::<WindowSidecars>();
        let SendRequest {
            sidecar,
            surface,
            body,
            cids,
            answer,
        } = request;
        // default: an absent answer member means that the caller waits for no reply.
        if answer.unwrap_or(false) {
            let reply = documents::window_sidecar_send_answered(
                &data, &sidecars, window, &sidecar, &surface, &body, &cids,
            )?
            .wait()?;
            return serde_json::from_str(reply.get()).map_err(|error| error.to_string());
        }
        documents::window_sidecar_send(&data, &sidecars, window, &sidecar, &surface, &body, &cids)
            .map(|()| Value::Null)
    }),
    ("exposureForward", |window, argument| {
        exposure::workbench_forward(window, take("request", &argument)?).map(|reply| json!(reply))
    }),
    ("exposureRegister", |window, argument| {
        exposure::workbench_register(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("compositionDeclare", |window, argument| {
        surfaces::workbench_declare(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("compositionPlace", |window, argument| {
        composition::workbench_place(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentAttach", |window, argument| {
        documents::workbench_attach(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentLoad", |window, argument| {
        documents::workbench_load(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentZoom", |window, argument| {
        documents::workbench_zoom(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentGo", |window, argument| {
        documents::workbench_go(window, take("request", &argument)?).map(|ran| json!(ran))
    }),
    ("documentQuery", |window, argument| {
        documents::workbench_query(window, take("request", &argument)?).map(|report| json!(report))
    }),
    ("filesWatch", |window, argument| {
        documents::files_watch(window, take("request", &argument)?).map(|reply| json!(reply))
    }),
    ("filesUnwatch", |window, argument| {
        documents::files_unwatch(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentBoxes", |window, argument| {
        documents::workbench_boxes(window, take("request", &argument)?).map(|boxes| json!(boxes))
    }),
    ("documentInteractionState", |window, argument| {
        documents::workbench_interaction_state(window, take("request", &argument)?)
            .map(|state| json!(state))
    }),
    ("documentPost", |window, argument| {
        documents::workbench_post(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentCapture", |window, argument| {
        documents::workbench_capture(window, take("request", &argument)?).map(|reply| json!(reply))
    }),
    ("documentDetach", |window, argument| {
        documents::workbench_detach(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("documentSubscribe", |window, argument| {
        documents::workbench_subscribe(window, take("request", &argument)?)
            .map(|subscription| json!(subscription))
    }),
    ("documentUnsubscribe", |window, argument| {
        documents::workbench_unsubscribe(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("imageAttach", |window, argument| {
        images::workbench_attach(window, take("request", &argument)?)
            .map(|()| Value::Null)
            .map_err(|error| images::image_call_error("imageAttach", error))
    }),
    ("imageFocus", |window, argument| {
        images::workbench_focus(window, take("request", &argument)?)
            .map(|()| Value::Null)
            .map_err(|error| images::image_call_error("imageFocus", error))
    }),
    ("imageCaret", |window, argument| {
        let caret: Caret = take("request", &argument)?;
        let region = images::Request {
            surface: caret.surface,
            name: caret.name,
            sidecar: None,
        };
        images::workbench_caret(window, region, caret.x, caret.y, caret.width, caret.height)
            .map(|()| Value::Null)
            .map_err(|error| images::image_call_error("imageCaret", error))
    }),
    ("imageText", |window, argument| {
        let text: ImageText = take("request", &argument)?;
        let region = images::Request {
            surface: text.surface,
            name: text.name,
            sidecar: None,
        };
        images::workbench_text(window, region, text.text)
            .map(|()| Value::Null)
            .map_err(|error| images::image_call_error("imageText", error))
    }),
    ("imageDetach", |window, argument| {
        images::workbench_detach(window, take("request", &argument)?)
            .map(|()| Value::Null)
            .map_err(|error| images::image_call_error("imageDetach", error))
    }),
    ("viewRequest", |window, argument| {
        documents::workbench_view_request(window, take("request", &argument)?)
    }),
    ("viewReply", |window, argument| {
        documents::workbench_view_reply(window, take("request", &argument)?).map(|()| Value::Null)
    }),
    ("viewEvent", |window, argument| {
        documents::workbench_view_event(window, take("request", &argument)?)
            .map(|posted| json!(posted))
    }),
    ("viewSidecarRoute", |window, argument| {
        let request: sidecar_routes::ViewSidecarRouteRequest = take("request", &argument)?;
        let request = request.check()?;
        windows::window_data(window)?.sidecar_routes.route_view(
            &request.surface,
            request.generation,
            &request.sidecar,
            &request.id,
            request.on,
        );
        Ok(Value::Null)
    }),
    ("viewSidecarSend", |window, argument| {
        let request: documents::ViewSidecarSendRequest = take("request", &argument)?;
        let data = windows::window_data(window)?;
        data.images.pending_detach_error(&request.surface)?;
        let sidecars = window.state::<WindowSidecars>();
        if request.answer {
            let reply =
                documents::view_sidecar_send_answered(&data, &sidecars, window, request)?.wait()?;
            return serde_json::from_str(reply.get()).map_err(|error| error.to_string());
        }
        documents::view_sidecar_send(&data, &sidecars, window, request).map(|()| Value::Null)
    }),
    ("viewSourceOrigins", |window, _| {
        let task_window = window.clone();
        exposure::on_main(window, move || {
            Ok(windows::window_data(&task_window)?
                .view_source_origins
                .snapshot())
        })
        .map(|snapshot| json!(snapshot))
    }),
    ("sidecarListen", |window, argument| {
        let request: sidecar_routes::SidecarListenRequest = take("request", &argument)?;
        let request = request.check()?;
        windows::window_data(window)?.sidecar_routes.listen(
            &request.sidecar,
            &request.id,
            request.on,
        );
        Ok(Value::Null)
    }),
];

/// Caret is the argument of `imageCaret`: the image region of a surface and the rectangle of the caret in it.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Caret {
    surface: String,
    name: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// ImageText is the argument of `imageText`: the image region of a surface and the text of its accessibility value.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageText {
    surface: String,
    name: String,
    text: String,
}

/// SecretRequest is the argument of the secret calls: the plugin, the key of its secret setting and, for `secretSet`, the value.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SecretRequest {
    plugin: String,
    key: String,
    value: Option<String>,
}

/// AccountKeyRequest is the argument of the account key calls: the plugin, the identifier of its account and, for `accountKeySet`,
/// the value.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountKeyRequest {
    plugin: String,
    id: String,
    value: Option<Value>,
}

/// SendRequest is the argument of `sidecarSend`: the sidecar, the surface whose message it is, the body as the JSON text that the
/// host relays unchanged, the correlation identifiers and whether the caller waits for the reply.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SendRequest {
    sidecar: String,
    surface: String,
    body: Box<RawValue>,
    cids: Vec<String>,
    answer: Option<bool>,
}

/// workspace_directory is the configuration folder of the settings and project list store of the application of window, which holds
/// the logs folder and the staged updates.
fn workspace_directory(window: &Window) -> PathBuf {
    window.state::<Workspace>().directory().to_path_buf()
}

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
