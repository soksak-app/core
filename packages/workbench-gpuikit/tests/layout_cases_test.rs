//! The shared layout cases of `docs/spec/cases/layout` run against the layout model of the gpuikit workbench: each
//! case of each file is one named test.

mod support;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::layout::{
    card_data, device_grid, head, outline, sidebars, spaces, state, stored, tree,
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
