//! The image regions of the surface hosts through the image functions of the native library (host_api_image.h). Each function
//! runs its native call on the main thread through hostRunOnMain, and the library gives the events of a region to the host
//! callback image_changed with the context that imageCreate took, and each frame that a region in the lease mode stops holding to
//! the host callback image_released with the lease that imageCreate took (callback_handlers.rs).
//!
//! The token of a frame on Linux is the descriptor of a sealed memfd, which `ImagePresentation::token_id` holds and the caller
//! keeps; a memfd token has no nonce. A region in the lease mode holds the file of its presented frame itself
//! (docs/spec/native-surfaces.md#image-frames-on-linux).

use std::ffi::{CStr, CString, c_char, c_int, c_void};

use super::super::{Handle, ImagePresentation, ImageReleased, Insets, Raster};

unsafe extern "C" {
    fn imageCreate(
        surface: *mut c_void,
        name: *const c_char,
        context: usize,
        lease: usize,
    ) -> *mut c_void;
    fn main_sp_region_place(
        region: *mut c_void,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        visible: bool,
    );
    fn main_sp_region_raster(region: *mut c_void, out: *mut f64) -> bool;
    fn main_sp_region_surface_placed(region: *mut c_void) -> bool;
    fn main_sp_region_background(region: *mut c_void, enabled: bool);
    fn main_sp_region_want_frame(region: *mut c_void);
    fn main_sp_region_facts(region: *mut c_void) -> *const c_char;
    #[allow(clippy::too_many_arguments)]
    fn main_sp_region_present(
        region: *mut c_void,
        token_id: u32,
        nonce: *const u8,
        width: f64,
        height: f64,
        scale: f64,
        generation: u64,
        raster: u64,
        sequence: i32,
    ) -> bool;
    fn main_sp_region_last_error(region: *mut c_void) -> *mut c_char;
    fn main_sp_region_focus(region: *mut c_void);
    fn main_sp_region_caret(region: *mut c_void, x: f64, y: f64, w: f64, h: f64);
    fn main_sp_region_text(region: *mut c_void, utf8: *const c_char);
    fn main_sp_region_close(region: *mut c_void);
    fn free(pointer: *mut c_void);
}

/// The receiver of the events of one region, and the receiver of the released frames of a region in the lease mode. They stay
/// alive until the region closes.
struct Receiver(Box<dyn Fn(String)>);
struct Released(Box<dyn Fn(u64, u64, i32)>);

