//! The application menu of macOS: the menus of the language host library as the items of a menu bar of the native library
//! (`framework_menu.h`), whose items of the host run the menu event of the host.

use std::ffi::{CString, c_char, c_void};
use std::sync::Mutex;

use soksak_host::framework::AppHandle;
use soksak_host::menu::{Menu, MenuItem};

use super::{c_text, native};
use crate::menu::Modifier;

/// The modifier bits of the key of an item of the host (`SP_FRAMEWORK_MENU_*` of `framework_menu.h`).
pub const MENU_COMMAND: u32 = 1 << 0;
pub const MENU_SHIFT: u32 = 1 << 1;
pub const MENU_CONTROL: u32 = 1 << 2;
pub const MENU_OPTION: u32 = 1 << 3;

type Selected = extern "C" fn(context: *mut c_void, item: u64);

unsafe extern "C" {
    fn sp_framework_menu_bar_create(
        selected: Selected,
        context: *mut c_void,
        bar: *mut *mut c_void,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_menu_bar_add_menu(
        bar: *mut c_void,
        title: *const c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_menu_bar_add_separator(bar: *mut c_void, failure: *mut *mut c_char) -> bool;
    fn sp_framework_menu_bar_add_item(
        bar: *mut c_void,
        title: *const c_char,
        key: *const c_char,
        modifiers: u32,
        item: u64,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_menu_bar_add_role(
        bar: *mut c_void,
        role: *const c_char,
        title: *const c_char,
        failure: *mut *mut c_char,
    ) -> bool;
    fn sp_framework_menu_bar_install(bar: *mut c_void, failure: *mut *mut c_char) -> bool;
    fn sp_framework_menu_bar_discard(bar: *mut c_void);
}

/// The calls of the items of the host of the installed menu, by the number of the item.
static CALLS: Mutex<Vec<Box<dyn Fn() + Send + Sync>>> = Mutex::new(Vec::new());

/// Runs the call of the item that the person chose.
extern "C" fn selected(_context: *mut c_void, item: u64) {
    let calls = crate::frontend::locked(&CALLS, "menu calls");
    let call = usize::try_from(item).ok().and_then(|index| calls.get(index));
    match call {
        Some(call) => call(),
        None => soksak_host::application_log::log_error(
            "menu",
            format!("the menu chose item {item}, which the installed menu does not hold"),
        ),
    }
}

/// A bar of the native library that the adapter builds; a bar that is not installed is discarded when it drops.
struct Bar(*mut c_void);

impl Drop for Bar {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { sp_framework_menu_bar_discard(self.0) };
        }
    }
}

/// Builds the application menu of menus and installs it. The title of a menu without a title, and the start of the
/// title of an item with the application name, is the application name.
pub(crate) fn set_menu(app: &AppHandle, menus: Vec<Menu>) -> Result<(), String> {
    let name = "Soksak";
    let mut calls: Vec<Box<dyn Fn() + Send + Sync>> = Vec::new();
    let mut bar = Bar(std::ptr::null_mut());
    native("menu", |failure| unsafe {
        sp_framework_menu_bar_create(selected, std::ptr::null_mut(), &mut bar.0, failure)
    })?;
    for submenu in menus {
        // default: a menu without a title takes the application name, as packages/host/tauriv2/src/menu.rs:25-26 does.
        let title = c_text(
            &submenu.title.unwrap_or_else(|| name.to_string()),
            "menu title",
        )?;
        native("menu", |failure| unsafe {
            sp_framework_menu_bar_add_menu(bar.0, title.as_ptr(), failure)
        })?;
        for item in submenu.items {
            add_item(app, &bar, name, item, &mut calls)?;
        }
    }
    // The calls take the numbers of the items of the bar before the bar replaces the installed menu.
    *crate::frontend::locked(&CALLS, "menu calls") = calls;
    native("menu", |failure| unsafe {
        sp_framework_menu_bar_install(bar.0, failure)
    })?;
    bar.0 = std::ptr::null_mut();
    Ok(())
}

/// Adds an item of the host with its call, its title and its key.
fn add_host_item(
    bar: &Bar,
    title: &str,
    key: Option<&str>,
    call: Box<dyn Fn() + Send + Sync>,
    calls: &mut Vec<Box<dyn Fn() + Send + Sync>>,
) -> Result<(), String> {
    let title = c_text(title, "item title")?;
    let (key, modifiers) = match key {
        Some(key) => {
            let (equivalent, modifiers) = key_equivalent(key)?;
            (Some(c_text(&equivalent, "item key")?), modifiers)
        }
        None => (None, 0),
    };
    let number = calls.len() as u64;
    native("menu", |failure| unsafe {
        sp_framework_menu_bar_add_item(
            bar.0,
            title.as_ptr(),
            key.as_ref().map_or(std::ptr::null(), |key| key.as_ptr()),
            modifiers,
            number,
            failure,
        )
    })?;
    calls.push(call);
    Ok(())
}

/// Adds one item of the menu model to the last menu of the bar.
fn add_item(
    app: &AppHandle,
    bar: &Bar,
    name: &str,
    item: MenuItem,
    calls: &mut Vec<Box<dyn Fn() + Send + Sync>>,
) -> Result<(), String> {
    match item {
        MenuItem::Separator => native("menu", |failure| unsafe {
            sp_framework_menu_bar_add_separator(bar.0, failure)
        }),
        MenuItem::Command { id, title, key } => {
            let event_app = app.clone();
            add_host_item(
                bar,
                &title,
                key,
                Box::new(move || soksak_host::menu_event(&event_app, id)),
                calls,
            )
        }
        MenuItem::Predefined {
            role,
            title,
            with_app_name,
        } => {
            let title = title.map(|title| {
                if with_app_name {
                    format!("{name} {title}")
                } else {
                    title
                }
            });
            // The predefined quit item of the framework sends terminate:, which ends the application without the saves of the
            // host quit, so Quit is an item of the host whose event runs the host quit (docs/spec/hosts.md, Quit request).
            if role == "quit" {
                let key = soksak_host::menu::item_key("app", "quit")?;
                let title = title.ok_or("the quit item has no title")?;
                let quit = app.clone();
                return add_host_item(bar, &title, Some(key), Box::new(move || quit.quit()), calls);
            }
            let role = c_text(role, "item role")?;
            let title = title
                .map(|title| c_text(&title, "item title"))
                .transpose()?;
            native("menu", |failure| unsafe {
                sp_framework_menu_bar_add_role(
                    bar.0,
                    role.as_ptr(),
                    title
                        .as_ref()
                        .map_or(std::ptr::null(), |title: &CString| title.as_ptr()),
                    failure,
                )
            })
        }
    }
}

/// Converts a key of the contract table into the key equivalent and the modifier bits of the native menu.
pub fn key_equivalent(key: &str) -> Result<(String, u32), String> {
    let (modifiers, key) = crate::menu::menu_key(key)?;
    let mut bits = 0;
    for modifier in modifiers {
        bits |= match modifier {
            Modifier::Command => MENU_COMMAND,
            Modifier::Shift => MENU_SHIFT,
            Modifier::Control => MENU_CONTROL,
            Modifier::Option => MENU_OPTION,
        };
    }
    Ok((key, bits))
}
