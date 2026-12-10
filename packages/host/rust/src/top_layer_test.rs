//! The top layer of a window ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)), by the cases of
//! `docs/spec/cases/top-layer.json` that the Go host reads too.

use super::{
    Layer, State, Status, TopLayerItem, apply, check, close, hit, owner, platform_of, status,
    window_status,
};
use crate::platform::{Handle, TopLayerPlatform};
use crate::surfaces::Rect;
use serde_json::Value;
use std::cell::RefCell;

/// The file of the shared cases.
fn cases() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/top-layer.json"
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("top-layer.json is readable"))
            .expect("top-layer.json is JSON");
    for list in ["checks", "hits", "lifecycles"] {
        assert!(
            !file[list].as_array().expect("a list of cases").is_empty(),
            "the cases hold no {list}"
        );
    }
    file
}

/// The items of a case.
fn items(value: &Value) -> Vec<TopLayerItem> {
    serde_json::from_value(value.clone()).expect("the items of a case")
}

// The items of each check case are accepted or refused with the text of the case.
// contract: surfaces.top-layer.items-are-checked-before-layout
#[test]
fn the_top_layer_checks() {
    let mut failures = Vec::new();
    for case in cases()["checks"].as_array().expect("checks") {
        let name = case["name"].as_str().expect("a name");
        let got = check(&items(&case["items"]));
        match (case["error"].as_str(), &got) {
            (None, Ok(())) => {}
            (Some(text), Err(error)) if error == text => {}
            (want, _) => failures.push(format!("{name}: got {got:?}, want {want:?}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// A rectangle or a radius that is not finite, which JSON cannot carry, is refused as the spec states.
// contract: surfaces.top-layer.items-are-checked-before-layout
#[test]
fn the_top_layer_refuses_numbers_that_are_not_finite() {
    let item = |rect: Rect, radius: f64| TopLayerItem {
        id: "a".into(),
        rect,
        radius,
        input: None,
    };
    let square = Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    for (item, want) in [
        (
            item(
                Rect {
                    x: f64::NAN,
                    ..square
                },
                0.0,
            ),
            r#"top layer item "a" geometry must contain finite numbers"#,
        ),
        (
            item(
                Rect {
                    w: f64::INFINITY,
                    ..square
                },
                0.0,
            ),
            r#"top layer item "a" geometry must contain finite numbers"#,
        ),
        (
            item(square, f64::INFINITY),
            r#"top layer item "a" radius +Inf is not a finite number from 0"#,
        ),
    ] {
        assert_eq!(check(&[item]), Err(want.to_string()));
    }
}

// A point goes to the top layer only inside one of its items.
// contract: surfaces.top-layer.hit-inside-items-only
#[test]
fn the_top_layer_hits() {
    let mut failures = Vec::new();
    for case in cases()["hits"].as_array().expect("hits") {
        let name = case["name"].as_str().expect("a name");
        let (x, y) = (
            case["point"]["x"].as_f64().expect("x"),
            case["point"]["y"].as_f64().expect("y"),
        );
        let want = case["top"].as_bool().expect("top");
        let got = hit(&items(&case["items"]), x, y);
        if got != want {
            failures.push(format!(
                "{name}: ({x}, {y}) goes to the top layer: {got}, want {want}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// host.hit of a point that goes to the top layer answers the workbench of the top layer, and every other point answers as
// without the top layer.
// contract: surfaces.top-layer.hit-names-the-layer
#[test]
fn the_hit_names_the_top_layer() {
    let platform = Calls::new(true, false);
    let mut failures = Vec::new();
    for case in cases()["hits"].as_array().expect("hits") {
        let name = case["name"].as_str().expect("a name");
        let (x, y) = (
            case["point"]["x"].as_f64().expect("x"),
            case["point"]["y"].as_f64().expect("y"),
        );
        let layer = Layer::default();
        apply(&layer, &platform, 7, &items(&case["items"])).expect("the request applies");
        let want = case["top"]
            .as_bool()
            .expect("top")
            .then(|| serde_json::json!({"kind": "workbench", "topLayer": true}));
        let got = owner(&layer, &platform, x, y);
        if got != want {
            failures.push(format!("{name}: ({x}, {y}) answers {got:?}, want {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A platform whose layer draws its items from the origin (0, 24) of the window, as the Linux layer below the menu bar does.
struct Shifted(Calls);

impl TopLayerPlatform for Shifted {
    fn create_top_layer(&self, window: Handle) -> Result<Handle, String> {
        self.0.create_top_layer(window)
    }
    fn set_top_layer_items(&self, layer: Handle, items: &[TopLayerItem]) -> Result<(), String> {
        self.0.set_top_layer_items(layer, items)
    }
    fn top_layer_blended(&self, layer: Handle) -> bool {
        self.0.top_layer_blended(layer)
    }
    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String> {
        self.0.destroy_top_layer(layer)
    }
    fn top_layer_origin(&self, _layer: Handle) -> (f64, f64) {
        (0.0, 24.0)
    }
}

// host.hit takes its point in window coordinates and the layer draws its items from the origin that the platform names, so the
// hit reads the items from that origin: a point at the bottom of an item that the layer draws 24 points lower goes to it, and
// a point above the drawn item passes.
// contract: surfaces.top-layer.hit-names-the-layer
#[test]
fn the_hit_reads_the_items_from_the_origin_of_the_layer() {
    let platform = Shifted(Calls::new(true, false));
    let layer = Layer::default();
    let card = TopLayerItem {
        id: "card".into(),
        rect: Rect {
            x: 100.0,
            y: 0.0,
            w: 200.0,
            h: 40.0,
        },
        radius: 0.0,
        input: None,
    };
    apply(&layer, &platform, 7, &[card]).expect("the request applies");
    let top = Some(serde_json::json!({"kind": "workbench", "topLayer": true}));
    assert_eq!(
        owner(&layer, &platform, 150.0, 60.0),
        top,
        "the bottom of the drawn item"
    );
    assert_eq!(
        owner(&layer, &platform, 150.0, 10.0),
        None,
        "above the drawn item"
    );
}

// The first request that holds an item creates the top layer, and every later request keeps it.
// contract: surfaces.top-layer.created-once-and-kept
#[test]
fn the_top_layer_lifecycles() {
    let mut failures = Vec::new();
    for case in cases()["lifecycles"].as_array().expect("lifecycles") {
        let name = case["name"].as_str().expect("a name");
        let mut state = State::default();
        for (i, request) in case["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .enumerate()
        {
            let request = items(request);
            let count = request.len();
            let creates = state.apply(request);
            let (want_creates, want_exists) = (
                case["creates"][i].as_bool().expect("creates"),
                case["exists"][i].as_bool().expect("exists"),
            );
            if creates != want_creates || state.exists != want_exists || state.items.len() != count
            {
                failures.push(format!(
                    "{name}: request {i} creates {creates}, exists {}, holds {} items; want {want_creates}, {want_exists}, {count}",
                    state.exists,
                    state.items.len()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Records the top layer operations of the platform in their order, and answers blended with the flag it holds.
struct Calls {
    blended: bool,
    refuse: bool,
    calls: RefCell<Vec<String>>,
}

const LAYER: Handle = 0x51;

impl Calls {
    fn new(blended: bool, refuse: bool) -> Self {
        Self {
            blended,
            refuse,
            calls: RefCell::new(Vec::new()),
        }
    }
}

impl TopLayerPlatform for Calls {
    fn create_top_layer(&self, window: Handle) -> Result<Handle, String> {
        if self.refuse {
            return Err("the platform draws no native top layer".into());
        }
        self.calls.borrow_mut().push(format!("create {window}"));
        Ok(LAYER)
    }
    fn set_top_layer_items(&self, layer: Handle, items: &[TopLayerItem]) -> Result<(), String> {
        let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        self.calls
            .borrow_mut()
            .push(format!("items {} {ids:?}", layer == LAYER));
        Ok(())
    }
    fn top_layer_blended(&self, layer: Handle) -> bool {
        layer == LAYER && self.blended
    }
    fn destroy_top_layer(&self, layer: Handle) -> Result<(), String> {
        self.calls
            .borrow_mut()
            .push(format!("destroy {}", layer == LAYER));
        Ok(())
    }
}

// The transaction of each request of a lifecycle creates the native layer only when the request creates the top layer, gives
// the layer the items of every request once it exists, an empty list included, and the close of the window destroys it once.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_top_layer_applies() {
    let mut failures = Vec::new();
    for case in cases()["lifecycles"].as_array().expect("lifecycles") {
        let name = case["name"].as_str().expect("a name");
        let platform = Calls::new(false, false);
        let layer = Layer::default();
        let mut want = Vec::new();
        for (i, request) in case["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .enumerate()
        {
            let request = items(request);
            let ids: Vec<&str> = request.iter().map(|item| item.id.as_str()).collect();
            if case["creates"][i].as_bool().expect("creates") {
                want.push("create 7".to_string());
            }
            if case["exists"][i].as_bool().expect("exists") {
                want.push(format!("items true {ids:?}"));
            }
            apply(&layer, &platform, 7, &request).expect("the request applies");
        }
        close(&layer, &platform);
        close(&layer, &platform);
        let exists = case["exists"].as_array().expect("exists");
        if exists.last().and_then(Value::as_bool) == Some(true) {
            want.push("destroy true".to_string());
        }
        let calls = platform.calls.borrow().clone();
        if calls != want {
            failures.push(format!("{name}: calls {calls:?}, want {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// The status states every item with the input false of an item of no input, and the input area of the layer holds only the
// items that take input, which the hit test or the input region of a platform takes (docs/spec/native-surfaces.md#top-layer).
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn the_input_area_holds_the_items_that_take_input() {
    let platform = Calls::new(true, false);
    let layer = Layer::default();
    let request = items(&serde_json::json!([
        {"id": "menu", "rect": {"x": 1, "y": 2, "w": 30, "h": 40}, "radius": 4},
        {"id": "drop", "rect": {"x": 50, "y": 60, "w": 70, "h": 80}, "radius": 8, "input": false},
        {"id": "ghost", "rect": {"x": 55, "y": 65, "w": 10, "h": 10}, "radius": 2, "input": true}
    ]));
    apply(&layer, &platform, 7, &request).expect("the request applies");
    let area: Vec<String> = super::input_area(&request)
        .into_iter()
        .map(|item| item.id)
        .collect();
    assert_eq!(area, ["menu", "ghost"]);
    assert_eq!(
        serde_json::to_value(status(&layer, &platform)).expect("JSON"),
        serde_json::json!({"items": [
            {"id": "menu", "rect": {"x": 1.0, "y": 2.0, "w": 30.0, "h": 40.0}, "radius": 4.0},
            {"id": "drop", "rect": {"x": 50.0, "y": 60.0, "w": 70.0, "h": 80.0}, "radius": 8.0, "input": false},
            {"id": "ghost", "rect": {"x": 55.0, "y": 65.0, "w": 10.0, "h": 10.0}, "radius": 2.0}
        ], "blended": true})
    );
}

// A creation that the platform refuses is the error of the transaction, and the top layer does not exist after it.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_refused_top_layer_is_the_error_of_the_transaction() {
    let platform = Calls::new(false, true);
    let layer = Layer::default();
    let item = items(
        &serde_json::json!([{"id": "dialog", "rect": {"x": 0, "y": 0, "w": 10, "h": 10}, "radius": 0}]),
    );
    assert_eq!(
        apply(&layer, &platform, 7, &item),
        Err("top layer: the platform draws no native top layer".to_string())
    );
    assert_eq!(
        serde_json::to_value(status(&layer, &platform)).expect("JSON"),
        Value::Null
    );
}

// The status of a window states null before the top layer exists, and then the items of the last applied request and
// whether the platform shows the alpha of the layer.
// contract: surfaces.top-layer.status-states-the-layer
#[test]
fn the_top_layer_status() {
    let platform = Calls::new(true, false);
    let layer = Layer::default();
    assert_eq!(
        serde_json::to_value(status(&layer, &platform)).expect("JSON"),
        Value::Null
    );
    let item = serde_json::json!({"id": "dialog", "rect": {"x": 1.0, "y": 2.0, "w": 30.0, "h": 40.0}, "radius": 8.0});
    for (request, want) in [
        (
            serde_json::json!([item.clone()]),
            serde_json::json!({"items": [item], "blended": true}),
        ),
        (
            serde_json::json!([]),
            serde_json::json!({"items": [], "blended": true}),
        ),
    ] {
        apply(&layer, &platform, 7, &items(&request)).expect("the request applies");
        assert_eq!(
            serde_json::to_value(status(&layer, &platform)).expect("JSON"),
            want
        );
    }
}

// The status of a window whose frontend states its own top layer, as the mygo workbench does, states that top layer and not
// the host's: the stated layer, or null before the frontend's layer exists, even when the host holds one.
// contract: surfaces.top-layer.status-of-the-workbench
#[test]
fn the_top_layer_status_of_the_workbench() {
    let platform = Calls::new(true, false);
    let layer = Layer::default();
    let host = serde_json::json!([{"id": "dialog", "rect": {"x": 1.0, "y": 2.0, "w": 30.0, "h": 40.0}, "radius": 8.0}]);
    apply(&layer, &platform, 7, &items(&host)).expect("the request applies");
    let cover = serde_json::json!([{"id": "cover 0.0", "rect": {"x": 0.0, "y": 0.0, "w": 5.0, "h": 6.0}, "radius": 0.0}]);
    let own = Status {
        items: items(&cover),
        blended: true,
    };
    assert_eq!(
        serde_json::to_value(window_status(Some(Some(own)), &layer, &platform)).expect("JSON"),
        serde_json::json!({"items": cover, "blended": true})
    );
    assert_eq!(
        serde_json::to_value(window_status(Some(None), &layer, &platform)).expect("JSON"),
        Value::Null
    );
    assert_eq!(
        serde_json::to_value(window_status(None, &layer, &platform)).expect("JSON"),
        serde_json::json!({"items": host, "blended": true})
    );
}

// A framework that draws the top layer itself takes the place of the platform: the transaction creates and fills its layer,
// and the platform is not called; without a provider the platform is.
// contract: surfaces.top-layer.platform-layer-follows-the-items
#[test]
fn a_provided_top_layer_takes_the_place_of_the_platform() {
    let platform = Calls::new(false, true);
    let provider = Calls::new(true, false);
    let layer = Layer::default();
    let item = items(
        &serde_json::json!([{"id": "dialog", "rect": {"x": 0, "y": 0, "w": 10, "h": 10}, "radius": 0}]),
    );
    let chosen = platform_of(Some(&provider), &platform);
    apply(&layer, chosen, 7, &item).expect("the provider creates the layer");
    assert_eq!(
        provider.calls.borrow().clone(),
        vec![
            "create 7".to_string(),
            "items true [\"dialog\"]".to_string()
        ]
    );
    assert!(platform.calls.borrow().is_empty());
    assert_eq!(
        serde_json::to_value(status(&layer, chosen)).expect("JSON")["blended"],
        Value::Bool(true)
    );
    assert_eq!(
        apply(&Layer::default(), platform_of(None, &platform), 7, &item),
        Err("top layer: the platform draws no native top layer".to_string())
    );
}
