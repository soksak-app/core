//! The workbench of the gpuikit application: one shell for each window, which the application connects to the host through the
//! `Workbench` interface of the framework adapter ([gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)), as `App` of
//! `packages/workbench-mygo/src/app.go` connects the mygo workbench.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AnyView, App as GpuiApp, AppContext as _, Entity, WeakEntity, Window as GpuiWindow,
};
use serde_json::Value;
use soksak_host::framework::Window;
use soksak_host::platform;
use soksak_host::surface_elements::{element_of, open_layout};

use crate::binder::Binder;
use crate::host_calls::window_calls;
use crate::plugin_state::accept;
use crate::shell::{Model, Shell};
use crate::surfaces::{FrameLayout, Slot};
use crate::top_layer::TopView;

/// WindowLayout is the host side of the frames of a window ([native views](../../../docs/spec/hosts.md#native-views)): a frame opens
/// the layout transaction of the window through the host library and sets the frame of the surface host of a surface through the
/// platform, in the content coordinates of the window, as the preparation of the host sets it.
struct WindowLayout(Window);

impl FrameLayout for WindowLayout {
    fn open(&self) -> Result<u64, String> {
        open_layout(&self.0)
    }

    fn place(&self, slot: &Slot) -> Result<(), String> {
        // A surface that the next placement creates has no element yet, and that placement places it.
        let Some(element) = element_of(&self.0, &slot.surface) else {
            return Ok(());
        };
        let frame = slot.applied();
        let number = |value: gpui_kit::Pixels| f64::from(f32::from(value));
        platform::current()?.place_surface(
            element.surface,
            number(frame.origin.x),
            number(frame.origin.y),
            number(frame.size.width),
            number(frame.size.height),
        )
    }
}

/// The installed plugins document of the host, `{plugins}` or `{error}`, which the application reads for the window and whose
/// plugins the workbench of the window loads ([serving installed plugins](../../../docs/spec/installation.md#serving-installed-plugins)).
pub type Installed = Box<dyn Fn(&Window) -> Result<Value, String>>;

/// EVENTS_LEFT are the events of the host that a window of the workbench leaves, because nothing it draws reads them, as the mygo
/// workbench leaves them (`eventsLeft` of `packages/workbench-mygo/src/app.go`), except `log-policy`, which a view of the
/// window follows as its levels (`runtime.log.levels.on`).
pub const EVENTS_LEFT: &[&str] = &[
    "diagnostics-tick",
    "diagnostics-unlistened",
    "document-event",
    "exit-request",
    "exposure-registered",
    "image-event",
    "memory-pressure",
    "modal-content",
    "modal-position",
    "modal-rendered",
    "overlay-pick",
    "page-ready",
    "run-began",
    "run-ended",
    "surface-input",
    "theme",
    "view-source-ended",
    "view-source-registered",
];

/// PAGE is the address of a window that names no project, and QUERY the part that names one, as the host library writes the address of
/// a window that it opens for a project ([project opening](../../../docs/spec/projects.md#project-opening)).
const PAGE: &str = "index.html";
const QUERY: &str = "?project=";

/// project_of returns the project that the window address address names, or None for an address that names none.
fn project_of(address: &str) -> Option<String> {
    address
        .split_once(QUERY)
        .map(|(_, project)| project.to_string())
        .filter(|project| !project.is_empty())
}

/// address_of returns the address of a window that shows project, or of one that shows the project home for None.
fn address_of(project: Option<&str>) -> String {
    match project {
        Some(project) => format!("{PAGE}{QUERY}{project}"),
        None => PAGE.to_string(),
    }
}

/// App is the workbench of the application.
pub struct App {
    /// environment is the environment declaration of the application.
    environment: Value,
    installed: Installed,
    shells: RefCell<HashMap<String, Entity<Shell>>>,
    /// layers holds the view of the top layer of each window whose top layer the host opened, while the window of the layer lives.
    layers: RefCell<HashMap<String, WeakEntity<TopView>>>,
}

