use std::cell::Cell;
use std::rc::Rc;

use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use ::windows::Win32::UI::Shell::{DestinationList, ICustomDestinationList};
use ::windows::core::HSTRING;

use super::{
    ITEMS, NEW_WINDOW_LINK, items, main_language_tag, preferred_language, preferred_ui_languages,
    select, task_link, title_of, write_jump_list,
};

/// The title of the new window item in the menu table of the host for Korean.
const NEW_WINDOW: &str = "새 창";

// contract: platform.windows.preferred-language.main-tag
#[test]
fn the_preferred_language_is_the_main_tag_of_the_first_language() {
    for (languages, want) in [
        (vec!["ko-KR", "en-US"], "ko"),
        (vec!["EN-us"], "en"),
        (vec!["zh-Hant-TW"], "zh"),
        (vec!["fil"], "fil"),
    ] {
        let languages: Vec<String> = languages.into_iter().map(String::from).collect();
        assert_eq!(main_language_tag(&languages), Ok(want.to_string()));
    }
    assert_eq!(
        main_language_tag(&[]),
        Err("preferred language: GetUserPreferredUILanguages names no language".to_string())
    );
}

// contract: platform.windows.preferred-language.main-tag
#[test]
fn the_preferred_language_reads_the_first_preferred_ui_language_of_the_user() {
    let languages = preferred_ui_languages().expect("the preferred UI languages");
    let first = languages[0].to_lowercase();
    let want = first.split('-').next().expect("a primary subtag");
    assert_eq!(preferred_language(), Ok(want.to_string()));
}

/// Joins the single-threaded apartment of COM on the thread of the test, as the UI thread of the frameworks does.
fn apartment() {
    // SAFETY: the test thread has not initialized COM in another apartment.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .expect("COM apartment");
}

// contract: platform.windows.dock.jump-list-tasks
#[test]
fn a_task_starts_the_program_with_the_deep_link_of_its_item() {
    apartment();
    let program = std::env::current_exe().expect("program");
    let link = task_link(&program, NEW_WINDOW_LINK, NEW_WINDOW).expect("task");
    let mut path = [0u16; 512];
    let mut arguments = [0u16; 512];
    // SAFETY: the buffers outlive the calls, which write NUL-terminated texts.
    unsafe {
        link.GetPath(&mut path, std::ptr::null_mut(), 0)
            .expect("path");
        link.GetArguments(&mut arguments).expect("arguments");
    }
    let text = |units: &[u16]| {
        String::from_utf16_lossy(
            &units[..units.iter().position(|&u| u == 0).unwrap_or(units.len())],
        )
    };
    assert_eq!(text(&path), program.display().to_string());
    assert_eq!(text(&arguments), "soksak://core/window.new");
    assert_eq!(title_of(&link), Ok("새 창".to_string()));
}

// contract: platform.windows.dock.jump-list-tasks
#[test]
fn the_jump_list_of_the_application_takes_the_tasks() {
    apartment();
    let application = "app.soksak.test.jumplist";
    let program = std::env::current_exe().expect("program");
    let written = write_jump_list(application, &program, &[(NEW_WINDOW, NEW_WINDOW_LINK)]);
    // SAFETY: the destination list is the class of the system, and the identifier lives during the call.
    let deleted = unsafe {
        CoCreateInstance::<_, ICustomDestinationList>(&DestinationList, None, CLSCTX_INPROC_SERVER)
            .and_then(|list| list.DeleteList(&HSTRING::from(application)))
    };
    assert_eq!(written, Ok(()));
    deleted.expect("remove the jump list of the test application");
}

// contract: platform.windows.dock.items-run-their-command
#[test]
fn an_item_runs_its_function_and_an_unknown_title_is_refused() {
    let ran = Rc::new(Cell::new(0));
    let counted = ran.clone();
    ITEMS.with(|items| {
        *items.borrow_mut() = vec![(
            NEW_WINDOW.to_string(),
            Rc::new(move || counted.set(counted.get() + 1)) as Rc<dyn Fn()>,
        )]
    });
    assert_eq!(items(), serde_json::json!(["새 창"]));
    assert_eq!(select("새 창"), Ok(()));
    assert_eq!(ran.get(), 1);
    assert_eq!(
        select("Quit"),
        Err("Dock menu has no item \"Quit\"".to_string())
    );
}

