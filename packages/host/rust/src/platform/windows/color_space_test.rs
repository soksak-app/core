use sha2::{Digest, Sha256};

use super::{profile_description, window_color_space};
use crate::platform::windows::capture::display_profile;
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

/// An ICC profile of a header and one desc tag holding data.
fn profile_with_description(data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; 128];
    bytes.extend_from_slice(&1u32.to_be_bytes());
    bytes.extend_from_slice(b"desc");
    bytes.extend_from_slice(&(128u32 + 4 + 12).to_be_bytes());
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(data);
    bytes
}

/// The data of a textDescriptionType that holds text.
fn text_description(text: &str) -> Vec<u8> {
    let mut data = b"desc\0\0\0\0".to_vec();
    data.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
    data.extend_from_slice(text.as_bytes());
    data.push(0);
    data
}

/// The data of a multiLocalizedUnicodeType whose records hold texts, in their order.
fn localized_description(texts: &[&str]) -> Vec<u8> {
    let mut data = b"mluc\0\0\0\0".to_vec();
    data.extend_from_slice(&(texts.len() as u32).to_be_bytes());
    data.extend_from_slice(&12u32.to_be_bytes());
    let mut offset = 16 + 12 * texts.len();
    let mut strings = Vec::new();
    for text in texts {
        let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        data.extend_from_slice(b"enUS");
        data.extend_from_slice(&(units.len() as u32).to_be_bytes());
        data.extend_from_slice(&(offset as u32).to_be_bytes());
        offset += units.len();
        strings.extend(units);
    }
    data.extend(strings);
    data
}

// contract: platform.windows.window.color-space-is-the-display-profile
#[test]
fn a_text_description_names_the_profile() {
    let profile = profile_with_description(&text_description("sRGB IEC61966-2.1"));
    assert_eq!(
        profile_description(&profile),
        Ok("sRGB IEC61966-2.1".to_string())
    );
}

// contract: platform.windows.window.color-space-is-the-display-profile
#[test]
fn the_first_record_of_a_multi_localized_description_names_the_profile() {
    let profile =
        profile_with_description(&localized_description(&["Display P3 – Monitor", "Autre"]));
    assert_eq!(
        profile_description(&profile),
        Ok("Display P3 – Monitor".to_string())
    );
}

// contract: platform.windows.window.color-space-is-the-display-profile
#[test]
fn a_profile_without_a_readable_description_is_refused() {
    assert!(profile_description(&[0u8; 64]).is_err(), "a short profile");
    let mut without = vec![0u8; 128];
    without.extend_from_slice(&0u32.to_be_bytes());
    assert!(
        profile_description(&without).is_err(),
        "a profile without tags"
    );
    let mut truncated = profile_with_description(&text_description("cut"));
    truncated.truncate(truncated.len() - 3);
    assert!(
        profile_description(&truncated).is_err(),
        "a cut description"
    );
    assert!(
        profile_description(&profile_with_description(b"text\0\0\0\0abc")).is_err(),
        "a description of another type"
    );
    assert!(
        profile_description(&profile_with_description(&text_description(""))).is_err(),
        "an empty description"
    );
}

// contract: platform.windows.window.color-space-is-the-display-profile
#[test]
fn the_color_space_of_a_window_is_the_profile_of_its_display() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let profile = display_profile(window.handle()).expect("the display has no profile");
    let space = window_color_space(window.handle()).expect("the color space was not read");
    let keys: Vec<_> = space
        .as_object()
        .expect("the color space is an object")
        .keys()
        .cloned()
        .collect();
    assert_eq!(keys, vec!["iccSHA256".to_string(), "name".to_string()]);
    assert_eq!(
        space["name"],
        serde_json::json!(profile_description(&profile).expect("the profile has no description"))
    );
    let digest: String = Sha256::digest(&profile)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(space["iccSHA256"], serde_json::json!(digest));
}
