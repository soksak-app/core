//! The system preferred language (host_api_dock.h), the application menu, the main window and the Dock menu. The application menu
//! is the GtkMenuBar of a window, and the main window is the active window or the frontmost window of the application
//! (window_facts.h); the library reads both on the main thread. The Dock menu of Linux is the list of the actions of the application
//! in the launcher of the desktop (launcher.h): the desktop entry of the application identifier lists them, and a launcher runs one
//! through the session bus, which the library answers with the new window callback. The application of the launcher actions also
//! receives the deep links of the desktop, which the library delivers with the deep link callback
//! (docs/spec/hosts.md#linux-deep-links).

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

use serde_json::Value;

use super::super::Handle;

unsafe extern "C" {
    fn main_sp_preferred_language() -> *mut c_char;
    fn main_sp_menu_items() -> *mut c_char;
    fn main_sp_menu_select(
        window: usize,
        menu: *const c_char,
        title: *const c_char,
    ) -> *const c_char;
    fn main_sp_app_main_window() -> usize;
    fn installDockMenu(identifier: *const c_char, new_window_title: *const c_char) -> *mut c_char;
    fn main_sp_dock_items() -> *mut c_char;
    fn main_sp_dock_select(title: *const c_char) -> bool;
    fn sp_facts_free(text: *mut c_char);
    fn free(pointer: *mut c_void);
}

/// Returns the main tag of the system preferred language. The caller decides whether that tag is a language of the contract
/// table.
pub fn preferred_language() -> Result<String, String> {
    // SAFETY: the function takes no arguments.
    let value = unsafe { main_sp_preferred_language() };
    if value.is_null() {
        return Ok(String::new());
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
    let tag = unsafe { CStr::from_ptr(value) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(value.cast()) };
    Ok(tag)
}

/// A function that receives the address of a deep link of the desktop.
type LinkReceiver = Box<dyn Fn(String)>;

thread_local! {
    /// The function of the new window action, which the installation holds on the main thread, the thread on which the library
    /// delivers the action.
    static NEW_WINDOW: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    /// The function that receives the address of each deep link of the desktop, which the installation holds on the main thread,
    /// the thread on which the library delivers the links.
    static OPEN_LINK: RefCell<Option<LinkReceiver>> = const { RefCell::new(None) };
}

/// Installs the launcher actions of the application identifier, whose new window action has the title new_window_title and calls
/// new_window on the main thread, and whose application passes the address of each deep link of the desktop to open_link on the main
/// thread. Both functions are held before the registration, so no action and no link arrives before them.
pub fn install_menu(
    identifier: &str,
    new_window_title: &str,
    new_window: Box<dyn Fn()>,
    open_link: LinkReceiver,
) -> Result<(), String> {
    let text = CString::new(identifier)
        .map_err(|_| "application identifier contains a NUL byte".to_string())?;
    let title = CString::new(new_window_title)
        .map_err(|_| "new window title contains a NUL byte".to_string())?;
    NEW_WINDOW.with(|held| *held.borrow_mut() = Some(new_window));
    OPEN_LINK.with(|held| *held.borrow_mut() = Some(open_link));
    // SAFETY: both texts live during the call, which copies them.
    let failure = unsafe { installDockMenu(text.as_ptr(), title.as_ptr()) };
    if failure.is_null() {
        return Ok(());
    }
    NEW_WINDOW.with(|held| held.borrow_mut().take());
    OPEN_LINK.with(|held| held.borrow_mut().take());
    // SAFETY: the library answers a NUL-terminated text that the caller frees with free.
    let message = unsafe { CStr::from_ptr(failure) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the text was allocated by the library with malloc and is not used after this call.
    unsafe { free(failure.cast()) };
    Err(message)
}

/// Receives the new window action of the launcher (the callback dock_new_window), which the library delivers on the main thread
/// only after the installation.
pub extern "C" fn new_window() {
    NEW_WINDOW.with(|held| match held.borrow().as_ref() {
        Some(new_window) => new_window(),
        None => {
            eprintln!("native callback dock_new_window arrived on a thread that holds no new window function");
            std::process::abort()
        }
    })
}

/// Receives the address of a deep link of the desktop (the callback deep_link_opened), which the library delivers on the main thread
/// only after the installation and lends for the call. The session bus carries the address as a D-Bus string, which is UTF-8, so an
/// address that is not UTF-8 is a defect of the library, which the call records as the refusal of the link.
pub extern "C" fn deep_link_opened(address: *mut c_char) {
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    let address = unsafe { CStr::from_ptr(address) };
    let value = match address.to_str() {
        Ok(value) => value.to_owned(),
        Err(error) => {
            crate::application_log::log_error(
                "deep link",
                format!("{}: {error}", address.to_string_lossy()),
            );
            return;
        }
    };
    OPEN_LINK.with(|held| match held.borrow().as_ref() {
        Some(open_link) => open_link(value),
        None => {
            eprintln!("native callback deep_link_opened arrived on a thread that holds no deep link function");
            std::process::abort()
        }
    })
}

/// The titles of the launcher actions in the order of the desktop entry.
pub fn items() -> Result<Value, String> {
    // SAFETY: the function takes no arguments.
    let text = unsafe { main_sp_dock_items() };
    if text.is_null() {
        return Err(
            "Dock menu: the native library read no facts and wrote the reason to the application log".into(),
        );
    }
    // SAFETY: the library answers a NUL-terminated JSON text.
    let parsed = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
        .map_err(|e| format!("Dock menu: {e}"));
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { sp_facts_free(text) };
    parsed
}

/// Runs the launcher action with the title title, as a launcher runs it.
pub fn select(title: &str) -> Result<(), String> {
    let text =
        CString::new(title).map_err(|_| "Dock menu item title contains a NUL byte".to_string())?;
    // SAFETY: the text lives during the call.
    if unsafe { main_sp_dock_select(text.as_ptr()) } {
        Ok(())
    } else {
        Err(format!("Dock menu has no item {title:?}"))
    }
}

/// The application menu of the main window in the host.menu format.
pub fn menu() -> Result<Value, String> {
    // SAFETY: the function takes no arguments.
    let text = unsafe { main_sp_menu_items() };
    if text.is_null() {
        return Err("application menu: the native library read no menu".into());
    }
    // SAFETY: the library answers a NUL-terminated JSON text.
    let parsed = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
        .map_err(|e| format!("application menu: {e}"));
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { sp_facts_free(text) };
    parsed
}

/// Performs the item with the title title in the submenu with the title menu of the menu bar of window. The library answers a
/// failure in a static text, which is not freed.
pub fn menu_select(window: Handle, menu: &str, title: &str) -> Result<(), String> {
    let menu_text = CString::new(menu).map_err(|e| format!("menu title: {e}"))?;
    let title_text = CString::new(title).map_err(|e| format!("menu item title: {e}"))?;
    // SAFETY: both texts are NUL-terminated and live through the call, and the library checks that window is a GtkWindow.
    let failure = unsafe { main_sp_menu_select(window, menu_text.as_ptr(), title_text.as_ptr()) };
    if failure.is_null() {
        return Ok(());
    }
    // SAFETY: the library answers a static NUL-terminated text.
    let reason = unsafe { CStr::from_ptr(failure) }.to_string_lossy();
    Err(format!(
        "window {window} application menu {menu:?} item {title:?}: {reason}"
    ))
}

/// The main window of the application, or 0 when the application shows no window.
pub fn main_window() -> Handle {
    // SAFETY: the function takes no arguments.
    unsafe { main_sp_app_main_window() }
}
