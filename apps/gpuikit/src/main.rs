// Runs the soksak workbench as a GPUI application. The host functions are
// provided by soksak-host-gpuikit, and the workbench of each window by
// soksak-workbench-gpuikit.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use gpui_kit as gpui;
use serde_json::Value;
use soksak_host::assets::Assets as _;
use soksak_host::framework::{Manager as _, Window};
use soksak_workbench_gpuikit::app::App;

fn main() {
    let started = frontend_folder().and_then(|folder| {
        let frontend = soksak_host_gpuikit::StagedFrontend::new(folder);
        let workbench = workbench(&frontend)?;
        Ok((frontend, workbench))
    });
    let (frontend, workbench) = match started {
        Ok(started) => started,
        Err(error) => {
            soksak_host::application_log::log_error("start", &error);
            std::process::exit(1);
        }
    };
    soksak_host_gpuikit::run(Arc::new(frontend), Box::new(workbench));
}

/// The frontend folder beside the executable, where the staging step of the application writes the page files; a release
/// build places it in the bundle.
fn frontend_folder() -> Result<std::path::PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("the executable path is unknown: {error}"))?;
    let folder = executable
        .parent()
        .ok_or_else(|| format!("the executable path {} has no folder", executable.display()))?;
    Ok(folder.join("frontend"))
}

/// The workbench of the application from the environment declaration that the staging step wrote to frontend, whose windows load
/// the plugins of the configuration folder of the application.
fn workbench(frontend: &soksak_host_gpuikit::StagedFrontend) -> Result<Port, String> {
    let text = frontend
        .get("environment.json")
        .ok_or("the frontend folder holds no environment.json")?;
    let environment: Value =
        serde_json::from_slice(&text).map_err(|error| format!("environment.json: {error}"))?;
    Ok(Port(App::new(environment, Box::new(installed))))
}

/// The installed plugins document of the configuration folder of the application, as `/installed-plugins.json` gives it to a main
/// page: `{plugins}`, or `{error}` for an installation that cannot be read.
fn installed(window: &Window) -> Result<Value, String> {
    let folder =
        soksak_host::config_directory(window.app_handle()).map_err(|error| error.to_string())?;
    let document =
        soksak_host::installed::installed_plugins_document(&folder, cfg!(feature = "diagnostics"));
    serde_json::from_slice(&document).map_err(|error| format!("installed plugins: {error}"))
}

/// Port connects the workbench of the application to the framework adapter.
struct Port(App);

impl soksak_host_gpuikit::Workbench for Port {
    fn assets(&self) -> soksak_host_gpuikit::WorkbenchAssets {
        soksak_host_gpuikit::WorkbenchAssets::new(Box::new(
            soksak_workbench_gpuikit::components::DeclaredIcons,
        ))
    }

    fn build(
        &self,
        window: &Window,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Result<gpui::AnyView, String> {
        self.0.build(window, gpui_window, cx)
    }

    /// The shell calls the host from its build on, and the host answers the calls of a window that it holds, so the start adds
    /// nothing to the shell.
    fn shown(&self, _window: &Window, _gpui_window: &mut gpui::Window, _cx: &mut gpui::App) {}

    fn start_failed(
        &self,
        window: &Window,
        error: String,
        _gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        self.0.start_failed(window, error, cx);
    }

    fn top_layer(
        &self,
        window: &Window,
        _gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Result<gpui::AnyView, String> {
        self.0.top_layer(window, cx)
    }

    fn close(&self, window: &Window, _gpui_window: &mut gpui::Window, cx: &mut gpui::App) {
        self.0.close(window, cx);
    }

    fn emit(
        &self,
        window: &Window,
        name: &str,
        payload: Value,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) {
        if let Err(error) = self.0.emit(window, name, &payload, gpui_window, cx) {
            soksak_host::application_log::log_error("workbench event", error);
        }
    }

    /// The host sends the state that a call of the workbench call channel gives a main page to a workbench without a page as an
    /// event as well, so the native workbench draws it from that event and runs no script, as the mygo workbench does
    /// (`Call` of `packages/workbench-mygo/src/app.go`).
    fn call(
        &self,
        _window: &Window,
        _script: &str,
        _gpui_window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) {
    }
}
