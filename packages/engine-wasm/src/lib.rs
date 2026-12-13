//! The one wasm32 module of the pure engines (F2190), which the page and mygo load; gpuikit links the crates natively. It holds the ABI and
//! no rule. The exports soksak_layout_* are those of packages/layout, which this crate links; the exports soksak_placement_* are here.

#[cfg(target_arch = "wasm32")]
extern crate soksak_layout as _;

/// ABI is the version of the exported functions. It changes when one of them goes away or takes or gives something else.
pub const ABI: u32 = 1;

/// soksak_engine_abi returns the version of the exported functions, which a host compares with the version that it was written for.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn soksak_engine_abi() -> u32 {
    ABI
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
    let answer = soksak_placement::answer_json(&input).into_boxed_slice();
    let size = answer.len() as u64;
    ((Box::into_raw(answer) as *mut u8 as u64) << 32) | size
}