thread_local! {
    /// The receivers of each open region, used only on the thread that creates and closes the regions.
    static RECEIVERS: std::cell::RefCell<std::collections::HashMap<Handle, *mut Receiver>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static LEASES: std::cell::RefCell<std::collections::HashMap<Handle, *mut Released>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The callback image_released: gives a frame that a region in the lease mode stops holding to the receiver of its lease.
pub extern "C" fn released(context: usize, generation: u64, raster: u64, sequence: c_int) {
    // SAFETY: context is the lease receiver of an open region; the library releases no frame of a region after its close.
    let released = unsafe { &*(context as *const Released) };
    (released.0)(generation, raster, sequence);
}

/// The callback image_changed: gives the event of a region to its receiver.
pub extern "C" fn changed(context: usize, json: *mut c_char) {
    // SAFETY: context is the receiver of an open region; the library calls no event of a closed region.
    let receiver = unsafe { &*(context as *const Receiver) };
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    let json = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    (receiver.0)(json);
}

/// Takes a malloc() text of the library and frees it.
fn take_text(pointer: *mut c_char) -> Result<String, String> {
    // SAFETY: pointer is a NUL-terminated malloc() text of the library, which the caller owns.
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .map(str::to_owned)
        .map_err(|error| error.to_string());
    // SAFETY: the text is no longer read.
    unsafe { free(pointer as *mut c_void) };
    text
}

/// Creates a hidden region named name in the surface host surface; a receiver of released frames puts it in the lease mode.
pub fn create(
    surface: Handle,
    name: &str,
    receive: Box<dyn Fn(String)>,
    released: ImageReleased,
) -> Result<Handle, String> {
    let name = CString::new(name).map_err(|error| error.to_string())?;
    let receiver = Box::into_raw(Box::new(Receiver(receive)));
    let lease = released.map(|released| Box::into_raw(Box::new(Released(released))));
    // SAFETY: surface is a handle of the library, which checks it; the receivers live until the region closes.
    let region = unsafe {
        imageCreate(
            surface as *mut c_void,
            name.as_ptr(),
            receiver as usize,
            lease.map_or(0, |lease| lease as usize),
        )
    };
    if region.is_null() {
        // SAFETY: the library refused the region, so it holds no reference to its receivers.
        drop(unsafe { Box::from_raw(receiver) });
        if let Some(lease) = lease {
            // SAFETY: as for the receiver of the events.
            drop(unsafe { Box::from_raw(lease) });
        }
        return Err("cannot create an image region in this surface".into());
    }
    let handle = region as Handle;
    RECEIVERS.with(|all| all.borrow_mut().insert(handle, receiver));
    if let Some(lease) = lease {
        LEASES.with(|all| all.borrow_mut().insert(handle, lease));
    }
    Ok(handle)
}

/// Places the region at the insets of its surface host.
pub fn place(image: Handle, insets: Insets, visible: bool) {
    // SAFETY: image is a region handle, which the library checks.
    unsafe {
        main_sp_region_place(
            image as *mut c_void,
            insets.left,
            insets.top,
            insets.right,
            insets.bottom,
            visible,
        )
    }
}

/// The raster of the placed region, or None for a region that is not placed or has no pixel.
pub fn raster(image: Handle) -> Option<Raster> {
    let mut out = [0.0; 3];
    // SAFETY: as in place; out has the three values that the library writes.
    if !unsafe { main_sp_region_raster(image as *mut c_void, out.as_mut_ptr()) } {
        return None;
    }
    Some(Raster {
        width: out[0] as u32,
        height: out[1] as u32,
        scale: out[2],
    })
}

/// Whether the surface host of the region has a size.
pub fn surface_placed(image: Handle) -> bool {
    // SAFETY: as in place.
    unsafe { main_sp_region_surface_placed(image as *mut c_void) }
}

pub fn background(image: Handle, enabled: bool) {
    // SAFETY: as in place.
    unsafe { main_sp_region_background(image as *mut c_void, enabled) }
}

pub fn want_frame(image: Handle) {
    // SAFETY: as in place.
    unsafe { main_sp_region_want_frame(image as *mut c_void) }
}

pub fn facts(image: Handle) -> Result<String, String> {
    // SAFETY: as in place.
    let pointer = unsafe { main_sp_region_facts(image as *mut c_void) };
    if pointer.is_null() {
        return Err("image facts are unavailable".into());
    }
    take_text(pointer as *mut c_char)
}

/// Presents the sealed memfd presentation.token_id: a copy, or in the lease mode the held file. Returns true for a presented frame
/// and the reason of a refusal as the error.
pub fn present(image: Handle, presentation: ImagePresentation) -> Result<bool, String> {
    // SAFETY: as in place; a memfd token has no nonce, so none is passed.
    let accepted = unsafe {
        main_sp_region_present(
            image as *mut c_void,
            presentation.token_id,
            std::ptr::null(),
            presentation.width,
            presentation.height,
            presentation.scale,
            presentation.generation,
            presentation.raster,
            presentation.sequence,
        )
    };
    if accepted {
        return Ok(true);
    }
    // SAFETY: as in place.
    let pointer = unsafe { main_sp_region_last_error(image as *mut c_void) };
    if pointer.is_null() {
        return Err("image presentation rejected without a native reason".into());
    }
    Err(take_text(pointer)?)
}

pub fn focus(image: Handle) {
    // SAFETY: as in place.
    unsafe { main_sp_region_focus(image as *mut c_void) }
}

pub fn caret(image: Handle, x: f64, y: f64, w: f64, h: f64) {
    // SAFETY: as in place.
    unsafe { main_sp_region_caret(image as *mut c_void, x, y, w, h) }
}

pub fn text(image: Handle, utf8: &str) -> Result<(), String> {
    let utf8 = CString::new(utf8).map_err(|error| error.to_string())?;
    // SAFETY: as in place.
    unsafe { main_sp_region_text(image as *mut c_void, utf8.as_ptr()) }
    Ok(())
}

/// Removes the region; its receivers are dropped after the library calls no more event of it. Closing releases the held frame
/// of a region in the lease mode through its receiver before it returns.
pub fn close(image: Handle) {
    // SAFETY: as in place.
    unsafe { main_sp_region_close(image as *mut c_void) };
    if let Some(receiver) = RECEIVERS.with(|all| all.borrow_mut().remove(&image)) {
        // SAFETY: the closed region calls no event, so nothing refers to the receiver.
        drop(unsafe { Box::from_raw(receiver) });
    }
    if let Some(released) = LEASES.with(|all| all.borrow_mut().remove(&image)) {
        // SAFETY: the closed region releases no frame, so nothing refers to the receiver.
        drop(unsafe { Box::from_raw(released) });
    }
}
