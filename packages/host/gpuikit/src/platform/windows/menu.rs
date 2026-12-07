//! The application menu of Windows: the menus of the language host library as the menu of the GPUI window of each main web
//! view, built by muda, the menu library of tao and Tauri (`menu_bar.rs`), which installs it with SetMenu and receives the
//! WM_COMMAND of a chosen item in a subclass of the window, as the Tauri framework adapter installs its menu on Windows. The
//! page title bar makes the whole window the client area, and Windows places a menu bar in the non-client area under the
//! caption, so the bar has no place there and each window hides it after the install, with muda, as the Tauri framework
//! adapter hides it; the window keeps the subclass and the items, and the page shows the titles of the menu
//! (docs/spec/hosts.md#menu-titles). GPUI
//! keeps the menus of `set_menus` on Windows without showing them (`WindowsPlatform::set_menus` of gpui-pre-windows 0.3.15
//! only stores them), so the menu interface of GPUI gives Windows neither a menu bar nor its keys. The keys of the items are
//! the accelerator table of the menu, which a message loop translates with TranslateAcceleratorW before it dispatches a key
//! message; Tauri translates them in the message hook of the event loop of tao, and the message loop of GPUI has no hook, so a
//! WH_GETMESSAGE hook of the main thread translates each key message of a window of the host that the loop takes from the
//! queue.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use ::windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::Threading::GetCurrentThreadId;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GA_ROOT, GetAncestor, GetPropW, HACCEL, HC_ACTION, MSG, PM_REMOVE, RemovePropW,
    SetPropW, SetWindowsHookExW, TranslateAcceleratorW, WH_GETMESSAGE, WM_KEYDOWN, WM_NULL,
    WM_SYSKEYDOWN,
};
use ::windows::core::HSTRING;
use soksak_host::framework::WindowEvent;
use soksak_host::menu::Menu;

use super::menu_bar;

thread_local! {
    /// The installed menu, which every window of the host shows.
    static MENU: RefCell<Option<muda::Menu>> = const { RefCell::new(None) };
    /// The GPUI windows of the main web views of the host, which show the installed menu until they are destroyed.
    static WINDOWS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// Whether the key hook of the main thread is installed; it stays installed for the life of the process.
    static KEYS: Cell<bool> = const { Cell::new(false) };
}

/// Builds the menu of menus, shows it in every window of the host in place of the menu that it showed, and passes the id of
/// each chosen item of the host to selected.
pub fn set_menu(
    menus: Vec<Menu>,
    selected: impl Fn(&str) + Send + Sync + 'static,
) -> Result<(), String> {
    install_key_hook()?;
    let menu = menu_bar::application_menu(menus)?;
    menu_bar::handle_selection(selected);
    let previous = MENU.with(|installed| installed.borrow_mut().take());
    for window in WINDOWS.with(|windows| windows.borrow().clone()) {
        if let Some(previous) = &previous {
            // SAFETY: the window is a live window of this thread, which leaves the list when it is destroyed.
            unsafe { previous.remove_for_hwnd(window as isize) }
                .map_err(|error| format!("the previous menu stays in a window: {error}"))?;
        }
        show(&menu, window)?;
    }
    MENU.with(|installed| *installed.borrow_mut() = Some(menu));
    Ok(())
}

/// Shows the installed menu in window, the GPUI window of a new main web view, and in that window after each later
/// `set_menu`, until the window is destroyed.
pub fn add_window(window: *mut c_void) -> Result<(), String> {
    let key = window as usize;
    super::window::observe(
        window,
        Box::new(move |event| {
            if *event == WindowEvent::Destroyed {
                WINDOWS.with(|windows| windows.borrow_mut().retain(|known| *known != key));
                // The property list of a window is emptied before the window is destroyed, and WM_DESTROY comes before; a
                // window that took no menu has no property.
                let (window, name) = (
                    HWND(key as *mut c_void),
                    HSTRING::from(soksak_host::menu::WINDOW_MENU_PROPERTY),
                );
                // SAFETY: the window is still a window in WM_DESTROY.
                if unsafe { GetPropW(window, &name) }.is_invalid() {
                    return;
                }
                // SAFETY: as above.
                if let Err(error) = unsafe { RemovePropW(window, &name) } {
                    soksak_host::application_log::log_error(
                        "application menu",
                        format!("the menu property of a closed window stays: {error}"),
                    );
                }
            }
        }),
    )?;
    WINDOWS.with(|windows| windows.borrow_mut().push(key));
    MENU.with(|installed| match installed.borrow().as_ref() {
        Some(menu) => show(menu, key),
        None => Ok(()),
    })
}

