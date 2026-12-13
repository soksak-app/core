//! The placement rules that no CSS style states (F2190), as pure functions over JSON: the sizes and the lines of the card grid
//! ([R5](../../soksak/docs/layout.md#the-rules)). gpuikit links this crate; the page and mygo call the same functions in the
//! wasm32 module of packages/engine-wasm.
//! The layout engine (packages/layout) knows CSS alone and none of these rules.

pub mod grid;

use serde::Deserialize;

/// Request names the function to run and holds its input.
#[derive(Deserialize)]
#[serde(tag = "run", rename_all = "kebab-case")]
enum Request {
    Sizes(grid::Grid),
    Lines {
        plan: grid::Plan,
        gap: f64,
        grab: f64,
    },
    /// The last step of drawing: a plan and its lines on the device pixels of the window.
    OnPixels {
        plan: grid::Plan,
        lines: grid::Lines,
        pixels: grid::Pixels,
    },
}

/// answer_json runs the function that the JSON input names and returns its JSON answer, or {"error": text} for an input that it refuses.
pub fn answer_json(input: &[u8]) -> Vec<u8> {
    let answer = serde_json::from_slice(input)
        .map_err(|error| format!("placement: {error}"))
        .and_then(|request| match request {
            Request::Sizes(grid) => grid::sizes(&grid).map(|plan| serde_json::json!(plan)),
            Request::Lines { plan, gap, grab } => {
                grid::lines(&plan, gap, grab).map(|lines| serde_json::json!(lines))
            }
            Request::OnPixels {
                plan,
                lines,
                pixels,
            } => grid::plan_on_pixels(plan, &pixels).and_then(|plan| {
                let lines = grid::lines_on_pixels(lines, &pixels)?;
                Ok(serde_json::json!({ "plan": plan, "lines": lines }))
            }),
        })
        .unwrap_or_else(|error| serde_json::json!({ "error": error }));
    answer.to_string().into_bytes()
}
