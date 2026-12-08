//! The system preferred language and the Dock menu. Windows has no Dock: the menu of the taskbar button of an application is
//! its jump list, so the items of the Dock menu are the tasks of the jump list of the application identifier
//! (application_identifier.rs). Windows starts a program with the arguments of a task, so each task starts the program with
//! the deep link of the declared command of its item, which the deep link of the application arguments delivers to the
//! running process (docs/spec/hosts.md#application-arguments). The application menu is the menu that the framework adapter
//! gives each window under the window property `soksak.menu`, because each window hides its menu bar, which has no place under
//! the page title bar (docs/spec/hosts.md#menu-titles); the host reads its submenus, items and keys, and runs an item by the
//! WM_COMMAND of its command id, which the subclass of the menu of the framework receives.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::Path;
use std::rc::Rc;

use ::windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use ::windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use ::windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use ::windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use ::windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use ::windows::Win32::System::Threading::GetCurrentThreadId;
use ::windows::Win32::System::Variant::VT_LPWSTR;
use ::windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use ::windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use ::windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetMenuItemCount, GetMenuItemInfoW, GetPropW, HMENU, IsWindow,
    MENUITEMINFOW, MFS_DISABLED, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING,
    MIIM_SUBMENU, SendMessageW, WM_COMMAND,
};
use ::windows::core::{BOOL, HSTRING, Interface, PWSTR};
use serde_json::Value;

use super::application_identifier;
use crate::platform::Handle;

/// The deep link with which the task of the new window item starts the program: the declared command that opens a window.
pub(super) const NEW_WINDOW_LINK: &str = "soksak://core/window.new";

/// An item of the installed menu: its title and the function that it runs.
pub(super) type Item = (String, Rc<dyn Fn()>);

thread_local! {
    /// The items of the installed menu, on the UI thread.
    static ITEMS: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
}

/// The shell link of a task: the program with arguments, titled title.
pub(super) fn task_link(
    program: &Path,
    arguments: &str,
    title: &str,
) -> Result<IShellLinkW, String> {
    let failure = |stage: &'static str| {
        move |error: ::windows::core::Error| format!("jump list task {title:?}: {stage}: {error}")
    };
    // SAFETY: the class and the interface are the shell link of the system, and the texts live during each call.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(failure("ShellLink"))?;
        link.SetPath(&HSTRING::from(program.as_os_str()))
            .map_err(failure("SetPath"))?;
        link.SetArguments(&HSTRING::from(arguments))
            .map_err(failure("SetArguments"))?;
        let store: IPropertyStore = link.cast().map_err(failure("IPropertyStore"))?;
        let mut text: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let value = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_LPWSTR,
                    Anonymous: PROPVARIANT_0_0_0 {
                        pwszVal: PWSTR(text.as_mut_ptr()),
                    },
                    ..Default::default()
                }),
            },
        };
        // The store copies the text; the value holds memory of Rust, which the drop of text frees, so it is not cleared.
        let set = store.SetValue(&PKEY_Title, &value);
        std::mem::forget(value);
        set.map_err(failure("Title"))?;
        store.Commit().map_err(failure("Commit"))?;
        Ok(link)
    }
}

/// Replaces the tasks of the jump list of application with tasks, each a title and the arguments of the program.
pub(super) fn write_jump_list(
    application: &str,
    program: &Path,
    tasks: &[(&str, &str)],
) -> Result<(), String> {
    let failure = |stage: &'static str| {
        move |error: ::windows::core::Error| format!("jump list: {stage}: {error}")
    };
    // SAFETY: the classes and the interfaces are the destination list and the object collection of the system, and the texts
    // live during each call.
    unsafe {
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)
                .map_err(failure("DestinationList"))?;
        list.SetAppID(&HSTRING::from(application))
            .map_err(failure("SetAppID"))?;
        let mut slots = 0u32;
        let _removed: IObjectArray = list.BeginList(&mut slots).map_err(failure("BeginList"))?;
        let filled = (|| {
            let collection: IObjectCollection =
                CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)
                    .map_err(failure("EnumerableObjectCollection"))?;
            for (title, arguments) in tasks {
                collection
                    .AddObject(&task_link(program, arguments, title)?)
                    .map_err(failure("AddObject"))?;
            }
            let array: IObjectArray = collection.cast().map_err(failure("IObjectArray"))?;
            list.AddUserTasks(&array).map_err(failure("AddUserTasks"))?;
            list.CommitList().map_err(failure("CommitList"))
        })();
        if let Err(reason) = filled {
            return Err(match list.AbortList() {
                Ok(()) => reason,
                Err(error) => format!("{reason}; AbortList: {error}"),
            });
        }
        Ok(())
    }
}

