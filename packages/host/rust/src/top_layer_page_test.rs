use super::{DrawRequest, PageLayer, Viewport};
use serde_json::json;

/// A drawing that carries no style sheets text keeps the last one, so a layer document that loads later receives the whole content.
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
