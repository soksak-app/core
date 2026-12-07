//! The system preferred language and the Dock menu. Windows has no Dock: the menu of the taskbar button of an application is
//! its jump list, so the items of the Dock menu are the tasks of the jump list of the application identifier
//! (application_identifier.rs). Windows starts a program with the arguments of a task, so each task starts the program with
//! the deep link of the declared command of its item, which the deep link of the application arguments delivers to the
//! running process (docs/spec/hosts.md#application-arguments). The host builds no application menu on Windows yet, so the
//! application menu returns "not implemented on windows" (unsupported).

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use ::windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use ::windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use ::windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use ::windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use ::windows::Win32::System::Variant::VT_LPWSTR;
use ::windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use ::windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use ::windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};
use ::windows::core::{HSTRING, Interface, PWSTR};
use serde_json::Value;

use super::application_identifier;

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