/// Installs the jump list with the new window item with the title new_window_title that the host takes from its menu table,
/// which runs new_window. Call it on the UI thread.
pub fn install_menu(new_window_title: &str, new_window: Box<dyn Fn()>) -> Result<(), String> {
    let application = application_identifier::get("the jump list")?;
    let program = std::env::current_exe()
        .map_err(|error| format!("jump list: the program path is unknown: {error}"))?;
    write_jump_list(
        application,
        &program,
        &[(new_window_title, NEW_WINDOW_LINK)],
    )?;
    ITEMS.with(|items| {
        *items.borrow_mut() = vec![(new_window_title.to_string(), Rc::from(new_window))]
    });
    Ok(())
}

/// The titles of the items of the installed menu, in their order. Call it on the UI thread.
pub fn items() -> Value {
    ITEMS.with(|items| {
        Value::from(
            items
                .borrow()
                .iter()
                .map(|(title, _)| title.as_str())
                .collect::<Vec<_>>(),
        )
    })
}

/// Runs the item with the title title, as a task of the jump list runs it in the running process. Call it on the UI thread.
pub fn select(title: &str) -> Result<(), String> {
    // The function runs after the borrow ends, so a function that changes the menu does not find it borrowed.
    let run = ITEMS.with(|items| {
        items
            .borrow()
            .iter()
            .find(|(item, _)| item == title)
            .map(|(_, run)| run.clone())
            .ok_or_else(|| format!("Dock menu has no item {title:?}"))
    })?;
    run();
    Ok(())
}

/// One item of a menu of Windows: its title without the mnemonic marks, the text of its key after the tab, its command id, its
/// submenu, and whether it is a separator or disabled.
pub(super) struct MenuEntry {
    pub(super) title: String,
    pub(super) key: String,
    pub(super) id: u32,
    pub(super) submenu: Option<HMENU>,
    pub(super) separator: bool,
    pub(super) disabled: bool,
}

