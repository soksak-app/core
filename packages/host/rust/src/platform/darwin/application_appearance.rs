//! The application appearance owner of the process (docs/spec/hosts.md#application-appearance). The implementation is
//! appearance.m of packages/native.

use std::ffi::c_void;

use super::native::block_bool;

unsafe extern "C" {
    fn sp_application_appearance_is_dark(dark: *mut bool) -> bool;
    fn sp_appearance_observe(report: *mut c_void) -> bool;
}

/// Returns whether the effective appearance of the application is dark.
pub fn is_dark() -> Result<bool, String> {
    let mut dark = false;
    if unsafe { sp_application_appearance_is_dark(&mut dark) } {
        Ok(dark)
    } else {
        Err("the application appearance is not known (sp_application_appearance_is_dark, see the native error record)".into())
    }
}

/// Starts the observer; changed runs on the main thread with the dark flag of each change (appearance.h).
pub fn observe(changed: crate::appearance::Changed) -> Result<(), String> {
    let block = block_bool(changed);
    if unsafe { sp_appearance_observe(block.as_ptr()) } {
        Ok(())
    } else {
        Err(
            "the application appearance observer is refused (sp_appearance_observe, see the native error record)".into(),
        )
    }
}
