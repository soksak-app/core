//! The boundary of the crate as a wasm32 module. Every text is JSON in UTF-8; a packed answer is (place << 32) | length, and the host
//! frees its bytes with spec_resolve_free.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::Surface;
use crate::text::write_text;

thread_local! {
    /// The mounted surfaces by their handles, and the last handle.
    static SURFACES: RefCell<(BTreeMap<u32, Surface>, u32)> = const { RefCell::new((BTreeMap::new(), 0)) };
}

fn give(text: String) -> u64 {
    let bytes = text.into_bytes().into_boxed_slice();
    let length = bytes.len() as u64;
    let place = Box::into_raw(bytes).cast::<u8>() as u64;
    (place << 32) | length
}

/// spec_resolve_alloc gives length bytes that the host fills with the input of a call, which frees them.
#[unsafe(no_mangle)]
pub extern "C" fn spec_resolve_alloc(length: u32) -> u32 {
    Box::into_raw(vec![0_u8; length as usize].into_boxed_slice()).cast::<u8>() as u32
}

/// spec_resolve_free frees the length bytes of an answer at place.
///
/// # Safety
/// place and length are those of one allocation of this module that was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spec_resolve_free(place: u32, length: u32) {
    // SAFETY: the caller gives back one boxed slice of this module of that length.
    drop(unsafe { read(place, length) });
}

/// # Safety
/// place and length are those of one boxed slice of this module that was not freed.
unsafe fn read(place: u32, length: u32) -> Box<[u8]> {
    let bytes = std::ptr::slice_from_raw_parts_mut(place as *mut u8, length as usize);
    // SAFETY: the caller names one boxed slice of this module.
    unsafe { Box::from_raw(bytes) }
}

/// spec_resolve_mount mounts the surface of the input: {"handle": n} or {"error": text}.
///
/// # Safety
/// place and length are an allocation of spec_resolve_alloc that the host wrote whole.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spec_resolve_mount(place: u32, length: u32) -> u64 {
    // SAFETY: as the caller promises.
    let input = unsafe { read(place, length) };
    give(match Surface::mount_json(&input) {
        Ok(surface) => SURFACES.with_borrow_mut(|(surfaces, last)| {
            *last += 1;
            surfaces.insert(*last, surface);
            format!("{{\"handle\":{last}}}")
        }),
        Err(error) => {
            let mut text = String::from("{\"error\":");
            write_text(&mut text, &error);
            text.push('}');
            text
        }
    })
}

/// spec_resolve_update runs the requests of the input on the surface handle and gives its answer.
///
/// # Safety
/// place and length are an allocation of spec_resolve_alloc that the host wrote whole.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spec_resolve_update(handle: u32, place: u32, length: u32) -> u64 {
    // SAFETY: as the caller promises.
    let input = unsafe { read(place, length) };
    give(SURFACES.with_borrow_mut(|(surfaces, _)| {
        surfaces.get_mut(&handle).map_or_else(
            || format!("{{\"error\":\"no surface {handle}\"}}"),
            |surface| surface.update_json(&input),
        )
    }))
}

/// spec_resolve_drop ends the surface handle.
#[unsafe(no_mangle)]
pub extern "C" fn spec_resolve_drop(handle: u32) {
    SURFACES.with_borrow_mut(|(surfaces, _)| surfaces.remove(&handle));
}
