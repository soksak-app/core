//! The placement rules that no CSS style states (F2190), as pure functions over JSON: the sizes and the lines of the card grid
//! ([R5](../../soksak/docs/layout.md#the-rules)) and the place of a menu. gpuikit links this crate; the page and mygo call the same functions built for wasm32.
//! The layout engine (packages/layout) knows CSS alone and none of these rules.

pub mod grid;
pub mod place;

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
    Place(place::Menu),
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
            Request::Place(menu) => place::place(&menu).map(|rect| serde_json::json!(rect)),
        })
        .unwrap_or_else(|error| serde_json::json!({ "error": error }));
    answer.to_string().into_bytes()
}

/// soksak_placement_alloc gives length bytes of the memory of the module, in which the host writes its input.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn soksak_placement_alloc(length: u32) -> u32 {
    let bytes = vec![0u8; length as usize].into_boxed_slice();
    Box::into_raw(bytes) as *mut u8 as u32
}

/// soksak_placement_free frees length bytes at place that soksak_placement_alloc or soksak_placement_answer gave.
///
/// # Safety
/// place and length must be those of one allocation of this module that was not freed.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn soksak_placement_free(place: u32, length: u32) {
    let bytes = std::ptr::slice_from_raw_parts_mut(place as *mut u8, length as usize);
    // SAFETY: the caller gives back one boxed slice of this module of that length.
    drop(unsafe { Box::from_raw(bytes) });
}

/// soksak_placement_answer reads the input of length bytes at place, which it frees, and returns the answer of answer_json packed as
/// (place << 32) | length, whose bytes the host frees with soksak_placement_free.
///
/// # Safety
/// place and length must be those of one allocation of soksak_placement_alloc, written whole.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn soksak_placement_answer(place: u32, length: u32) -> u64 {
    let bytes = std::ptr::slice_from_raw_parts_mut(place as *mut u8, length as usize);
    // SAFETY: the caller gives one boxed slice of soksak_placement_alloc of that length.
    let input = unsafe { Box::from_raw(bytes) };
    let answer = answer_json(&input).into_boxed_slice();
    let size = answer.len() as u64;
    ((Box::into_raw(answer) as *mut u8 as u64) << 32) | size
}