/// The items of menu in their order.
pub(super) fn menu_entries(menu: HMENU) -> Result<Vec<MenuEntry>, String> {
    // SAFETY: GetMenuItemCount accepts any menu handle and answers -1 for one that names no menu.
    let count = unsafe { GetMenuItemCount(Some(menu)) };
    if count < 0 {
        return Err(format!(
            "application menu: GetMenuItemCount: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let mut entries = Vec::new();
    for position in 0..count as u32 {
        let mut info = MENUITEMINFOW {
            cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING | MIIM_SUBMENU,
            ..Default::default()
        };
        let read = |info: &mut MENUITEMINFOW| {
            // SAFETY: info is valid for the call, and its buffer, when it has one, holds cch characters.
            unsafe { GetMenuItemInfoW(menu, position, true, info) }
                .map_err(|error| format!("application menu: GetMenuItemInfoW: {error}"))
        };
        // The first read answers the length of the text, the second the text.
        read(&mut info)?;
        let mut text = vec![0u16; info.cch as usize + 1];
        info.cch += 1;
        info.dwTypeData = PWSTR(text.as_mut_ptr());
        read(&mut info)?;
        text.truncate(info.cch as usize);
        let text = String::from_utf16(&text)
            .map_err(|error| format!("application menu: an item text is not UTF-16: {error}"))?;
        // An item without a key has no tab in its text.
        let (label, key) = match text.split_once('\t') {
            Some((label, key)) => (label, key),
            None => (text.as_str(), ""),
        };
        entries.push(MenuEntry {
            title: without_mnemonics(label),
            key: key.to_string(),
            id: info.wID,
            submenu: (!info.hSubMenu.is_invalid()).then_some(info.hSubMenu),
            separator: info.fType.0 & MFT_SEPARATOR.0 != 0,
            disabled: info.fState.0 & MFS_DISABLED.0 != 0,
        });
    }
    Ok(entries)
}

/// The title of a menu item as the person reads it: `&&` is an ampersand, and a single `&` marks the next letter as the
/// mnemonic of the item.
pub(super) fn without_mnemonics(label: &str) -> String {
    let mut title = String::new();
    let mut characters = label.chars();
    while let Some(character) = characters.next() {
        if character != '&' {
            title.push(character);
        } else if let Some(next) = characters.next() {
            title.push(next);
        }
    }
    title
}

/// The key of a menu item in the host.menu format from the key text of a Windows menu, such as `Ctrl+Shift+Z`: the modifiers
/// `opt`, `shift` and `cmd`, in that order, joined by `+` before the key, a character in lower case or the name of a key without
/// a character. The command key of the contract is the control key on Windows. A key with a modifier that host.menu does not
/// name gives no key, and the reason goes to the application log, as on Linux.
pub(super) fn host_menu_key(text: &str, title: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let (mut control, mut shift, mut alt) = (false, false, false);
    let mut rest = text;
    loop {
        if let Some(after) = rest.strip_prefix("Ctrl+") {
            (control, rest) = (true, after);
        } else if let Some(after) = rest.strip_prefix("Shift+") {
            (shift, rest) = (true, after);
        } else if let Some(after) = rest.strip_prefix("Alt+") {
            (alt, rest) = (true, after);
        } else {
            break;
        }
    }
    if rest.is_empty() || (rest.contains('+') && rest.len() > 1) {
        super::application_log::log_error(
            "application menu",
            format!(
                "the key {text} of the menu item {title} holds a modifier that host.menu does not name"
            ),
        );
        return String::new();
    }
    let mut key = String::new();
    for (named, name) in [(alt, "opt+"), (shift, "shift+"), (control, "cmd+")] {
        if named {
            key.push_str(name);
        }
    }
    if rest.chars().count() == 1 {
        key.push_str(&rest.to_lowercase());
    } else {
        key.push_str(rest);
    }
    key
}

/// The menu that window gives the host under the window property of the application menu, or None.
fn window_menu(window: HWND) -> Option<HMENU> {
    let name = HSTRING::from(crate::menu::WINDOW_MENU_PROPERTY);
    // SAFETY: GetPropW accepts any window handle and answers no handle for a window without the property.
    let menu = unsafe { GetPropW(window, &name) };
    (!menu.is_invalid()).then_some(HMENU(menu.0))
}

/// The application menu in the host.menu format: the menu of the top-level windows of the UI thread, which every window of the
/// application holds. Call it on the UI thread.
pub fn menu() -> Result<Value, String> {
    unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: the enumeration passes the list of menu, which lives during EnumThreadWindows.
        let found = unsafe { &mut *(found.0 as *mut Vec<isize>) };
        if let Some(menu) = window_menu(window) {
            found.push(menu.0 as isize);
        }
        BOOL(1)
    }
    let mut found: Vec<isize> = Vec::new();
    // EnumThreadWindows answers FALSE for a thread without a top-level window, which the empty list states.
    // SAFETY: the procedure reads the list only during the call.
    let _enumerated = unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(visit),
            LPARAM(&mut found as *mut Vec<isize> as isize),
        )
    };
    let Some(&first) = found.first() else {
        return Err(
            "application menu: no window of the application holds the application menu".into(),
        );
    };
    if found.iter().any(|menu| *menu != first) {
        return Err("application menu: the windows of the application hold different menus".into());
    }
    let mut menus = Vec::new();
    for submenu in menu_entries(HMENU(first as *mut c_void))? {
        let Some(items) = submenu.submenu.filter(|_| !submenu.separator) else {
            continue;
        };
        let items = menu_entries(items)?
            .into_iter()
            .filter(|item| !item.separator)
            .map(|item| {
                serde_json::json!({
                    "title": item.title,
                    "key": host_menu_key(&item.key, &item.title),
                })
            })
            .collect::<Vec<_>>();
        menus.push(serde_json::json!({ "title": submenu.title, "items": items }));
    }
    Ok(Value::from(menus))
}

