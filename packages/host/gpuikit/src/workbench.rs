//! The workbench of a gpuikit window without a main page, which the application gives `run` and the adapter builds, starts, ends and
//! delivers the events and calls of the host to (docs/spec/hosts.md#gpuikit-host), as the `Workbench` interface of the mygo framework
//! adapter does (`packages/host/mygo/src/workbench.go`).

use std::borrow::Cow;

use gpui_kit as gpui;
use soksak_host::framework as port;

/// The asset source installed on the GPUI application by the platform adapter.
pub struct WorkbenchAssets(Box<dyn gpui::AssetSource>);

impl Default for WorkbenchAssets {
    fn default() -> Self {
        Self(Box::new(()))
    }
}

impl WorkbenchAssets {
    /// Wraps the asset source the workbench wants GPUI to serve.
    pub fn new(source: Box<dyn gpui::AssetSource>) -> Self {
        Self(source)
    }
}

impl gpui::AssetSource for WorkbenchAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        self.0.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        self.0.list(path)
    }
}

/// The workbench of the gpuikit host, which draws in native UI and has no page. The adapter holds one Workbench and calls each
/// method on the main thread with the GPUI window of the window.
pub trait Workbench: 'static {
    /// Returns the SVG assets that the GPUI application serves, such as declared icons, logos and image icons.
    fn assets(&self) -> WorkbenchAssets;
    /// Builds the workbench of window and returns the view that draws it below the menu bar of the window, or the error that keeps
    /// the window from showing a workbench. It runs when the window is created and again after `close` when the workbench of the
    /// window starts again.
    fn build(
        &self,
        window: &port::Window,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Result<gpui::AnyView, String>;
    /// Tells the workbench that the host holds window and started it, so the host answers the calls of that window. It runs once for
    /// each build of a window that the host holds.
    fn shown(&self, window: &port::Window, gpui_window: &mut gpui::Window, cx: &mut gpui::App);
    /// Tells the workbench that the host refused the start of window with error, so the host answers no call of that start. The
    /// workbench shows the error as its first screen and reports no ready window, as a main page whose start document failed. It runs
    /// in place of `shown`.
    fn start_failed(
        &self,
        window: &port::Window,
        error: String,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    );
    /// Builds the view of the top layer of window (docs/spec/native-surfaces.md#top-layer), which the root of
    /// the top layer holds in gpui_window, the window of the layer: it draws the parts of the top layer with the state of the view
    /// that `build` gave, which leaves those parts out while this view exists. It runs when the host opens the top layer of the
    /// window.
    fn top_layer(
        &self,
        window: &port::Window,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> Result<gpui::AnyView, String>;
    /// Ends the workbench of window, when the window closes or before its workbench starts again.
    fn close(&self, window: &port::Window, gpui_window: &mut gpui::Window, cx: &mut gpui::App);
    /// Delivers the event name with payload to the workbench of window.
    fn emit(
        &self,
        window: &port::Window,
        name: &str,
        payload: serde_json::Value,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    );
    /// Delivers a call of the workbench call channel to the workbench of window.
    fn call(
        &self,
        window: &port::Window,
        script: &str,
        gpui_window: &mut gpui::Window,
        cx: &mut gpui::App,
    );
}

// The workbench of the application, which `run` sets on the main thread, where every method of the workbench runs.
thread_local! {
    static WORKBENCH: std::cell::RefCell<Option<std::rc::Rc<dyn Workbench>>> =
        const { std::cell::RefCell::new(None) };
}

/// Sets the workbench of the application. Call it on the main thread before the first window opens.
pub(crate) fn set(workbench: Box<dyn Workbench>) {
    WORKBENCH.with(|held| *held.borrow_mut() = Some(std::rc::Rc::from(workbench)));
}

/// The workbench of the application, or the error that names its absence. Call it on the main thread.
pub(crate) fn current() -> Result<std::rc::Rc<dyn Workbench>, String> {
    WORKBENCH
        .with(|held| held.borrow().clone())
        .ok_or_else(|| "the application gave the adapter no workbench".to_string())
}

#[cfg(test)]
#[path = "../tests/workbench/workbench_test.rs"]
mod workbench_test;