impl App {
    /// new returns the workbench of the application with the environment declaration environment, whose windows load the plugins
    /// that installed reads.
    pub fn new(environment: Value, installed: Installed) -> Self {
        Self {
            environment,
            installed,
            shells: RefCell::default(),
            layers: RefCell::default(),
        }
    }

    /// build builds the shell of window and returns its view. A plugin whose entry or manifest the window refuses or whose required
    /// category no loaded plugin serves is left out with its error, and an installation that cannot be read starts no plugin and shows
    /// its error. The build fails when the installed plugins document cannot be read or has another form, or the model of the window
    /// refuses the environment declaration.
    pub fn build(
        &self,
        window: &Window,
        gpui_window: &mut GpuiWindow,
        cx: &mut GpuiApp,
    ) -> Result<AnyView, String> {
        let accepted = accept(&(self.installed)(window)?)?;
        let model = Model::accepted(window.label(), &self.environment, accepted)?;
        let calls = window_calls(window.clone());
        let binder = Rc::new(Binder::default());
        let shell = cx.new(|cx| Shell::new(binder, model, calls, gpui_window, cx));
        shell
            .read(cx)
            .surfaces()
            .connect(Rc::new(WindowLayout(window.clone())));
        let restarted = window.clone();
        shell.update(cx, |shell, cx| {
            shell.connect_restart(Arc::new(move || {
                restarted
                    .start_workbench()
                    .map_err(|error| error.to_string())
            }));
            shell.read_workspace(cx);
            shell.read_notices(cx);
            shell.recover_sessions(cx);
            shell.start_at(window.address().as_deref().and_then(project_of), cx);
        });
        self.shells
            .borrow_mut()
            .insert(window.label().to_string(), shell.clone());
        // The top layer of the window outlives a start of its workbench, so its view draws the parts of the new shell.
        let layer = self
            .layers
            .borrow()
            .get(window.label())
            .and_then(WeakEntity::upgrade);
        if let Some(layer) = layer {
            let drawn = shell.clone();
            layer.update(cx, |layer, cx| layer.set_shell(drawn, cx));
        }
        Ok(shell.into())
    }

    /// top_layer builds the view of the top layer of window, which the host opened, and leaves the parts of the top layer of the
    /// shell of the window to it ([top layer](crate::top_layer)).
    pub fn top_layer(&self, window: &Window, cx: &mut GpuiApp) -> Result<AnyView, String> {
        let shell = self
            .shell(window)
            .ok_or_else(|| format!("window {} has no workbench", window.label()))?;
        let layer = cx.new(|cx| TopView::new(shell, cx));
        self.layers
            .borrow_mut()
            .insert(window.label().to_string(), layer.downgrade());
        Ok(layer.into())
    }

    /// shell returns the shell of window.
    fn shell(&self, window: &Window) -> Option<Entity<Shell>> {
        self.shells.borrow().get(window.label()).cloned()
    }

    /// start_failed shows the error with which the host refused the start of window.
    pub fn start_failed(&self, window: &Window, error: String, cx: &mut GpuiApp) {
        if let Some(shell) = self.shell(window) {
            shell.update(cx, |shell, cx| shell.start_failed(error, cx));
        }
    }

    /// close ends the shell of window, which draws no more.
    pub fn close(&self, window: &Window, cx: &GpuiApp) {
        let ended = self.shells.borrow_mut().remove(window.label());
        // The address keeps the project that the window shows over a start of its workbench
        // ([project opening](../../../docs/spec/projects.md#project-opening)).
        if let Some(shell) = ended {
            window.set_address(&address_of(shell.read(cx).addressed()));
        }
    }

