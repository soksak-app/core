//! The system preferred language. Windows has no Dock and the host builds no application menu there yet, so the Dock menu and
//! the application menu return "not implemented on windows" (unsupported).

use ::windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use ::windows::core::PWSTR;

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
