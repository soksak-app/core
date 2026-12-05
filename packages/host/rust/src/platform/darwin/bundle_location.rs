//! The location of the application bundle that the person keeps, read by the native library with the Security framework
//! (packages/native/src/platform/darwin/host_api_bundle_location.h).

use std::ffi::{CStr, CString, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

unsafe extern "C" {
    fn hostBundleOriginalPath(bundle: *const c_char, error: *mut *mut c_char) -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Takes a UTF-8 string that the native library allocated and frees it.
fn take(pointer: *mut c_char) -> String {
    let text = unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(pointer.cast()) };
    text
}

/// Returns the original path of the bundle at path when macOS runs it from a copy of App Translocation, and path otherwise.
pub fn original_path(path: &Path) -> Result<PathBuf, String> {
    let value = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| format!("{} contains a NUL byte", path.display()))?;
    let mut failure: *mut c_char = std::ptr::null_mut();
    let original = unsafe { hostBundleOriginalPath(value.as_ptr(), &mut failure) };
    if original.is_null() {
        return Err(take(failure));
    }
    Ok(PathBuf::from(take(original)))
}