    /// emit delivers the event name with payload to the shell of window. An event that the shell does not read and that no window
    /// leaves is an error of the event.
    pub fn emit(
        &self,
        window: &Window,
        name: &str,
        payload: &Value,
        gpui_window: &mut GpuiWindow,
        cx: &mut GpuiApp,
    ) -> Result<(), String> {
        let Some(shell) = self.shell(window) else {
            return Err(format!(
                "the event {name} arrived for window {}, which has no workbench",
                window.label()
            ));
        };
        shell.update(cx, |shell, cx| match name {
            "view-process-ended" => {
                shell.view_ended(payload, cx);
                Ok(())
            }
            "view-call" => {
                shell.view_call(payload, cx);
                Ok(())
            }
            "view-reply" => {
                shell.view_reply(payload, cx);
                Ok(())
            }
            "view-responsiveness" => {
                shell.view_responsiveness(payload, cx);
                Ok(())
            }
            "view-presentation-abandoned" => {
                shell.presentation_abandoned(payload, cx);
                Ok(())
            }
            "files-dropped" => {
                shell.files_dropped(payload, cx);
                Ok(())
            }
            "view-stopped" => {
                shell.view_stopped(payload, cx);
                Ok(())
            }
            "exposure-request" => {
                shell.exposure_request(payload, gpui_window, cx);
                Ok(())
            }
            "appearance" => {
                shell.appearance(payload, cx);
                Ok(())
            }
            // The reduced motion override of the window, which the turning mark and the remaining-time bar of a toast read.
            "motion" => {
                crate::components::set_reduce_motion(gpui_window, payload, cx);
                Ok(())
            }
            "project-clone" => {
                shell.clone_line(payload, cx);
                Ok(())
            }
            "workspace-changed" => {
                shell.read_workspace(cx);
                shell.read_roles(cx);
                shell.read_tab_roles(cx);
                Ok(())
            }
            "debug-save-progress" | "debug-save-done" => {
                shell.debug_event(name, payload, cx);
                Ok(())
            }
            "debug-log-changed" => {
                shell.debug_log_changed(payload, cx);
                Ok(())
            }
            "project-remove-request" => {
                shell.remove_request(payload, cx);
                Ok(())
            }
            "project-close-request" => {
                shell.close_request(cx);
                Ok(())
            }
            "window-responder" => {
                shell.window_responder(payload, cx);
                Ok(())
            }
            "window-active" => {
                shell.window_active(cx);
                Ok(())
            }
            "setup-changed" => {
                shell.setup_changed(cx);
                Ok(())
            }
            // A press on the view of a surface, `[surface]`, raises a shown layer below another shown layer
            // ([surface host container](../../../docs/spec/native-surfaces.md#surface-host-container)).
            "surface-pressed" => {
                let surface = payload
                    .get(0)
                    .and_then(Value::as_str)
                    .or_else(|| payload.as_str())
                    .ok_or_else(|| format!("surface-pressed carries no surface: {payload}"))?;
                shell.press_surface(surface, cx);
                Ok(())
            }
            "log-policy" => {
                shell.log_policy(payload, cx);
                Ok(())
            }
            "project-activity" => {
                shell.project_activity(payload, cx);
                Ok(())
            }
            "sidecar-message" => {
                shell.sidecar_message(payload, cx);
                Ok(())
            }
            "sidecar-failure" => {
                shell.sidecar_failure(payload, cx);
                Ok(())
            }
            // The events of the regions go to the view of their surface that subscribed to them
            // ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions); the arm names each event of
            // REGION_EVENTS, so the parity facts read them as events of this handler.
            "document-state" | "document-message" | "document-stream" | "document-capture" | "image-event" => {
                shell.region_event(name, payload, cx);
                Ok(())
            }
            // The memory saver consumes the reports of the memory pressure source of the host
            // ([memory pressure](../../../docs/spec/hosts.md#memory-pressure)).
            "memory-pressure" => {
                shell.memory_pressure(payload, cx);
                Ok(())
            }
            "project-activate" => {
                shell.project_activated(payload, cx);
                Ok(())
            }
            "plugins-changed" => {
                shell.plugins_changed(cx);
                Ok(())
            }
            "sidecars-changed" | "plugins-folders-changed" => {
                shell.read_plugins(cx);
                Ok(())
            }
            "notification-state" | "notification-posted" | "notification-activated" => {
                shell.notification_event(name, payload, cx);
                Ok(())
            }
            _ if EVENTS_LEFT.contains(&name) || name.starts_with("notification-") => Ok(()),
            _ => Err(format!("the gpuikit workbench reads no event {name}")),
        })
    }
}
