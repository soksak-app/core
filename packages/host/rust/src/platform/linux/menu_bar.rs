//! The menu bar of the gpuikit host on Linux (menu_bar.h): the library shows the menu as a GtkMenuBar at the top of each composition
//! window and delivers the id of a chosen item of the host through the callback menu_selected on the main thread, where the framework
//! adapter runs the host.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::rc::Rc;

unsafe extern "C" {
    fn main_sp_menu_bar_set(menus: *const c_char, error: *mut *mut c_char) -> bool;
    fn free(pointer: *mut c_void);
}

/// A function that receives the id of a chosen item of the host.
type ItemReceiver = Rc<dyn Fn(&str)>;

thread_local! {
    /// The function that receives the id of each chosen item, which the set holds on the main thread, the thread on which the library
    /// delivers the items.
    static SELECTED: RefCell<Option<ItemReceiver>> = const { RefCell::new(None) };
}

/// Replaces the menu of the menu bar with menus, the JSON menu of menu_bar.h, and passes the id of each chosen item of the host to
/// selected on the main thread. A menu that the library refuses keeps the menu and the receiver that it held.
pub fn set_menu_bar(menus: &str, selected: ItemReceiver) -> Result<(), String> {
    super::native::start()?;
    let text = CString::new(menus).map_err(|_| "the menu contains a NUL byte".to_string())?;
    let previous = SELECTED.with(|held| held.borrow_mut().replace(selected));
    let mut error = std::ptr::null_mut();
    // SAFETY: the text lives during the call, which copies what it keeps, and the library writes the error when it refuses.
    if unsafe { main_sp_menu_bar_set(text.as_ptr(), &mut error) } {
        return Ok(());
    }
    SELECTED.with(|held| *held.borrow_mut() = previous);
    if error.is_null() {
        return Err("menu bar: the native library gave no error text".to_string());
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once here.
    let message = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    Err(format!("menu bar: {message}"))
}

/// Receives the id of a chosen item of the host (the callback menu_selected), which the library delivers on the main thread only
/// after a set and lends for the call. The menu of the set is UTF-8, so an id that is not UTF-8 is a defect of the library, which the
/// call records as an error.
pub extern "C" fn selected(id: *mut c_char) {
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    let id = unsafe { CStr::from_ptr(id) };
    let Ok(value) = id.to_str() else {
        crate::application_log::log_error(
            "menu bar",
            format!(
                "the item {} has an id that is not UTF-8",
                id.to_string_lossy()
            ),
        );
        return;
    };
    // The receiver runs outside the borrow, so an item that sets the menu again replaces the receiver.
    match SELECTED.with(|held| held.borrow().clone()) {
        Some(selected) => selected(value),
        None => {
            eprintln!(
                "native callback menu_selected arrived on a thread that holds no menu function"
            );
            std::process::abort()
        }
    }
}
