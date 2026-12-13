//! The gpuikit replay of the shared placement cases of a spec surface (docs/spec/cases/spec-layout.json, F2183): each case is seated as
//! the window seats the active tab of a card, the drawn tree in the generated root CardSpecSurface in the card body of a column card
//! of the case size (Shell::spec_draw, cards.rs), and each
//! named node must stand at the rect of its case within the tolerance. The page and mygo replay the same file.

#[path = "support/fonts.rs"]
mod fonts;

use std::{collections::BTreeMap, rc::Rc};

use gpui_kit::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window,
    div, px,
};
use serde_json::{Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::{
    binder::Binder,
    components::{FrameLook, Palette, read_font_families, take_draw_errors},
    components_binder::Root,
    components_cards::CardBody,
    components_spec::{SpecDispatcher, SpecPress},
    components_spec_kinds::generated_spec_kinds,
    components_spec_place::{SpecRects, spec_lengths},
    spec_host::spec_root,
    spec_surface::{SpecDrawn, SpecSurface},
};

const CASES: &str = include_str!("../../../docs/spec/cases/spec-layout.json");

fn look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").unwrap(),
        size: 13.,
        frame: 1.,
    }
}

/// SpecSeat draws a spec surface as the card body of a column card of w by h at the origin of the window.
struct SpecSeat {
    binder: Rc<Binder>,
    surface: SpecSurface,
    dispatcher: SpecDispatcher,
    rects: SpecRects,
    w: f32,
    h: f32,
}

impl Render for SpecSeat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = self.surface.tree();
        let drawn = self.dispatcher.draw("tab-1", &tree, window, cx);
        // The layout engine places the drawn tree in the generated root of a spec surface, as Shell::spec_draw seats it.
        Root::new(self.binder.clone()).child(
            div()
                .w(px(self.w))
                .h(px(self.h))
                .flex()
                .flex_col()
                .child(CardBody::new().child(spec_root(drawn, tree, look(), self.rects.clone()))),
        )
    }
}

/// key is the key of a rect [x, y, w, h]: x, y, w, h, right, bottom or centerX.
fn key(rect: [f32; 4], key: &str) -> f32 {
    match key {
        "x" => rect[0],
        "y" => rect[1],
        "w" => rect[2],
        "h" => rect[3],
        "right" => rect[0] + rect[2],
        "bottom" => rect[1] + rect[3],
        "centerX" => rect[0] + rect[2] / 2.,
        other => panic!("no rect key {other}"),
    }
}

