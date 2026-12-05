//! The application appearance owner of the process (docs/spec/hosts.md#application-appearance). The implementation is
//! appearance.m of packages/native.

use block2::{Block, RcBlock};

unsafe extern "C" {
    fn sp_application_appearance_is_dark(dark: *mut bool) -> bool;
    // The block argument is the one-byte C bool; block2 encodes Rust bool arguments as no type, so the flag arrives as u8.
    fn sp_appearance_observe(report: &Block<dyn Fn(u8)>) -> bool;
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
    let block = RcBlock::new(move |dark: u8| changed(dark != 0));
    if unsafe { sp_appearance_observe(&block) } {
        Ok(())
    } else {
        Err(
            "the application appearance observer is refused (sp_appearance_observe, see the native error record)".into(),
        )
    }
}
