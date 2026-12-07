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
