//! The shared layout cases of `docs/spec/cases/layout` run against the layout model of the gpuikit workbench: each
//! case of each file is one named test.

mod support;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::layout::{
    card_data, device_grid,
    grid::{self, Grid},
    head, outline, sidebars, spaces,
    state::{self, Axis},
    stored, tree,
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
    libtest_mimic::run(&arguments, trials).exit();
}

type Runner = fn(&CaseFile, &Case) -> Result<(), String>;

const FILES: &[(&str, &[List], &[&str], Runner)] = &[
    (
        "layout/head.json",
        &[List {
            name: "cases",
            fields: &["head", "returns"],
        }],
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
    let head = &case.fields["head"];
    let widths = head::HeadWidths {
        width: number(head, "width")?,
        padding_left: number(head, "paddingLeft")?,
        padding_right: number(head, "paddingRight")?,
        lead: number(head, "lead")?,
        gap: number(head, "gap")?,
        tools_width: number(head, "toolsWidth")?,
        more_width: number(head, "moreWidth")?,
        kept_width: number(head, "keptWidth")?,
        tab_gap: number(head, "tabGap")?,
        peek: number(head, "peek")?,
        min_tab: number(head, "minTab")?,
        grab: number(head, "grab")?,
        tab_widths: head["tabWidths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect(),
    };
    let (fit, tools) = head::fold(&widths);
    expect(
        "fold",
        &case.fields,
        Ok(Some(json!({"fit": fit.name(), "tools": tools.name()}))),
    )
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
                "gap" => grid.set_gap(px),
                "minWidth" => grid.set_min_width(px),
                "minHeight" => grid.set_min_height(px),
                "grabSize" => grid.set_grab_size(px),
                "snapDistance" => grid.set_snap_distance(px),
                "snap" => grid.set_snap(value.as_str().unwrap_or_default()),
                "frames" => grid.set_frames(&value)?,
                other => return Err(format!("unknown property {other}")),
            }
            Ok(None)
        }
        "toJSON" => some(grid.to_json()),
        "resize" => {
            grid.resize(line_of(&arg(0)), line_of(&arg(1)));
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
        "zoneAt" => Ok(grid.zone_at(line_of(&arg(0)), line_of(&arg(1)), &arg(2))),
        "even" => grid.even().map(|_| None),
        "arrange" => grid.arrange(&arg(0)).map(|done| Some(json!(done))),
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
