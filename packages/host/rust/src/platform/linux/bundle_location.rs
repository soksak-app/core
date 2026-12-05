//! The location of the application folder that the person keeps, read by the native library
//! (packages/native/include/host_api_bundle_location.h). Linux has no App Translocation, so the library answers the folder
//! itself.

use std::ffi::{CStr, CString, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

unsafe extern "C" {
    fn hostBundleOriginalPath(bundle: *const c_char, error: *mut *mut c_char) -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Takes a UTF-8 string that the native library allocated and frees it. A failure without a text is a defect of the
/// library, which the returned text names.
fn take(pointer: *mut c_char) -> String {
    if pointer.is_null() {
        return "the native library reported a failure without its error text".into();
    }
    // SAFETY: the library returns a NUL-terminated string that it allocated with malloc.
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the string belongs to the caller, which frees it once.
    unsafe { free(pointer.cast()) };
    text
}

/// Returns the application folder at path, which is the folder that the person keeps.
pub fn original_path(path: &Path) -> Result<PathBuf, String> {
    let value = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| format!("{} contains a NUL byte", path.display()))?;
    let mut failure: *mut c_char = std::ptr::null_mut();
    // SAFETY: value is a live NUL-terminated string and failure a live pointer that the library sets on failure.
    let original = unsafe { hostBundleOriginalPath(value.as_ptr(), &mut failure) };
    if original.is_null() {
        return Err(take(failure));
    }
    Ok(PathBuf::from(take(original)))
}