/// rects draws spec in a seat of size and returns the rect of each named element, the first of each name.
fn rects(
    app: &mut TestAppContext,
    spec: &Value,
    w: f32,
    h: f32,
) -> (BTreeMap<String, [f32; 4]>, SpecRects) {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    let mut surface =
        SpecSurface::new("probe", "tab-1", &spec.to_string(), DEFAULT_UI_CAPS).unwrap();
    surface.offer(
        "ui.state",
        json!({"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}),
        Box::new(|_| {}),
    );
    surface.frame();
    let press = SpecPress::new(|_, _, _, _, _, _| {});
    let rects = SpecRects::default();
    let dispatcher = SpecDispatcher::new(
        "gpuikit",
        Rc::new(|_| {}),
        vec![generated_spec_kinds(binder.clone(), look(), press)],
    )
    .placed(rects.clone());
    let (_, cx): (_, &mut VisualTestContext) = app.add_window_view({
        let (binder, rects) = (binder.clone(), rects.clone());
        move |_, _| SpecSeat {
            binder,
            surface,
            dispatcher,
            rects,
            w,
            h,
        }
    });
    // The first frame gives the root its seat and the leaves their sizes, the next frames place the tree at the rects of the engine.
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    let mut out = BTreeMap::new();
    for element in binder.tree() {
        if let Some(bounds) = element.bounds {
            out.entry(element.name.to_string()).or_insert([
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            ]);
        }
    }
    (out, rects)
}

/// Refused draws a root whose tree holds a kind that the kinds table lacks.
struct Refused {
    tree: Vec<SpecDrawn>,
    rects: SpecRects,
}

impl Render for Refused {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let none: Vec<gpui_kit::AnyElement> = Vec::new();
        div().w(px(100.)).h(px(50.)).child(spec_root(
            none,
            self.tree.clone(),
            look(),
            self.rects.clone(),
        ))
    }
}

/// A tree that the engine refuses stands in core.ui.layout with its error, and the error is queued for the log (host.error) in that frame.
#[gpui_kit::test]
fn a_refusal_of_the_layout_engine_is_recorded(app: &mut TestAppContext) {
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let spec = json!({"kind": "Column", "children": [{"kind": "Text", "props": {"text": "a"}}]});
    let mut surface =
        SpecSurface::new("probe", "tab-1", &spec.to_string(), DEFAULT_UI_CAPS).unwrap();
    surface.offer(
        "ui.state",
        json!({"surface": "tab-1", "revision": 1, "state": {}, "lists": {}}),
        Box::new(|_| {}),
    );
    surface.frame();
    let mut tree = surface.tree();
    tree[0].kind = "NoKind".into();
    take_draw_errors();
    let rects = SpecRects::default();
    let (_, cx): (_, &mut VisualTestContext) = app.add_window_view({
        let rects = rects.clone();
        move |_, _| Refused { tree, rects }
    });
    cx.run_until_parked();
    let refusal = "0: kind NoKind has no layout";
    assert_eq!(
        take_draw_errors(),
        [format!("the layout engine of spec surfaces: {refusal}")]
    );
    let status = rects.status("tab-1").expect("the placement is recorded");
    assert_eq!(status["answer"], json!({"error": refusal}));
    assert_eq!(status["input"]["drawn"][0]["kind"], "NoKind");
}

/// The length of each token of the kinds table on gpuikit is the number of the shared drawn cases, which the page and mygo give too.
#[test]
fn the_spec_layout_lengths_are_those_of_the_cases() {
    let file: Value = serde_json::from_str(include_str!(
        "../../../docs/spec/cases/spec-layout-drawn.json"
    ))
    .unwrap();
    let want: BTreeMap<String, f32> = serde_json::from_value(file["lengths"].clone()).unwrap();
    assert_eq!(spec_lengths(look()), want);
}

#[gpui_kit::test]
fn the_spec_layout_cases_place_each_named_node(app: &mut TestAppContext) {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let tolerance = file["tolerance"].as_f64().unwrap() as f32;
    let mut failures = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let (w, h) = (
            case["size"]["w"].as_f64().unwrap() as f32,
            case["size"]["h"].as_f64().unwrap() as f32,
        );
        let (drawn, placed) = rects(app, &case["spec"], w, h);
        // Each box stands at the rect that the engine gave its path, exactly; the rects of each case go to
        // build/spec-layout/gpuikit-<case>.txt beside the page and mygo.
        let (engine, boxes) = (placed.rects(), placed.drawn());
        // core.ui.layout gives the input and the answer of this placement, and the engine answers that input the same again.
        let status = placed.status("tab-1").expect("the placement is recorded");
        let input: soksak_layout::DrawnInput =
            serde_json::from_value(status["input"].clone()).unwrap();
        let again = soksak_layout::solve_drawn(&input).unwrap();
        if json!(again) != status["answer"] || json!(boxes) != status["drawn"] {
            failures.push(format!("{name}: the status is not the placement: {status}"));
        }
        if engine.is_empty() {
            failures.push(format!("{name}: the engine placed no node"));
        }
        let mut lines = Vec::new();
        for (path, r) in &engine {
            let mut line = format!("{path:?} engine {} {} {} {}", r.x, r.y, r.w, r.h);
            if let Some(b) = boxes.get(path) {
                line += &format!(" gpuikit {} {} {} {}", b[0], b[1], b[2], b[3]);
                if *b != [r.x, r.y, r.w, r.h] {
                    failures.push(format!(
                        "{name}: {path} stands at {b:?}, the engine gives {} {} {} {}",
                        r.x, r.y, r.w, r.h
                    ));
                }
            }
            lines.push(line);
        }
        for path in boxes.keys().filter(|path| !engine.contains_key(*path)) {
            failures.push(format!(
                "{name}: {path} is drawn but not placed by the engine"
            ));
        }
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../build/spec-layout");
        std::fs::create_dir_all(folder).unwrap();
        let file = name.replace(' ', "-").replace([':', '/'], "");
        std::fs::write(
            format!("{folder}/gpuikit-{file}.txt"),
            lines.join("\n") + "\n",
        )
        .unwrap();
        for (node, want) in case["rects"].as_object().unwrap() {
            let Some(rect) = drawn.get(node) else {
                failures.push(format!("{name}: {node} is not drawn"));
                continue;
            };
            for (k, value) in want.as_object().unwrap() {
                let expected = match value {
                    Value::Number(n) => n.as_f64().unwrap() as f32,
                    reference => {
                        let other = reference["node"].as_str().unwrap();
                        let Some(base) = drawn.get(other) else {
                            failures.push(format!("{name}: {node} {k}: {other} is not drawn"));
                            continue;
                        };
                        key(*base, reference["key"].as_str().unwrap())
                            + reference["plus"].as_f64().unwrap_or_default() as f32 // default: a reference of no plus adds nothing
                    }
                };
                let got = key(*rect, k);
                if (got - expected).abs() > tolerance {
                    failures.push(format!(
                        "{name}: {node} {k} = {got}, want {expected} (rect {rect:?})"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
