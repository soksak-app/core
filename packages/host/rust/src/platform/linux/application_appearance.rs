//! The application appearance owner of the process (docs/spec/hosts.md#application-appearance), the appearance observer of the
//! native library (host_api_appearance.h). Each change of the dark flag arrives through the host callback appearance_changed.

use std::cell::RefCell;

unsafe extern "C" {
    fn main_sp_application_appearance_is_dark(dark: *mut bool) -> bool;
    fn main_sp_appearance_observe() -> bool;
}

thread_local! {
    /// The function that receives each change, held on the main thread, which starts the observer and receives its changes.
    /// There is one observer per process, so only one is kept.
    static CHANGED: RefCell<Option<crate::appearance::Changed>> = const { RefCell::new(None) };
}

/// The callback appearance_changed: gives the dark flag of a change to the function of observe.
pub extern "C" fn changed(dark: bool) {
    let delivered = CHANGED.with(|changed| match changed.borrow().as_ref() {
        Some(changed) => {
            changed(dark);
            true
        }
        None => false,
    });
    if !delivered {
        eprintln!(
            "native callback appearance_changed arrived on a thread without the appearance observer"
        );
        std::process::abort();
    }
}

/// Returns whether the effective appearance of the application is dark.
pub fn is_dark() -> Result<bool, String> {
    let mut dark = false;
    // SAFETY: the library writes the flag.
    if unsafe { main_sp_application_appearance_is_dark(&mut dark) } {
        Ok(dark)
    } else {
        Err("the application appearance is not known (sp_application_appearance_is_dark, see the native error record)".into())
    }
}

/// Starts the observer; changed runs on the main thread with the dark flag of each change. The observer does not report the
/// flag at its start. Call it on the main thread.
pub fn observe(changed: crate::appearance::Changed) -> Result<(), String> {
    let watched = CHANGED.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            return true;
        }
        *slot = Some(changed);
        false
    });
    if watched {
        return Err("the application appearance is already watched".into());
    }
    // SAFETY: the function takes no arguments.
    if unsafe { main_sp_appearance_observe() } {
        Ok(())
    } else {
        CHANGED.with(|slot| *slot.borrow_mut() = None);
        Err(
            "the application appearance observer is refused (sp_appearance_observe, see the native error record)".into(),
        )
    }
}
