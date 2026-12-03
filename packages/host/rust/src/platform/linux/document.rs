//! The core root and the view import map of the native view handler (host_api_document.h). The documents of the surfaces are not
//! implemented on Linux (unsupported).

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::OnceLock;

use super::super::CoreRootResolver;
use crate::application_log::log_error;

unsafe extern "C" {
    fn coreRootSet(context: usize);
    fn coreRootBufferCreate(length: usize) -> *mut c_void;
    fn main_sp_view_import_map_set(map: *const c_char);
    fn strdup(text: *const c_char) -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// The resolver of the core root. The application sets one at its start, and it stays for the process.
static CORE_ROOT: OnceLock<CoreRootResolver> = OnceLock::new();

/// Registers the resolver of the core root; a second registration is refused.
pub fn set_core_root(resolve: CoreRootResolver) -> Result<(), String> {
    CORE_ROOT
        .set(resolve)
        .map_err(|_| "the core root resolver is already set".to_string())?;
    // The callback reads the one resolver of the process, so the context names nothing.
    // SAFETY: the library keeps the context and passes it back to core_root_serve.
    unsafe { coreRootSet(0) };
    Ok(())
}

/// Sets the view import map of the native view handler, which copies the text.
pub fn set_view_import_map(map: &str) -> Result<(), String> {
    let text = CString::new(map)
        .map_err(|error| format!("the view import map holds a NUL byte: {error}"))?;
    // SAFETY: the text lives during the call, which copies it.
    unsafe { main_sp_view_import_map_set(text.as_ptr()) };
    Ok(())
}

/// The callback core_root_serve: answers one request of the core root of a view with the resolver of set_core_root. It copies the
/// file into a core root buffer (coreRootBufferCreate), which the native scheme releases while it sends the file, and gives a
/// copy of the content type that native code frees. It returns false for a path that the resolver does not serve.
pub extern "C" fn core_root_serve(
    _context: usize,
    plugin: *mut c_char,
    path: *mut c_char,
    bytes: *mut *mut c_void,
    length: *mut usize,
    content_type: *mut *mut c_char,
) -> bool {
    let Some(resolver) = CORE_ROOT.get() else {
        log_error(
            "core root",
            "a view requested the core root before the resolver was set",
        );
        return false;
    };
    // SAFETY: the library passes two NUL-terminated texts that it holds during the call.
    let (Ok(plugin), Ok(path)) = (
        unsafe { CStr::from_ptr(plugin) }.to_str(),
        unsafe { CStr::from_ptr(path) }.to_str(),
    ) else {
        log_error("core root", "the request of a view is not UTF-8");
        return false;
    };
    let Some(file) = resolver(plugin, path) else {
        return false;
    };
    let Ok(kind) = CString::new(file.content_type) else {
        log_error("core root", format!("{path}: the content type is not text"));
        return false;
    };
    // SAFETY: kind is a NUL-terminated text.
    let kind_copy = unsafe { strdup(kind.as_ptr()) };
    if kind_copy.is_null() {
        log_error(
            "core root",
            format!("{path}: the content type cannot be copied"),
        );
        return false;
    }
    // The library writes a buffer that it cannot allocate to the application log.
    // SAFETY: the library allocates a buffer of the length.
    let data = unsafe { coreRootBufferCreate(file.data.len()) } as *mut u8;
    if data.is_null() {
        // SAFETY: kind_copy was allocated by strdup and is freed once.
        unsafe { free(kind_copy.cast()) };
        return false;
    }
    // SAFETY: data has the length of the file, and the out pointers are valid for the call.
    unsafe {
        std::ptr::copy_nonoverlapping(file.data.as_ptr(), data, file.data.len());
        *bytes = data.cast();
        *length = file.data.len();
        *content_type = kind_copy;
    }
    true
}