/// Installs menu in window and hides its menu bar, which has no place under the page title bar.
fn show(menu: &muda::Menu, window: usize) -> Result<(), String> {
    // SAFETY: the window is a live window of this thread, which leaves the list of the windows when it is destroyed.
    unsafe { menu.init_for_hwnd(window as isize) }
        .map_err(|error| format!("the menu is not installed in the window: {error}"))?;
    // SAFETY: as above; muda installed the menu in the window just before.
    unsafe { menu.hide_for_hwnd(window as isize) }
        .map_err(|error| format!("the menu bar of the window is not hidden: {error}"))?;
    // The host reads the menu of the window from this property, because the window shows no menu bar.
    // SAFETY: as above; the popup menu lives while the installed menu does, which the next set_menu replaces with the
    // property.
    unsafe {
        SetPropW(
            HWND(window as *mut c_void),
            &HSTRING::from(soksak_host::menu::WINDOW_MENU_PROPERTY),
            Some(HANDLE(muda::ContextMenu::hpopupmenu(menu) as *mut c_void)),
        )
    }
    .map_err(|error| format!("the window does not take the menu property: {error}"))
}

/// The popup menu of the installed menu, which holds the submenus of the menu with the same items and the same command ids, or
/// None before the first `set_menu`. The window tests read it; the host reads the menu from the window property.
#[cfg(feature = "test-seam")]
pub fn popup_menu() -> Option<isize> {
    MENU.with(|installed| {
        installed
            .borrow()
            .as_ref()
            .map(muda::ContextMenu::hpopupmenu)
    })
}

/// Installs the key hook on the main thread once.
fn install_key_hook() -> Result<(), String> {
    if KEYS.get() {
        return Ok(());
    }
    // SAFETY: the hook belongs to the calling thread, which is the main thread of GPUI, and its procedure stays valid for the
    // life of the process.
    unsafe {
        SetWindowsHookExW(
            WH_GETMESSAGE,
            Some(translate_keys),
            None,
            GetCurrentThreadId(),
        )
    }
    .map_err(|error| format!("the key hook of the menu is not installed: {error}"))?;
    KEYS.set(true);
    Ok(())
}

/// The WH_GETMESSAGE hook procedure: a key message that the loop takes from the queue and that the accelerator table of the
/// menu translates into the WM_COMMAND of an item becomes WM_NULL, so the loop does not dispatch the key as well, as the loop of
/// tao skips a message that its hook translated.
unsafe extern "system" fn translate_keys(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && wparam.0 as u32 == PM_REMOVE.0 {
        // SAFETY: for HC_ACTION the system passes the message that the loop takes from the queue, which the hook may change.
        let message = unsafe { &mut *(lparam.0 as *mut MSG) };
        if translate(message) {
            message.message = WM_NULL;
        }
    }
    // SAFETY: the hook passes the message on to the next hook of the thread.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Translates a key message of a window of the host, or of a child window of one, with the accelerator table of the installed
/// menu, which sends the WM_COMMAND of the item of the key to the window of the host. It answers whether the key was an item.
fn translate(message: &MSG) -> bool {
    if message.message != WM_KEYDOWN && message.message != WM_SYSKEYDOWN {
        return false;
    }
    // SAFETY: GetAncestor accepts any window handle and answers no window for a handle that names none.
    let window = unsafe { GetAncestor(message.hwnd, GA_ROOT) };
    if !WINDOWS.with(|windows| windows.borrow().contains(&(window.0 as usize))) {
        return false;
    }
    // The table is read before the translation, whose WM_COMMAND may run a command that installs another menu.
    let Some(table) = MENU.with(|installed| installed.borrow().as_ref().map(muda::Menu::haccel))
    else {
        return false;
    };
    // SAFETY: the window is a live window of this thread, the table belongs to the installed menu, and the message is valid for
    // the call.
    unsafe { TranslateAcceleratorW(window, HACCEL(table as *mut c_void), message) != 0 }
}
