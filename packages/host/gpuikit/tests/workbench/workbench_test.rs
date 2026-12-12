//! Tests of the workbench that the application gives the GPUI framework adapter.

use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::{self as gpui, AssetSource};
use soksak_host::framework as port;

use super::{Workbench, WorkbenchAssets, current, set};

struct TestIconAssets;

impl AssetSource for TestIconAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok((path == "icons/search.svg").then(|| Cow::Borrowed(&b"<svg/>"[..])))
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        Ok(vec![])
    }
}

// contract: gpuikit.workbench.assets-serve-the-workbench-source
#[test]
fn the_workbench_asset_source_serves_a_declared_icon() {
    let assets = WorkbenchAssets::new(Box::new(TestIconAssets));
    let icon = gpui::AssetSource::load(&assets, "icons/search.svg")
        .unwrap()
        .unwrap();
    assert_eq!(icon.as_ref(), b"<svg/>");
}

/// A workbench whose build refuses every window, which these tests never build.
struct RefusingWorkbench;

impl Workbench for RefusingWorkbench {
    fn assets(&self) -> WorkbenchAssets {
        WorkbenchAssets::new(Box::new(TestIconAssets))
    }

    fn build(
        &self,
        _window: &port::Window,
        _gpui_window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) -> Result<gpui::AnyView, String> {
        Err("the workbench of the test builds no window".to_string())
    }

    fn top_layer(
        &self,
        _window: &port::Window,
        _gpui_window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) -> Result<gpui::AnyView, String> {
        Err("the workbench of the test draws no top layer".to_string())
    }

    fn shown(&self, _window: &port::Window, _gpui_window: &mut gpui::Window, _cx: &mut gpui::App) {}

    fn start_failed(
        &self,
        _window: &port::Window,
        _error: String,
        _gpui_window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) {
    }

    fn close(&self, _window: &port::Window, _gpui_window: &mut gpui::Window, _cx: &mut gpui::App) {}

    fn emit(
        &self,
        _window: &port::Window,
        _name: &str,
        _payload: serde_json::Value,
        _gpui_window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) {
    }

    fn call(
        &self,
        _window: &port::Window,
        _script: &str,
        _gpui_window: &mut gpui::Window,
        _cx: &mut gpui::App,
    ) {
    }
}

// Before the application sets a workbench the adapter has none and names its absence; after the set each read returns the one
// workbench that the application gave. Each test runs on a thread of its own, whose workbench starts unset.
// contract: gpuikit.workbench.is-the-one-the-application-gave
#[test]
fn the_workbench_is_the_one_that_the_application_set() {
    assert_eq!(
        current().err(),
        Some("the application gave the adapter no workbench".to_string())
    );
    set(Box::new(RefusingWorkbench));
    let first = current().expect("the set workbench is current");
    let second = current().expect("the set workbench stays current");
    assert!(
        Rc::ptr_eq(&first, &second),
        "each read returns the one workbench"
    );
}
