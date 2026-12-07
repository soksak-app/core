//! The application appearance owner of the process (docs/spec/hosts.md#application-appearance). The implementation is
//! appearance.m of packages/native.

use std::sync::atomic::{AtomicBool, Ordering};

use block2::{Block, RcBlock};

/// Whether the observer of the process is installed.
static WATCHED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn sp_application_appearance_is_dark(dark: *mut bool) -> bool;
    // The block takes the C bool of the library as u8 (native.rs).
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
    // The process holds one observer, which the host refuses to replace before the library, as the Go host does, so a second
    // observer writes no native error record; an observer that the library refuses holds nothing.
    if WATCHED.swap(true, Ordering::SeqCst) {
        return Err("the application appearance is already watched".into());
    }
    let block = RcBlock::new(move |dark: u8| changed(dark != 0));
    if unsafe { sp_appearance_observe(&block) } {
        Ok(())
    } else {
        WATCHED.store(false, Ordering::SeqCst);
        Err(
            "the application appearance observer is refused (sp_appearance_observe, see the native error record)".into(),
        )
    }
}