thread_local! {
    /// The command ids of the WM_COMMAND messages that the menu window of the test thread received.
    static COMMANDS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

unsafe extern "system" fn menu_window_proc(
    window: ::windows::Win32::Foundation::HWND,
    message: u32,
    wparam: ::windows::Win32::Foundation::WPARAM,
    lparam: ::windows::Win32::Foundation::LPARAM,
) -> ::windows::Win32::Foundation::LRESULT {
    if message == ::windows::Win32::UI::WindowsAndMessaging::WM_COMMAND {
        COMMANDS.with(|commands| commands.borrow_mut().push((wparam.0 & 0xFFFF) as u32));
        return ::windows::Win32::Foundation::LRESULT(0);
    }
    // SAFETY: the procedure passes the other messages of its window on.
    unsafe {
        ::windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(window, message, wparam, lparam)
    }
}

/// A hidden top-level window of the test thread that holds, under the window property of the application menu, a menu as the
/// framework adapters give it: the File menu with Settings (`Ctrl+,`), a separator, Text Larger (`Ctrl+Shift+=`) and a disabled
/// item, with the mnemonic marks of a Windows menu.
fn menu_window() -> ::windows::Win32::Foundation::HWND {
    use ::windows::Win32::Foundation::HANDLE;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
        MF_STRING, RegisterClassW, SetPropW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPED,
    };
    use ::windows::core::w;

    static CLASS: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| {
        let class = WNDCLASSW {
            lpfnWndProc: Some(menu_window_proc),
            lpszClassName: w!("soksak-menu-test"),
            ..Default::default()
        };
        // SAFETY: the class names a procedure of the process that stays valid for its life.
        assert_ne!(
            unsafe { RegisterClassW(&class) },
            0,
            "the test window class"
        );
    });
    // SAFETY: the class is registered, and the menus and the window belong to the test thread, which ends with them.
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("soksak-menu-test"),
            w!("menu test"),
            WS_OVERLAPPED,
            0,
            0,
            10,
            10,
            None,
            None,
            None,
            None,
        )
        .expect("the test window");
        let root = CreatePopupMenu().expect("the root menu");
        let file = CreatePopupMenu().expect("the File menu");
        AppendMenuW(file, MF_STRING, 7, w!("&Settings\tCtrl+,")).expect("Settings");
        AppendMenuW(file, MF_SEPARATOR, 0, None).expect("the separator");
        AppendMenuW(file, MF_STRING, 8, w!("Text &Larger\tCtrl+Shift+=")).expect("Text Larger");
        AppendMenuW(file, MF_STRING | MF_GRAYED, 9, w!("Off")).expect("Off");
        AppendMenuW(root, MF_POPUP, file.0 as usize, w!("&File")).expect("File");
        SetPropW(
            window,
            &HSTRING::from(crate::menu::WINDOW_MENU_PROPERTY),
            Some(HANDLE(root.0)),
        )
        .expect("the property of the menu");
        window
    }
}

// The application menu is the menu that the framework adapter gives each window, without separators, with the titles that the
// person reads and the keys in the host.menu format; a thread without such a window has no menu.
// contract: platform.windows.menu.reads-the-menu-that-the-window-holds
#[test]
fn the_menu_lists_the_submenus_items_and_keys_of_the_window_menu() {
    assert_eq!(
        super::menu(),
        Err(
            "application menu: no window of the application holds the application menu".to_string()
        )
    );
    menu_window();
    assert_eq!(
        super::menu(),
        Ok(serde_json::json!([{
            "title": "File",
            "items": [
                {"title": "Settings", "key": "cmd+,"},
                {"title": "Text Larger", "key": "shift+cmd+="},
                {"title": "Off", "key": ""},
            ],
        }]))
    );
}

// The key text of a Windows menu becomes the host.menu format: the control key is the command key, the modifiers stand in the
// order opt, shift, cmd, and a modifier that host.menu does not name gives no key.
// contract: platform.windows.menu.reads-the-menu-that-the-window-holds
#[test]
fn the_key_text_of_a_windows_menu_becomes_the_host_menu_format() {
    for (text, want) in [
        ("Ctrl+,", "cmd+,"),
        ("Ctrl+Shift+Z", "shift+cmd+z"),
        ("Alt+F4", "opt+F4"),
        ("Delete", "Delete"),
        ("", ""),
        ("Win+K", ""),
    ] {
        assert_eq!(super::host_menu_key(text, "item"), want, "{text}");
    }
    assert_eq!(super::without_mnemonics("Save && &Quit"), "Save & Quit");
}

// host.menu.select sends the window the WM_COMMAND of the item, which the subclass of the menu of the framework runs, and answers
// after it ran; a missing menu, a missing item and a disabled item are refused with their reasons and send nothing.
// contract: platform.windows.menu.select-sends-the-command-of-the-item
#[test]
fn the_selection_sends_the_command_of_the_item_to_the_window() {
    let window = menu_window();
    let handle = window.0 as crate::platform::Handle;
    assert_eq!(super::menu_select(handle, "File", "Settings"), Ok(()));
    assert_eq!(COMMANDS.with(|commands| commands.borrow().clone()), [7]);
    let refused = |menu: &str, title: &str, reason: &str| {
        Err(format!(
            "window {handle} application menu {menu:?} item {title:?}: {reason}"
        ))
    };
    assert_eq!(
        super::menu_select(handle, "Edit", "Settings"),
        refused("Edit", "Settings", "the menu is missing")
    );
    assert_eq!(
        super::menu_select(handle, "File", "Quit"),
        refused("File", "Quit", "the item is missing")
    );
    assert_eq!(
        super::menu_select(handle, "File", "Off"),
        refused("File", "Off", "the item has no action")
    );
    assert_eq!(COMMANDS.with(|commands| commands.borrow().clone()), [7]);
}
