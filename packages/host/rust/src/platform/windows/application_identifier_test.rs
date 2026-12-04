use ::windows::Win32::System::Com::CoTaskMemFree;
use ::windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegDeleteKeyW, RegGetValueW,
};
use ::windows::Win32::UI::Shell::GetCurrentProcessExplicitAppUserModelID;
use ::windows::core::HSTRING;

use super::*;

/// The application identifier of the registration test, which no application uses.
const TEST_APPLICATION: &str = "app.soksak.test.identifier";

// contract: platform.windows.application-identifier.app-user-model-id
#[test]
fn an_identifier_is_one_to_128_characters_without_a_space() {
    assert_eq!(check("app.soksak.tauri"), Ok(()));
    assert_eq!(check(&"a".repeat(128)), Ok(()));
    for invalid in ["", "app soksak", "app\tsoksak", &"a".repeat(129)] {
        assert_eq!(
            check(invalid),
            Err(format!(
                "application identifier {invalid:?} is not 1 to 128 characters without a space or a control character"
            ))
        );
    }
}

// contract: platform.windows.application-identifier.app-user-model-id
#[test]
fn the_registration_names_the_application_for_the_toasts_of_the_current_user() {
    let key = registration_key(TEST_APPLICATION);
    assert_eq!(
        key,
        "Software\\Classes\\AppUserModelId\\app.soksak.test.identifier"
    );
    register(TEST_APPLICATION).expect("register");
    let mut buffer = [0u16; 64];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: the buffer holds size bytes, and the names live during the call.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key.as_str()),
            &HSTRING::from("DisplayName"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    // SAFETY: the key path lives during the call.
    let deleted = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(key.as_str())) };
    read.ok().expect("read the display name");
    deleted.ok().expect("remove the test registration");
    let name = String::from_utf16(&buffer[..size as usize / 2 - 1]).expect("UTF-16");
    assert_eq!(name, DISPLAY_NAME);
}

// contract: platform.windows.application-identifier.app-user-model-id
#[test]
fn the_identifier_is_the_app_user_model_id_of_the_process_once() {
    let identifier = "app.soksak.test.process";
    set(identifier).expect("set");
    // SAFETY: the system allocates the text, which is freed once below.
    let current = unsafe { GetCurrentProcessExplicitAppUserModelID() }.expect("read");
    // SAFETY: the system wrote a NUL-terminated text.
    let text = unsafe { current.to_string() }.expect("UTF-16");
    // SAFETY: the text was allocated by the system with CoTaskMemAlloc.
    unsafe { CoTaskMemFree(Some(current.0.cast())) };
    // SAFETY: the key path lives during the call.
    let deleted = unsafe {
        RegDeleteKeyW(
            HKEY_CURRENT_USER,
            &HSTRING::from(registration_key(identifier)),
        )
    };
    assert_eq!(text, identifier);
    assert_eq!(set(identifier), Ok(()));
    assert_eq!(
        set("app.soksak.other"),
        Err(
            "the application identifier is \"app.soksak.test.process\" and cannot become \"app.soksak.other\""
                .to_string()
        )
    );
    assert_eq!(get("the jump list"), Ok(identifier));
    deleted.ok().expect("remove the test registration");
}
