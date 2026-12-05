//! The link opening of the native library (host_api_link.h): the OpenURI portal of the XDG desktop portal opens a URL with the
//! handler of its scheme. The call runs on the main thread.

use std::ffi::{CStr, CString, c_char};

unsafe extern "C" {
    fn main_sp_link_open(url: *const c_char) -> *mut c_char;
}

/// Opens a URL in the default application of the person for its scheme.
pub fn open(url: &str) -> Result<(), String> {
    let url = CString::new(url).map_err(|_| "link URL contains a NUL byte".to_string())?;
    // SAFETY: the text lives during the call, which copies it.
    let failure = unsafe { main_sp_link_open(url.as_ptr()) };
    if failure.is_null() {
        return Ok(());
    }
    // SAFETY: the library answers a NUL-terminated text that the caller frees with free.
    let message = unsafe { CStr::from_ptr(failure) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the text was allocated by the library with malloc and is not used after this call.
    unsafe { libc::free(failure.cast()) };
    Err(message)
}
