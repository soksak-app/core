//! The system facts of Linux (host_api_system.h).

unsafe extern "C" {
    fn main_sp_application_active() -> bool;
}

/// Whether a window of the application holds the focus of the window manager.
pub fn application_active() -> Result<bool, String> {
    // SAFETY: the function takes no arguments.
    Ok(unsafe { main_sp_application_active() })
}
