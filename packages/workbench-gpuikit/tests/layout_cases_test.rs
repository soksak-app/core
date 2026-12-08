//! The shared layout cases of `docs/spec/cases/layout` run against the layout model of the gpuikit workbench: each
//! case of each file is one named test.

mod support;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::layout::{
    card_data, device_grid,
    grid::{self, Grid},
    groups::{GroupOptions, GroupTree},
    head, outline, sidebars, spaces,
    state::{self, Axis},
    stored,
    targets::{DROP_EDGE, TargetOptions},
    tree, window_sidebars,
};
use support::cases::{Case, CaseFile, List, load};

/// Numbers of a returned value compare within this relative difference, as the case files state.
const RELATIVE: f64 = 1e-9;

fn main() {
    let arguments = Arguments::from_args();
    let mut trials = Vec::new();
    for (path, lists, shared, run) in FILES {
        match load(path, lists, shared) {
            Ok(file) => {
                let file = std::sync::Arc::new(file);
                for index in 0..file.cases.len() {
                    let file = file.clone();
                    let name = format!(
                        "{path}: {}: {}",
                        file.cases[index].list, file.cases[index].name
                    );
                    trials.push(Trial::test(name, move || {
                        run(&file, &file.cases[index]).map_err(Failed::from)
                    }));
                }
            }
            Err(error) => trials.push(Trial::test(path.to_string(), move || {
                Err(Failed::from(error))
            })),
        }
    }
    trials.extend(invariant_trials());
    libtest_mimic::run(&arguments, trials).exit();
}

type Runner = fn(&CaseFile, &Case) -> Result<(), String>;

const FILES: &[(&str, &[List], &[&str], Runner)] = &[
    (
        "layout/head.json",
        &[
            List {
                name: "cases",
                fields: &["head", "returns"],
            },
            List {
                name: "drops",
                fields: &["tabs", "tab", "x", "returns"],
            },
            List {
                name: "rows",
                fields: &["tabs", "active", "fit", "kept", "returns"],
            },
        ],
        &[],
        run_head,
    ),
    (
        "layout/outline.json",
        &[List {
            name: "cases",
            fields: &["rects", "options", "returns"],
        }],
        &[],
        run_outline,
    ),
    (
        "layout/tree.json",
        &[List {
            name: "cases",
            fields: &["layout", "root"],
        }],
        &[],
        run_tree,
    ),
    (
        "layout/tabs.json",
        &[
            List {
                name: "cases",
                fields: &["card", "steps"],
            },
            List {
                name: "names",
                fields: &["tab", "reported", "modified", "returns"],
            },
        ],
        &[],
        run_tabs,
    ),
    (
        "layout/sidebars.json",
        &[
            List {
                name: "cases",
                fields: &["card", "sets", "steps"],
            },
            List {
                name: "present",
                fields: &[
                    "requested",
                    "rect",
                    "metrics",
                    "prefer",
                    "returns",
                    "throws",
                ],
            },
            List {
                name: "grid",
                fields: &["size", "ratio", "returns", "throws"],
            },
        ],
        &[],
        run_sidebars,
    ),
    (
        "layout/spaces.json",
        &[List {
            name: "cases",
            fields: &["project", "steps"],
        }],
        &[],
        run_spaces,
    ),
    (
        "layout/stored.json",
        &[List {
            name: "cases",
            fields: &["check", "layout", "records", "returns", "throws"],
        }],
        &["plugins"],
        run_stored,
    ),
    (
        "layout/grid.json",
        &[List {
            name: "cases",
            fields: &["options", "state", "steps", "throws"],
        }],
        &[],
        run_grid,
    ),
    (
        "layout/window-sidebars.json",
        &[List {
            name: "cases",
            fields: &[
                "state", "order", "sides", "shown", "records", "initial", "minimum", "returns",
                "cards", "keeps", "throws", "again",
            ],
        }],
        &["options", "minimum"],
        run_window_sidebars,
    ),
    (
        "layout/groups.json",
        &[List {
            name: "cases",
            fields: &["options", "layout", "steps", "throws"],
        }],
        &[],
        run_groups,
    ),
];

/// Whether `actual` is the value `expected`: the same members, the same items in order, and numbers within
/// `RELATIVE`.
fn same(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (
                a.as_f64().unwrap_or(f64::NAN),
                b.as_f64().unwrap_or(f64::NAN),
            );
            a == b || (a - b).abs() <= RELATIVE * a.abs().max(b.abs())
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| same(value, other)))
        }
        _ => actual == expected,
    }
}

/// Compares the result of one step or case with its `returns` and `throws`. A result without either is no value.
fn expect(
    what: &str,
    fields: &Map<String, Value>,
    result: Result<Option<Value>, String>,
) -> Result<(), String> {
    match (result, fields.get("throws")) {
        (Err(error), Some(Value::String(expected))) if error == *expected => Ok(()),
        (Err(error), Some(expected)) => Err(format!(
            "{what}: threw {error:?}, expected the refusal {expected}"
        )),
        (Err(error), None) => Err(format!("{what}: threw {error:?}")),
        (Ok(value), Some(expected)) => Err(format!(
            "{what}: returned {value:?}, expected the refusal {expected}"
        )),
        (Ok(value), None) => {
            let actual = value.unwrap_or(Value::Null);
            let expected = fields.get("returns").cloned().unwrap_or(Value::Null);
            if same(&actual, &expected) {
                Ok(())
            } else {
                Err(format!("{what}: returned {actual}, expected {expected}"))
            }
        }
    }
}

fn number(value: &Value, name: &str) -> Result<f64, String> {
    value
        .get(name)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("the case has no number {name}"))
}

fn text<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("{name} is not a string: {value}"))
}