/// Performs the item with the title title in the submenu with the title menu of the menu of window: the window receives the
/// WM_COMMAND of the item, which the subclass of the menu of the framework runs, and the call returns after it ran.
pub fn menu_select(window: Handle, menu: &str, title: &str) -> Result<(), String> {
    let failure = |reason: &str| {
        format!("window {window} application menu {menu:?} item {title:?}: {reason}")
    };
    let native = HWND(window as *mut c_void);
    // SAFETY: IsWindow accepts any value.
    if !unsafe { IsWindow(Some(native)) }.as_bool() {
        return Err(failure("the window is missing"));
    }
    let root =
        window_menu(native).ok_or_else(|| failure("the window holds no application menu"))?;
    let submenu = menu_entries(root)
        .map_err(|error| failure(&error))?
        .into_iter()
        .find(|entry| !entry.separator && entry.title == menu)
        .and_then(|entry| entry.submenu)
        .ok_or_else(|| failure("the menu is missing"))?;
    let item = menu_entries(submenu)
        .map_err(|error| failure(&error))?
        .into_iter()
        .find(|entry| !entry.separator && entry.title == title)
        .ok_or_else(|| failure("the item is missing"))?;
    if item.submenu.is_some() || item.disabled {
        return Err(failure("the item has no action"));
    }
    // SAFETY: the window is a window of this thread, which handles the message before SendMessageW returns.
    unsafe {
        SendMessageW(
            native,
            WM_COMMAND,
            Some(WPARAM(item.id as usize)),
            Some(LPARAM(0)),
        )
    };
    Ok(())
}

/// The title of a property store, for the tests of the tasks.
#[cfg(test)]
pub(super) fn title_of(link: &IShellLinkW) -> Result<String, String> {
    let key: *const ::windows::Win32::Foundation::PROPERTYKEY = &PKEY_Title;
    // SAFETY: the link is a shell link of the system, and the value is cleared once after the copy of its text.
    unsafe {
        let store: IPropertyStore = link.cast().map_err(|error| error.to_string())?;
        let mut value = store.GetValue(key).map_err(|error| error.to_string())?;
        let text = value.Anonymous.Anonymous.Anonymous.pwszVal.to_string();
        ::windows::Win32::System::Com::StructuredStorage::PropVariantClear(&mut value)
            .map_err(|error| error.to_string())?;
        text.map_err(|error| error.to_string())
    }
}

/// Returns the main tag of the first preferred UI language of the user (GetUserPreferredUILanguages), for example "ko" of
/// "ko-KR". The caller decides whether that tag is a language of the contract table.
pub fn preferred_language() -> Result<String, String> {
    main_language_tag(&preferred_ui_languages()?)
}

/// The preferred UI languages of the user as language names, in the order of the preference.
pub(super) fn preferred_ui_languages() -> Result<Vec<String>, String> {
    let failure = |error: ::windows::core::Error| {
        format!("preferred language: GetUserPreferredUILanguages: {error}")
    };
    let (mut count, mut length) = (0u32, 0u32);
    // SAFETY: the first call writes the count and the length of the list, which has no buffer yet.
    unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length) }
        .map_err(failure)?;
    let mut buffer = vec![0u16; length as usize];
    // SAFETY: the buffer holds length characters, the length that the first call wrote.
    unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut length,
        )
    }
    .map_err(failure)?;
    // The list is a sequence of names that each end with a NUL, and an empty name ends it.
    buffer
        .split(|&unit| unit == 0)
        .take_while(|name| !name.is_empty())
        .map(|name| {
            String::from_utf16(name).map_err(|error| {
                format!("preferred language: a language name is not UTF-16: {error}")
            })
        })
        .collect()
}

/// The primary subtag of the first language name in lower case: the part before the first hyphen of a BCP 47 name, as the
/// Linux host takes the part before the territory.
pub(super) fn main_language_tag(languages: &[String]) -> Result<String, String> {
    match languages.first() {
        Some(first) if !first.is_empty() => Ok(first
            .split('-')
            .next()
            .expect("split yields a first part")
            .to_lowercase()),
        _ => Err("preferred language: GetUserPreferredUILanguages names no language".to_string()),
    }
}

#[cfg(test)]
#[path = "dock_test.rs"]
mod tests;
