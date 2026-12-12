use super::{DrawRequest, PageLayer, Viewport};
use serde_json::json;

/// A drawing that carries no style sheets text keeps the last one, so a layer document that loads later receives the whole content.
// contract: top-layer.page.content-keeps-the-style-sheets
#[test]
fn the_layer_keeps_the_style_sheets() {
    let mut layer = PageLayer::default();
    let viewport = Viewport { w: 800.0, h: 600.0 };
    layer.take(DrawRequest {
        revision: 1,
        css: Some("a{}".into()),
        viewport,
        parts: Some(json!([{"id": "toast 0"}])),
    });
    let got = layer.take(DrawRequest {
        revision: 2,
        css: None,
        viewport,
        parts: Some(json!([])),
    });
    assert_eq!(
        (got.revision, got.css.as_str(), got.parts, got.viewport),
        (2, "a{}", json!([]), viewport)
    );
}

/// A drawing without parts is the empty list, never null, which the layer document refuses.
// contract: top-layer.page.content-keeps-the-style-sheets
#[test]
fn the_parts_are_a_list() {
    let mut layer = PageLayer::default();
    let got = layer.take(DrawRequest {
        revision: 1,
        css: None,
        viewport: Viewport::default(),
        parts: None,
    });
    assert_eq!(got.parts, json!([]));
}

/// A window without a main page draws its own top layer, so the host states no `top-layer-ready` to its workbench, which has no
/// page that reads it (F2155).
// contract: top-layer.ready.page-hosts-only
#[test]
fn a_window_without_a_main_page_gets_no_top_layer_ready() {
    let app = crate::test_framework::application_without_main_page();
    let (events, received) = std::sync::mpsc::channel();
    let window = app.window_of(std::sync::Arc::new(
        crate::test_framework::FixtureFrontend::with_events("workbench-probe", events),
    ));
    super::ready(&window).expect("the ready of a window without a main page");
    assert_eq!(
        received.try_recv().map(|(name, _)| name),
        Err(std::sync::mpsc::TryRecvError::Empty),
        "the workbench gets no top-layer-ready"
    );
}