fn arguments(step: &Map<String, Value>) -> Vec<Value> {
    step.get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn steps(case: &Case) -> Vec<Map<String, Value>> {
    case.fields["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect()
}

fn run_head(_: &CaseFile, case: &Case) -> Result<(), String> {
    if case.list == "rows" {
        return run_tab_row(case);
    }
    if case.list == "drops" {
        return run_strip_index(case);
    }
    let head = &case.fields["head"];
    let widths = head::HeadWidths {
        width: number(head, "width")?,
        padding_left: number(head, "paddingLeft")?,
        padding_right: number(head, "paddingRight")?,
        lead: number(head, "lead")?,
        overlays_width: number(head, "overlaysWidth")?,
        gap: number(head, "gap")?,
        tools_width: number(head, "toolsWidth")?,
        more_width: number(head, "moreWidth")?,
        kept_width: number(head, "keptWidth")?,
        tab_gap: number(head, "tabGap")?,
        tab_more_width: number(head, "tabMoreWidth")?,
        min_tab: number(head, "minTab")?,
        grab: number(head, "grab")?,
        tab_widths: head["tabWidths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect(),
    };
    let folded = head::fold(&widths);
    expect(
        "fold",
        &case.fields,
        Ok(Some(json!({
            "fit": folded.tabs.name(),
            "tools": folded.tools.name(),
            "overlays": folded.overlays.name(),
            "kept": folded.kept,
        }))),
    )
}

/// A case of the list `rows` of `head.json`: the tabs that a head shows and its chip `+N`.
fn run_tab_row(case: &Case) -> Result<(), String> {
    let tabs = case.fields["tabs"]
        .as_array()
        .ok_or("tabs is not a list")?
        .iter()
        .map(|tab| {
            Ok(head::HeadTab {
                id: text(&tab["id"], "id")?.to_string(),
                activity: tab["activity"].as_str().map(str::to_string),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let fit = match text(&case.fields["fit"], "fit")? {
        "strip" => head::TabsFit::Strip,
        "some" => head::TabsFit::Some,
        "one" => head::TabsFit::One,
        "ham" => head::TabsFit::Ham,
        other => return Err(format!("fit {other} is no stage")),
    };
    let kept = case.fields["kept"].as_u64().ok_or("kept is not a count")? as usize;
    let row = head::tab_row(&tabs, text(&case.fields["active"], "active")?, fit, kept);
    expect(
        "tabRow",
        &case.fields,
        Ok(Some(json!({
            "shown": row.shown,
            "more": row.more.map(|more| json!({"count": more.count, "alert": more.alert})),
        }))),
    )
}

/// A case of the list `drops` of `head.json`: the index at which a tab dropped at a point of a strip joins it.
fn run_strip_index(case: &Case) -> Result<(), String> {
    let tabs = case.fields["tabs"]
        .as_array()
        .ok_or("tabs is not a list")?
        .iter()
        .map(|tab| {
            let drawn = match &tab["drawn"] {
                Value::Null => None,
                drawn => Some(head::StripBox {
                    left: number(drawn, "left")?,
                    width: number(drawn, "width")?,
                }),
            };
            Ok(head::StripTab {
                id: text(&tab["id"], "id")?.to_string(),
                drawn,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let x = case.fields["x"].as_f64().ok_or("x is not a number")?;
    let index = head::strip_index(&tabs, text(&case.fields["tab"], "tab")?, x);
    expect("stripIndex", &case.fields, Ok(Some(json!(index))))
}

fn run_outline(_: &CaseFile, case: &Case) -> Result<(), String> {
    let rects = case.fields["rects"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|rect| {
            Ok(outline::Rect {
                x: number(rect, "x")?,
                y: number(rect, "y")?,
                w: number(rect, "w")?,
                h: number(rect, "h")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let options = &case.fields["options"];
    let shape = outline::outline(
        &rects,
        outline::OutlineOptions {
            pad: options.get("pad").and_then(Value::as_f64).unwrap_or(0.0),
            radius: options.get("radius").and_then(Value::as_f64),
            inset: options.get("inset").and_then(Value::as_f64).unwrap_or(0.0),
        },
    );
    let loops: Vec<Value> = shape
        .loops
        .iter()
        .map(|points| {
            Value::Array(
                points
                    .iter()
                    .map(|point| json!({"x": point.x, "y": point.y}))
                    .collect(),
            )
        })
        .collect();
    expect(
        "outline",
        &case.fields,
        Ok(Some(
            json!({"path": shape.path, "loops": loops, "corners": shape.corners, "sharp": shape.sharp}),
        )),
    )
}

// contract: layout.tree.one-tree-per-arrangement
fn run_tree(_: &CaseFile, case: &Case) -> Result<(), String> {
    let root = state::read_state(&case.fields["layout"])?;
    let tree = tree::content_tree(&root);
    let mut fields = Map::new();
    fields.insert("returns".into(), case.fields["root"].clone());
    expect("tree", &fields, Ok(tree))
}

fn run_tabs(_: &CaseFile, case: &Case) -> Result<(), String> {
    if case.list == "names" {
        let reported = case.fields["reported"].as_str();
        let modified = case.fields["modified"].as_bool().unwrap_or(false);
        let name = card_data::tab_name(&case.fields["tab"], reported, modified);
        return expect("tab name", &case.fields, Ok(Some(Value::String(name))));
    }
    let mut data = case.fields["card"]["data"].clone();
    for step in steps(case) {
        let call = step["call"].as_str().unwrap_or_default();
        let args = arguments(&step);
        let result = match call {
            "tabsOf" => Ok(Some(Value::Array(card_data::tabs_of(&data)))),
            "activeTab" => Ok(card_data::active_tab(&data)),
            "cardTextSize" => Ok(Some(json!(card_data::card_text_size(&data)))),
            "removeTab" => {
                card_data::remove_tab(&mut data, text(&args[0], "tab")?);
                Ok(None)
            }
            "settleActiveTab" => {
                card_data::settle_active_tab(&mut data);
                Ok(None)
            }
            "appendTab" => {
                card_data::append_tab(&mut data, args[0].clone());
                Ok(None)
            }
            "tabDescription" => Ok(card_data::tab_description(
                &data,
                text(&args[0], "tab")?,
                args[1].as_str(),
            )),
            "card" => Ok(Some(data.clone())),
            other => return Err(format!("unknown call {other}")),
        };
        expect(call, &step, result)?;
    }
    Ok(())
}

fn sizes(value: &Value) -> Result<sidebars::SidebarSizes, String> {
    Ok(sidebars::SidebarSizes {
        size: number(value, "size")?,
        min: number(value, "min")?,
        max: number(value, "max")?,
    })
}

fn linked(value: &Value) -> Option<&Value> {
    if value.is_null() { None } else { Some(value) }
}

fn run_sidebars(_: &CaseFile, case: &Case) -> Result<(), String> {
    match case.list.as_str() {
        "grid" => {
            let result = device_grid::on_device_grid(
                number(&Value::Object(case.fields.clone()), "size")?,
                number(&Value::Object(case.fields.clone()), "ratio")?,
            );
            expect("grid", &case.fields, result.map(|size| Some(json!(size))))
        }
        "present" => {
            let rect = &case.fields["rect"];
            let metrics = &case.fields["metrics"];
            let card = sidebars::CardMetrics {
                width: number(rect, "w")?,
                height: number(rect, "h")?,
                header: number(metrics, "header")?,
                footer: number(metrics, "footer")?,
                border: number(metrics, "border")?,
                divider: number(metrics, "divider")?,
                minimum_width: number(&metrics["minimum"], "width")?,
                minimum_height: number(&metrics["minimum"], "height")?,
                sidebar_minimum: number(metrics, "sidebarMinimum")?,
            };
            let empty = Map::new();
            let requested = case.fields["requested"].as_object().unwrap_or(&empty);
            let prefer = case.fields["prefer"].as_object().unwrap_or(&empty);
            let result = sidebars::present_sidebars(requested, card, prefer);
            expect(
                "present",
                &case.fields,
                result.map(|shown| Some(Value::Object(shown))),
            )
        }
        _ => {
            let id = case.fields["card"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let mut data = case.fields["card"]["data"].clone();
            let sets = case
                .fields
                .get("sets")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            for step in steps(case) {
                let call = step["call"].as_str().unwrap_or_default();
                let args = arguments(&step);
                let result = match call {
                    "card" => Ok(Some(data.clone())),
                    "effectiveSidebar" => sidebars::effective_sidebar(
                        &id,
                        &data,
                        text(&args[0], "side")?,
                        sizes(&args[1])?,
                        linked(&args[2]),
                        &sets,
                    ),
                    "resolveSidebarSet" => sidebars::resolve_sidebar_set(
                        &id,
                        &data,
                        text(&args[0], "side")?,
                        sizes(&args[1])?,
                        linked(&args[2]),
                        &sets,
                    ),
                    "setSidebar" => sidebars::set_sidebar(
                        &id,
                        &mut data,
                        text(&args[0], "side")?,
                        text(&args[1], "set")?,
                        &sets,
                    )
                    .map(|_| None),
                    "toggleSidebar" => sidebars::toggle_sidebar(
                        &id,
                        &mut data,
                        text(&args[0], "side")?,
                        sizes(&args[1])?,
                        linked(&args[2]),
                        &sets,
                        args[3].as_bool().unwrap_or(false),
                    )
                    .map(|_| None),
                    "sizeSidebar" => sidebars::size_sidebar(
                        &id,
                        &mut data,
                        text(&args[0], "side")?,
                        args[1].as_f64().ok_or("the size is no number")?,
                        sizes(&args[2])?,
                        linked(&args[3]),
                        &sets,
                    )
                    .map(|_| None),
                    other => return Err(format!("unknown call {other}")),
                };
                expect(call, &step, result)?;
            }
            Ok(())
        }
    }
}

fn run_spaces(_: &CaseFile, case: &Case) -> Result<(), String> {
    let mut project = case.fields["project"].clone();
    for step in steps(case) {
        let call = step["call"].as_str().unwrap_or_default();
        let args = arguments(&step);
        let result = match call {
            "project" => Ok(Some(project.clone())),
            "spaceIn" => spaces::space_in(&project, text(&args[0], "space")?).map(Some),
            "appendSpace" => Ok(Some(spaces::append_space(
                &mut project,
                text(&args[0], "space")?,
                args[1].clone(),
            ))),
            "closingSpace" => spaces::closing_space(&project, text(&args[0], "space")?),
            "removeSpace" => spaces::remove_space(&mut project, text(&args[0], "space")?),
            "renameSpace" => spaces::rename_space(
                &mut project,
                text(&args[0], "space")?,
                text(&args[1], "title")?,
            )
            .map(|_| None),
            "spaceTabIds" => spaces::space_tab_ids(&project).map(|ids| Some(json!(ids))),
            other => return Err(format!("unknown call {other}")),
        };
        expect(call, &step, result)?;
    }
    Ok(())
}

fn run_stored(file: &CaseFile, case: &Case) -> Result<(), String> {
    let plugins: Vec<stored::LoadedPlugin> = file.shared["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|plugin| stored::LoadedPlugin {
            id: plugin["id"].as_str().unwrap_or_default().to_string(),
            surface: plugin["surface"].as_bool().unwrap_or(false),
        })
        .collect();
    let result = match case.fields["check"].as_str() {
        Some("storedLayout") => {
            stored::check_stored_layout(&case.fields["layout"], &plugins).map(|_| None)
        }
        Some("windowSidebars") => stored::window_sidebar_records(&case.fields["records"]).map(Some),
        other => return Err(format!("unknown check {other:?}")),
    };
    expect("check", &case.fields, result)
}

fn rect_json(rect: outline::Rect) -> Value {
    json!({"x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h})
}

fn axis_of(value: &Value) -> Option<Axis> {
    value.as_str().and_then(Axis::parse)
}

fn line_of(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

/// Runs one call of a grid case: `get` and `set` read and write a property, any other call is the method of that
/// name.
fn grid_call(grid: &mut Grid, name: &str, args: &[Value]) -> Result<Option<Value>, String> {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let id = |i: usize| {
        args.get(i)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let some = |value: Value| Ok(Some(value));
    match name {
        "get" => match arg(0).as_str().unwrap_or_default() {
            "gap" => some(json!(grid.gap())),
            "minWidth" => some(json!(grid.min_width())),
            "minHeight" => some(json!(grid.min_height())),
            "grabSize" => some(json!(grid.grab_size())),
            "snapDistance" => some(json!(grid.snap_distance())),
            "snap" => some(json!(grid.snap())),
            "frames" => some(json!(grid.frames())),
            "width" => some(json!(grid.width())),
            "height" => some(json!(grid.height())),
            "cards" => some(Value::Array(
                grid.cards().iter().map(|card| card.to_json()).collect(),
            )),
            other => Err(format!("unknown property {other}")),
        },
        "set" => {
            let value = arg(1);
            let px = value.as_f64().unwrap_or(f64::NAN);
            match arg(0).as_str().unwrap_or_default() {
                "gap" => grid.set_gap(px)?,
                "minWidth" => grid.set_min_width(px)?,
                "minHeight" => grid.set_min_height(px)?,
                "grabSize" => grid.set_grab_size(px)?,
                "snapDistance" => grid.set_snap_distance(px)?,
                "snap" => grid.set_snap(&value)?,
                "frames" => grid.set_frames(&value)?,
                other => return Err(format!("unknown property {other}")),
            }
            Ok(None)
        }
        "toJSON" => some(grid.to_json()),
        "resize" => {
            grid.resize(line_of(&arg(0)), line_of(&arg(1)))?;
            Ok(None)
        }
        "rects" => some(Value::Object(
            grid.rects()
                .into_iter()
                .map(|(id, rect)| (id, rect_json(rect)))
                .collect(),
        )),
        "rect" => Ok(grid.rect(&id(0)).map(rect_json)),
        "card" => Ok(grid.card(&id(0)).map(|card| card.to_json())),
        "rules" => some(Value::Array(grid.rules())),
        "dividers" => some(Value::Array(grid.dividers())),
        "lines" => some(json!(
            axis_of(&arg(0))
                .map(|axis| grid.lines(axis))
                .unwrap_or_default()
        )),
        "cardsCrossing" => some(Value::Array(match axis_of(&arg(0)) {
            Some(axis) => grid
                .cards_crossing(axis, arg(1).as_u64().unwrap_or(0) as usize)
                .iter()
                .map(|card| card.to_json())
                .collect(),
            None => Vec::new(),
        })),
        "hasBoundary" => {
            some(json!(axis_of(&arg(0)).is_some_and(|axis| {
                grid.has_boundary(axis, line_of(&arg(1)))
            })))
        }
        "boundaryPos" => {
            some(json!(axis_of(&arg(0)).map_or(0.0, |axis| {
                grid.boundary_pos(axis, line_of(&arg(1)))
            })))
        }
        "boundaryRange" => some(json!(axis_of(&arg(0)).map_or([0.0, 0.0], |axis| {
            grid.boundary_range(axis, line_of(&arg(1)))
        }))),
        "moveBoundary" => some(json!(axis_of(&arg(0)).map_or(0.0, |axis| {
            grid.move_boundary(
                axis,
                line_of(&arg(1)),
                line_of(&arg(2)),
                arg(3).as_bool().unwrap_or(true),
            )
        }))),
        "centerBoundary" => {
            some(json!(axis_of(&arg(0)).map_or(0.0, |axis| {
                grid.center_boundary(axis, line_of(&arg(1)))
            })))
        }
        "canClose" => some(json!(grid.can_close(&id(0)))),
        "close" => some(json!(grid.close(&id(0)))),
        "canSplit" => some(json!(grid.can_split(&id(0), axis_of(&arg(1))))),
        "split" => grid
            .split(&id(0), &plain(&arg(1)), &arg(2))
            .map(|id| Some(json!(id))),
        "splitToward" => grid
            .split_toward(&id(0), &plain(&arg(1)), &arg(2))
            .map(|id| Some(json!(id))),
        "canMove" => some(json!(grid.can_move(&id(0), &id(1), &plain(&arg(2))))),
        "move" => some(json!(grid.move_card(&id(0), &id(1), &plain(&arg(2))))),
        "standings" => some(json!(
            axis_of(&arg(0))
                .map(|axis| grid.standings(axis))
                .unwrap_or_default()
        )),
        "canInsertAt" => {
            some(json!(axis_of(&arg(0)).is_some_and(|axis| {
                grid.can_insert_at(axis, line_of(&arg(1)))
            })))
        }
        "insertAt" => Ok(axis_of(&arg(0))
            .and_then(|axis| grid.insert_at(axis, line_of(&arg(1)), &arg(2)))
            .map(Value::String)),
        "moveTo" => some(json!(axis_of(&arg(1)).is_some_and(|axis| grid.move_to(
            &id(0),
            axis,
            line_of(&arg(2))
        )))),
        "setData" => some(json!(grid.set_data(&id(0), arg(1)))),
        "setFixed" => some(json!(
            grid.set_fixed(&id(0), arg(1).as_bool().unwrap_or(false))
        )),
        "setSize" => some(json!(grid.set_size(
            &id(0),
            axis_of(&arg(1)),
            match arg(2) {
                Value::Null => None,
                other => Some(other.as_f64().unwrap_or(f64::NAN)),
            }
        ))),
        "zoneAt" => grid.zone_at(line_of(&arg(0)), line_of(&arg(1)), &arg(2)),
        "even" => grid.even().map(|_| None),
        "arrange" => grid.arrange(&arg(0), &arg(1)).map(|done| Some(json!(done))),
        "setHeads" => grid
            .set_heads(arg(0).as_object().unwrap_or(&Map::new()))
            .map(|_| None),
        "headsAbove" => grid.heads_above(&id(0)).map(|px| Some(json!(px))),
        "insert" => grid
            .insert(
                &grid::target_of(&arg(0)),
                &plain(&arg(1)),
                &grid::node_of(&arg(2))?,
            )
            .map(|id| Some(json!(id))),
        "withdraw" => grid.withdraw(&id(0)).map(|node| Some(node.to_json())),
        "exchange" => grid.exchange(&id(0), &id(1)).map(|_| None),
        "group" => {
            let init = arg(3);
            grid.group(
                &id(0),
                &plain(&arg(1)),
                &grid::node_of(&arg(2))?,
                init.get("box").and_then(Value::as_str).unwrap_or_default(),
                init.get("data").cloned(),
                init.get("head").and_then(Value::as_f64).unwrap_or(f64::NAN),
            )
            .map(|_| None)
        }
        "unwrap" => grid.unwrap(&id(0)).map(|_| None),
        "vacates" => some(json!(grid.vacates(
            &id(0),
            &grid::target_of(&arg(1)),
            &plain(&arg(2))
        ))),
        "vacatedSlot" => {
            let (target, side) = grid.vacated_slot(&id(0));
            let target = if target.len() == 1 {
                json!(target[0])
            } else {
                json!(target)
            };
            some(json!({"target": target, "side": side}))
        }
        other => Err(format!("unknown call {other}")),
    }
}

/// The text of an argument as the layout reads a name: a string as it is, another value as its JSON text.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn run_grid(_: &CaseFile, case: &Case) -> Result<(), String> {
    let made = Grid::new(
        case.fields.get("state"),
        case.fields.get("options").unwrap_or(&Value::Null),
    );
    let mut grid = match (made, case.fields.get("throws")) {
        (Err(error), Some(_)) => return expect("the construction", &case.fields, Err(error)),
        (made, Some(_)) => {
            return expect("the construction", &case.fields, made.map(|_| None));
        }
        (made, None) => made?,
    };
    for (i, step) in steps(case).into_iter().enumerate() {
        let call = step["call"].as_str().unwrap_or_default().to_string();
        let result = grid_call(&mut grid, &call, &arguments(&step));
        expect(&format!("step {} {call}", i + 1), &step, result)?;
    }
    Ok(())
}

fn names(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn run_window_sidebars(file: &CaseFile, case: &Case) -> Result<(), String> {
    let fields = &case.fields;
    let mut grid = Grid::new(fields.get("state"), &file.shared["options"])?;
    let mut records = fields
        .get("records")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let initial = fields
        .get("initial")
        .and_then(Value::as_f64)
        .unwrap_or(f64::NAN);
    let minimum = fields
        .get("minimum")
        .or_else(|| file.shared.get("minimum"))
        .and_then(Value::as_f64)
        .ok_or("the case has no number minimum")?;
    let arrange = |grid: &mut Grid, records: &mut Map<String, Value>| {
        window_sidebars::arrange_window_sidebars(
            grid,
            &names(fields.get("order")),
            &names(fields.get("sides")),
            &names(fields.get("shown")),
            records,
            initial,
            minimum,
        )
    };
    let changed = arrange(&mut grid, &mut records).map(|changed| Some(json!(changed)));
    expect("the arrangement", fields, changed)?;
    // A refusal that leaves the other sides standing gives the plane and the records after it.
    if fields.contains_key("throws") && !fields.contains_key("cards") {
        return Ok(());
    }
    if let Some(again) = fields.get("again") {
        let mut want = Map::new();
        want.insert("returns".into(), again.clone());
        let changed = arrange(&mut grid, &mut records).map(|changed| Some(json!(changed)));
        expect("the second arrangement", &want, changed)?;
    }
    let mut cards: Vec<Value> = grid
        .cards()
        .iter()
        .map(|card| {
            json!({"id": card.id, "c0": card.c0, "c1": card.c1, "r0": card.r0, "r1": card.r1, "fixed": card.fixed})
        })
        .collect();
    cards.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let mut want = Map::new();
    want.insert("returns".into(), fields["cards"].clone());
    expect("the cards", &want, Ok(Some(Value::Array(cards))))?;
    want.insert("returns".into(), fields["keeps"].clone());
    expect("the records", &want, Ok(Some(Value::Object(records))))
}

/// The options of a case of `groups.json` that its runner reads.
const GROUP_OPTIONS: [&str; 9] = [
    "gap",
    "minWidth",
    "minHeight",
    "head",
    "width",
    "height",
    "band",
    "bandMargin",
    "strip",
];

/// The members of the arguments of a step of `groups.json` that its runner reads.
const GROUP_ARGUMENTS: [&str; 14] = [
    "card", "side", "group", "name", "target", "arrange", "axis", "line", "position", "x", "y",
    "moving", "points", "grip",
];

/// A string argument of a step of `groups.json`.
fn word<'a>(args: &'a Map<String, Value>, name: &str) -> Result<&'a str, String> {
    args.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("the step has no string {name}"))
}

/// Runs one step of a case of `groups.json` on the tree.
fn group_call(
    tree: &mut GroupTree,
    call: &str,
    args: &Map<String, Value>,
    targets: &TargetOptions,
) -> Result<Option<Value>, String> {
    let some = |value: Value| Ok(Some(value));
    let measures = Value::Object(args.clone());
    match call {
        "create" => {
            let (group, card) = tree.create(word(args, "card")?, word(args, "side")?)?;
            some(json!({"group": group, "card": card}))
        }
        "split" => some(json!({"card": tree.split(word(args, "card")?, word(args, "side")?)?})),
        "add" => some(json!({"card": tree.add(word(args, "group")?)?})),
        "close" => tree
            .close(word(args, "card")?)
            .map(|_| Some(json!({"closed": true}))),
        "dissolve" => tree
            .dissolve(word(args, "group")?)
            .map(|_| Some(json!({"dissolved": true}))),
        "rename" => {
            let group = word(args, "group")?;
            let name = tree.rename(group, word(args, "name")?)?;
            some(json!({"group": group, "name": name}))
        }
        "leader" => {
            let card = word(args, "card")?;
            let group = tree.lead(card)?;
            some(json!({"card": card, "group": group}))
        }
        "move" => {
            let card = word(args, "card")?;
            let target = grid::target_of(args.get("target").unwrap_or(&Value::Null));
            tree.move_card(card, &target, word(args, "side")?)?;
            some(json!({"card": card}))
        }
        "balance" => tree
            .balance(
                args.get("arrange")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            )
            .map(|_| None),
        "boundary" => {
            let axis = Axis::parse(word(args, "axis")?).ok_or("the step has no axis")?;
            let at = tree.move_boundary(
                axis,
                number(&measures, "line")?,
                number(&measures, "position")?,
            );
            some(json!({"position": at}))
        }
        "grid" => some(json!({
            "xs": tree.grid().lines(Axis::X),
            "ys": tree.grid().lines(Axis::Y),
            "cards": tree.grid().cards().iter().map(|card| json!({
                "id": card.id, "c0": card.c0, "c1": card.c1, "r0": card.r0, "r1": card.r1, "fixed": card.fixed,
            })).collect::<Vec<_>>(),
        })),
        "stored" => some(tree.stored()),
        "rect" => Ok(tree.rect(word(args, "card")?).map(rect_json)),
        "path" => Ok(tree.path(word(args, "card")?)),
        "level" => Ok(tree.level(word(args, "card")?).map(|level| json!(level))),
        "fullscreen" => {
            let area = outline::Rect {
                x: 0.,
                y: 0.,
                w: tree.grid().width(),
                h: tree.grid().height(),
            };
            Ok(tree.fullscreen(word(args, "group")?, area).map(|rects| {
                Value::Object(
                    rects
                        .into_iter()
                        .map(|(id, rect)| (id, rect_json(rect)))
                        .collect(),
                )
            }))
        }
        "dividers" => some(Value::Array(
            tree.drawn_dividers(number(&measures, "grip")?)?
                .iter()
                .map(|divider| divider.to_json())
                .collect(),
        )),
        "drop" | "drag" => {
            let options = TargetOptions {
                group: match args.get("moving") {
                    None => false,
                    Some(moving) if moving == "group" => true,
                    Some(other) => return Err(format!("unknown moving {other}")),
                },
                ..*targets
            };
            let points = match call {
                "drop" => vec![json!([number(&measures, "x")?, number(&measures, "y")?])],
                _ => args
                    .get("points")
                    .and_then(Value::as_array)
                    .cloned()
                    .ok_or("the step has no points")?,
            };
            let (mut hit, mut anchor) = (None, None);
            for point in points {
                let at = |i: usize| {
                    point
                        .get(i)
                        .and_then(Value::as_f64)
                        .ok_or("a point is no pair")
                };
                (hit, anchor) = tree.drag_at(anchor.as_ref(), at(0)?, at(1)?, options);
            }
            Ok(hit.map(|hit| hit.to_json()))
        }
        other => Err(format!("unknown call {other}")),
    }
}

fn run_groups(_: &CaseFile, case: &Case) -> Result<(), String> {
    let options = &case.fields["options"];
    let unknown = |members: Option<&Map<String, Value>>, known: &[&str]| {
        members
            .into_iter()
            .flat_map(|members| members.keys())
            .find(|key| !known.contains(&key.as_str()))
            .cloned()
    };
    if let Some(member) = unknown(options.as_object(), &GROUP_OPTIONS) {
        return Err(format!("the options hold the unknown member {member}"));
    }
    let sizes = GroupOptions {
        head: number(options, "head")?,
        seam: false,
    };
    let read = GroupTree::read(&case.fields["layout"], options, sizes);
    if case.fields.contains_key("throws") {
        return expect("the layout", &case.fields, read.map(|_| None));
    }
    let mut tree = read?;
    let measure = |name: &str| options.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    let targets = TargetOptions {
        header_px: measure("strip"),
        edge: DROP_EDGE,
        band: measure("band"),
        band_margin: measure("bandMargin"),
        group: false,
    };
    let empty = Map::new();
    for (i, step) in steps(case).into_iter().enumerate() {
        let call = step["call"].as_str().unwrap_or_default().to_string();
        let args = step
            .get("args")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        if let Some(member) = unknown(Some(args), &GROUP_ARGUMENTS) {
            return Err(format!(
                "step {} {call} has the unknown argument {member}",
                i + 1
            ));
        }
        let result = group_call(&mut tree, &call, args, &targets);
        expect(&format!("step {} {call}", i + 1), &step, result)?;
    }
    Ok(())
}

/// The invariants that the seed runner judges, as `checked` of the invariants file names them.
const INVARIANTS: [&str; 5] = ["I1", "I2", "I7", "I8", "I10"];
/// The difference in px under which two drawn sizes are one size.
const SAME: f64 = 0.5;
/// The relative difference under which two fractions are one fraction.
const ULP: f64 = 1e-9;
/// The difference in px under which a rectangle that an operation does not change is unchanged.
const KEPT: f64 = 1e-6;
const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// The trials of `layout/invariants.json`: one for each seed.
fn invariant_trials() -> Vec<Trial> {
    let path = "layout/invariants.json";
    let file = match load(
        path,
        &[],
        &["options", "seeds", "steps", "checked", "workbench"],
    ) {
        Ok(file) => std::sync::Arc::new(file),
        Err(error) => {
            return vec![Trial::test(path.to_string(), move || {
                Err(Failed::from(error))
            })];
        }
    };
    let checked: Vec<String> = file.shared["checked"]
        .as_array()
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    if let Some(unknown) = checked
        .iter()
        .find(|name| !INVARIANTS.contains(&name.as_str()))
    {
        let error = format!("{path}: checked names {unknown}, which the runner does not judge");
        return vec![Trial::test(path.to_string(), move || {
            Err(Failed::from(error))
        })];
    }
    let seeds: Vec<u64> = file.shared["seeds"]
        .as_array()
        .map(|seeds| seeds.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    seeds
        .into_iter()
        .map(|seed| {
            let file = file.clone();
            Trial::test(format!("{path}: seed {seed}"), move || {
                let failures = run_seed(&file.shared, seed as u32)?;
                if failures.is_empty() {
                    Ok(())
                } else {
                    Err(Failed::from(failures.join("\n")))
                }
            })
        })
        .collect()
}

/// mulberry32: the numbers of the generator in [0, 1), the same in every language of the cases.
struct Generator(u32);

impl Generator {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

/// A node of a stored tree: the axis of a cut and its kids, the share of the node in its cut, and the ids of the cards
/// and boxes inside it.
struct Level {
    axis: Option<String>,
    kids: Vec<Level>,
    share: f64,
    ids: Vec<String>,
}

fn level_of(node: &Value, share: f64) -> Level {
    if let Some(axis) = node.get("cut").and_then(Value::as_str) {
        let kids: Vec<Level> = node["kids"]
            .as_array()
            .map(|kids| {
                kids.iter()
                    .map(|kid| level_of(&kid["node"], kid["share"].as_f64().unwrap_or(f64::NAN)))
                    .collect()
            })
            .unwrap_or_default();
        let ids = kids.iter().flat_map(|kid| kid.ids.clone()).collect();
        return Level {
            axis: Some(axis.to_string()),
            kids,
            share,
            ids,
        };
    }
    let id = node
        .get("box")
        .or_else(|| node.get("card"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    Level {
        axis: None,
        kids: Vec::new(),
        share,
        ids: vec![id.to_string()],
    }
}

fn tree_of(state: &Value) -> Level {
    level_of(&state["root"], 1.0)
}

fn key(ids: &[String]) -> String {
    let mut ids = ids.to_vec();
    ids.sort();
    ids.join(",")
}

/// The cut that holds the node whose ids are `ids`.
fn holder_of<'a>(node: &'a Level, ids: &[String]) -> Option<&'a Level> {
    for kid in &node.kids {
        if kid.ids.len() == ids.len() && ids.iter().all(|id| kid.ids.contains(id)) {
            return Some(node);
        }
        if let Some(found) = holder_of(kid, ids) {
            return Some(found);
        }
    }
    None
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= ULP * 1f64.max(a.abs()).max(b.abs())
}

fn even_cut(cut: &Level) -> bool {
    cut.kids
        .iter()
        .all(|kid| near(kid.share, cut.kids[0].share))
}

/// The two stored trees have the same nodes in the same order and the same fractions.
fn same_tree(a: &Value, b: &Value) -> bool {
    if a.get("card").is_some() || b.get("card").is_some() {
        return a.get("card") == b.get("card");
    }
    if a.get("box").is_some() || b.get("box").is_some() {
        return a.get("box") == b.get("box") && same_tree(&a["inner"], &b["inner"]);
    }
    let (Some(kids_a), Some(kids_b)) = (a["kids"].as_array(), b["kids"].as_array()) else {
        return false;
    };
    a.get("cut") == b.get("cut")
        && kids_a.len() == kids_b.len()
        && kids_a.iter().zip(kids_b).all(|(x, y)| {
            near(
                x["share"].as_f64().unwrap_or(f64::NAN),
                y["share"].as_f64().unwrap_or(f64::NAN),
            ) && same_tree(&x["node"], &y["node"])
        })
}

/// Every cell of the grid is covered by exactly one card.
fn tiles(grid: &Grid) -> Option<String> {
    let (columns, rows) = (grid.lines(Axis::X).len(), grid.lines(Axis::Y).len());
    let mut count = std::collections::HashMap::new();
    for card in grid.cards() {
        for c in card.c0..card.c1 {
            for r in card.r0..card.r1 {
                *count.entry((c, r)).or_insert(0) += 1;
            }
        }
    }
    for c in 0..columns.saturating_sub(1) {
        for r in 0..rows.saturating_sub(1) {
            let times = count.get(&(c, r)).copied().unwrap_or(0);
            if times != 1 {
                return Some(format!("cell {c}:{r} is covered {times} times"));
            }
        }
    }
    None
}

type Rects = std::collections::HashMap<String, outline::Rect>;

fn rects_of(grid: &Grid) -> Rects {
    grid.rects().into_iter().collect()
}

fn differs(a: &outline::Rect, b: &outline::Rect) -> bool {
    (a.x - b.x).abs() > KEPT
        || (a.y - b.y).abs() > KEPT
        || (a.w - b.w).abs() > KEPT
        || (a.h - b.h).abs() > KEPT
}

/// The cards outside `keep` whose rectangle differs from before.
fn moved(before: &Rects, grid: &Grid, keep: &[String]) -> Vec<String> {
    let now = rects_of(grid);
    let mut ids: Vec<String> = before
        .iter()
        .filter(|(id, r)| !keep.contains(id) && now.get(*id).is_some_and(|n| differs(n, r)))
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids
}

/// One seed of the invariants: the operations of its generator and the failures of each invariant.
struct Seed<'a> {
    seed: u32,
    options: &'a Value,
    min_width: f64,
    min_height: f64,
    grid: Grid,
    failures: Vec<String>,
}

impl Seed<'_> {
    fn fail(&mut self, name: &str, step: usize, text: String) {
        self.failures
            .push(format!("{name} seed {} step {step}: {text}", self.seed));
    }

    /// Runs one change, and judges I1 and I2 and then the checks of the change on the state before it. A refused
    /// change returns false.
    fn judge(
        &mut self,
        step: usize,
        change: &mut dyn FnMut(&mut Grid) -> Result<(), String>,
        check: &mut dyn FnMut(&mut Seed, &Value, &Rects),
    ) -> bool {
        let state = self.grid.to_json();
        let rects = rects_of(&self.grid);
        if let Err(error) = change(&mut self.grid) {
            if self.grid.to_json() != state {
                self.fail(
                    "I2",
                    step,
                    format!("the refusal {error} changed the layout"),
                );
            }
            return false;
        }
        if let Some(broken) = tiles(&self.grid) {
            self.fail("I1", step, broken);
        }
        for (id, r) in self.grid.rects() {
            let changed = rects.get(&id).is_none_or(|was| differs(was, &r));
            if changed && (r.w < self.min_width - SAME || r.h < self.min_height - SAME) {
                self.fail("I2", step, format!("card {id} is drawn {}x{}", r.w, r.h));
            }
        }
        check(self, &state, &rects);
        true
    }

    /// The checks of an insert of `id` beside `target` toward `to`, on the tree that the insert reads.
    fn inserted(
        &mut self,
        step: usize,
        id: &str,
        target: &str,
        to: &str,
        state: &Value,
        rects: &Rects,
    ) {
        let axis = if to == "left" || to == "right" {
            "x"
        } else {
            "y"
        };
        let before = tree_of(state);
        let after = tree_of(&self.grid.to_json());
        let was = holder_of(&before, &[target.to_string()]);
        let along = was.is_some_and(|was| was.axis.as_deref() == Some(axis));
        let Some(now) = holder_of(&after, &[id.to_string()]) else {
            return self.fail("I7", step, format!("card {id} is in no cut"));
        };
        if along {
            let was = was.expect("an insert along a cut reads the cut of its target");
            let kept: Vec<&Level> = now
                .kids
                .iter()
                .filter(|kid| !kid.ids.iter().any(|k| k == id))
                .collect();
            let old: std::collections::HashMap<String, &Level> =
                was.kids.iter().map(|kid| (key(&kid.ids), kid)).collect();
            if even_cut(was) {
                let factors: Vec<f64> = kept
                    .iter()
                    .map(|kid| {
                        old.get(&key(&kid.ids))
                            .map_or(f64::NAN, |prior| kid.share / prior.share)
                    })
                    .collect();
                if factors.iter().any(|f| f.is_nan() || !near(*f, factors[0])) {
                    self.fail(
                        "I7",
                        step,
                        format!("the even cut of {target} changed its ratios: {factors:?}"),
                    );
                }
                if !even_cut(now) {
                    self.fail(
                        "I7",
                        step,
                        format!("the even cut of {target} is not even after the add of {id}"),
                    );
                }
            } else {
                let changed: Vec<String> = kept
                    .iter()
                    .filter(|kid| !kid.ids.iter().any(|k| k == target))
                    .filter(|kid| {
                        old.get(&key(&kid.ids))
                            .is_none_or(|prior| !near(kid.share, prior.share))
                    })
                    .map(|kid| key(&kid.ids))
                    .collect();
                if !changed.is_empty() {
                    self.fail(
                        "I7",
                        step,
                        format!(
                            "the add of {id} beside {target} in an uneven cut changed {changed:?}"
                        ),
                    );
                }
                let pair: Vec<f64> = now
                    .kids
                    .iter()
                    .filter(|kid| kid.ids.iter().any(|k| k == target || k == id))
                    .map(|kid| kid.share)
                    .collect();
                let paid = old
                    .get(&key(&[target.to_string()]))
                    .map_or(f64::NAN, |kid| kid.share);
                if pair.len() != 2 || !near(pair[0], pair[1]) || !near(pair[0] + pair[1], paid) {
                    self.fail(
                        "I7",
                        step,
                        format!(
                            "the add of {id} does not take half of {target}: {pair:?} of {paid}"
                        ),
                    );
                }
            }
            let outside = moved(rects, &self.grid, &now.ids);
            if !outside.is_empty() {
                self.fail(
                    "I8",
                    step,
                    format!("the add of {id} moved {outside:?} outside its cut"),
                );
            }
        } else {
            let pair: Vec<f64> = now.kids.iter().map(|kid| kid.share).collect();
            if pair.len() != 2 || !near(pair[0], pair[1]) {
                self.fail(
                    "I7",
                    step,
                    format!("the wrap of {target} is not two halves: {pair:?}"),
                );
            }
            let outside = moved(rects, &self.grid, &now.ids);
            if !outside.is_empty() {
                self.fail(
                    "I8",
                    step,
                    format!("the wrap of {target} moved {outside:?}"),
                );
            }
        }
        // I10: the withdraw of the card just added restores the stored tree of an even cut and of a wrap, and with it
        // the rectangles.
        if !along || was.is_some_and(even_cut) {
            let mut copy = match Grid::new(Some(&self.grid.to_json()), self.options) {
                Ok(copy) => copy,
                Err(error) => {
                    return self.fail(
                        "I10",
                        step,
                        format!("the state does not open again: {error}"),
                    );
                }
            };
            match copy.withdraw(id) {
                Ok(_) => {
                    if !same_tree(&copy.to_json()["root"], &state["root"]) {
                        self.fail(
                            "I10",
                            step,
                            format!("the withdraw of {id} does not restore the tree"),
                        );
                    }
                    let back = moved(rects, &copy, &[]);
                    if !back.is_empty() {
                        self.fail(
                            "I10",
                            step,
                            format!("the withdraw of {id} does not restore {back:?}"),
                        );
                    }
                }
                Err(error) => self.fail(
                    "I10",
                    step,
                    format!("the withdraw of {id} is refused: {error}"),
                ),
            }
        }
    }

    /// The checks of a withdraw of `id`, on the tree that the withdraw reads.
    fn withdrawn(&mut self, step: usize, id: &str, state: &Value, rects: &Rects) {
        let before = tree_of(state);
        let after = tree_of(&self.grid.to_json());
        let Some(was) = holder_of(&before, &[id.to_string()]) else {
            return;
        };
        let rest: Vec<&Level> = was
            .kids
            .iter()
            .filter(|kid| !kid.ids.iter().any(|k| k == id))
            .collect();
        if rest.len() > 1 {
            let factors: Vec<f64> = rest
                .iter()
                .map(|kid| {
                    holder_of(&after, &kid.ids)
                        .and_then(|holder| {
                            holder.kids.iter().find(|k| key(&k.ids) == key(&kid.ids))
                        })
                        .map_or(f64::NAN, |now| now.share / kid.share)
                })
                .collect();
            if factors.iter().any(|f| f.is_nan() || !near(*f, factors[0])) {
                self.fail(
                    "I7",
                    step,
                    format!("the withdraw of {id} changed the ratios of its cut: {factors:?}"),
                );
            }
        }
        let outside = moved(rects, &self.grid, &was.ids);
        if !outside.is_empty() {
            self.fail(
                "I8",
                step,
                format!("the withdraw of {id} moved {outside:?} outside its cut"),
            );
        }
    }

    /// The checks of an even arrangement: every cut is even.
    fn evened(&mut self, step: usize) {
        fn visit(node: &Level, uneven: &mut Vec<String>) {
            if node.kids.is_empty() {
                return;
            }
            if !even_cut(node) {
                uneven.push(key(&node.ids));
            }
            node.kids.iter().for_each(|kid| visit(kid, uneven));
        }
        let mut uneven = Vec::new();
        visit(&tree_of(&self.grid.to_json()), &mut uneven);
        if !uneven.is_empty() {
            self.fail(
                "I7",
                step,
                format!("even left the cuts {} uneven", uneven.join(" | ")),
            );
        }
    }
}

/// Runs the operations of one seed and returns the failures of the invariants with their texts.
fn run_seed(shared: &Map<String, Value>, seed: u32) -> Result<Vec<String>, String> {
    let options = &shared["options"];
    let steps = shared["steps"].as_u64().ok_or("steps is no count")? as usize;
    let mut random = Generator(seed);
    let mut run = Seed {
        seed,
        options,
        min_width: options["minWidth"]
            .as_f64()
            .ok_or("options holds no minWidth")?,
        min_height: options["minHeight"]
            .as_f64()
            .ok_or("options holds no minHeight")?,
        grid: Grid::new(Some(&json!({"root": {"card": "c1"}})), options)?,
        failures: Vec::new(),
    };
    let mut next = 2;
    for step in 1..=steps {
        let u = random.next();
        let count = run.grid.cards().len();
        let pick = |grid: &Grid, random: &mut Generator| {
            grid.cards()[(random.next() * grid.cards().len() as f64).floor() as usize]
                .id
                .clone()
        };
        let side = |random: &mut Generator| SIDES[(random.next() * 4.0).floor() as usize];
        if u < 0.45 {
            let target = pick(&run.grid, &mut random);
            let to = side(&mut random);
            let id = format!("c{next}");
            next += 1;
            let node = grid::node_of(&json!({"card": id}))?;
            run.judge(
                step,
                &mut |grid| {
                    grid.insert(std::slice::from_ref(&target), to, &node)
                        .map(|_| ())
                },
                &mut |run, state, rects| run.inserted(step, &id, &target, to, state, rects),
            );
        } else if u < 0.7 {
            let id = pick(&run.grid, &mut random);
            if count > 1 {
                run.judge(
                    step,
                    &mut |grid| grid.withdraw(&id).map(|_| ()),
                    &mut |run, state, rects| run.withdrawn(step, &id, state, rects),
                );
            }
        } else if u < 0.9 {
            let id = pick(&run.grid, &mut random);
            let target = pick(&run.grid, &mut random);
            let to = side(&mut random);
            if count > 1 && target != id {
                let start = run.grid.to_json();
                let mut left = None;
                let out = run.judge(
                    step,
                    &mut |grid| grid.withdraw(&id).map(|node| left = Some(node)),
                    &mut |run, state, rects| run.withdrawn(step, &id, state, rects),
                );
                if out {
                    let node = left.take().expect("a withdraw returns the node that left");
                    // A move is one change: a refused landing leaves the layout as it was before the withdraw.
                    let landed = run.judge(
                        step,
                        &mut |grid| {
                            grid.insert(std::slice::from_ref(&target), to, &node)
                                .map(|_| ())
                        },
                        &mut |run, state, rects| run.inserted(step, &id, &target, to, state, rects),
                    );
                    if !landed {
                        run.grid.replace(&start)?;
                    }
                }
            }
        } else {
            run.judge(step, &mut |grid| grid.even(), &mut |run, _, _| {
                run.evened(step)
            });
        }
    }
    Ok(run.failures)
}
