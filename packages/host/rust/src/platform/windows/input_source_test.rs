//! The identifiers of the input profiles of TSF: each role reads back as its profile, and an identifier that is no profile is
//! refused.

use ::windows::core::GUID;

use super::activity_observers::{PROFILE_TYPE_KEYBOARD_LAYOUT, profile_identifier};
use super::input_source::{
    PROFILE_TYPE_INPUT_PROCESSOR, SOURCE_ROLES, parse_identifier, role_of, role_of_identifier,
};

// contract: platform.windows.input-source.identifier-names-its-profile
#[test]
fn the_identifier_of_an_input_profile_names_its_profile() {
    for role in SOURCE_ROLES {
        let profile = parse_identifier(role.identifier).unwrap();
        assert_eq!(
            profile_identifier(
                profile.kind,
                profile.language,
                &profile.class,
                &profile.profile,
                profile.layout
            ),
            role.identifier
        );
        assert_eq!(role_of_identifier(role.identifier), Some(role));
    }
    let korean = parse_identifier(SOURCE_ROLES[1].identifier).unwrap();
    assert_eq!(korean.kind, PROFILE_TYPE_INPUT_PROCESSOR);
    assert_eq!(korean.language, 0x0412);
    assert_eq!(
        korean.class,
        GUID::from_u128(0xA028AE76_01B1_46C2_99C4_ACD9858AE02F)
    );
    assert_eq!(
        korean.profile,
        GUID::from_u128(0xB5FE1F02_D5F2_4445_9C03_C568F23C99A1)
    );
    let latin = parse_identifier(SOURCE_ROLES[0].identifier).unwrap();
    assert_eq!(
        (latin.kind, latin.language, latin.layout),
        (PROFILE_TYPE_KEYBOARD_LAYOUT, 0x0409, 0x04090409)
    );
}

// contract: platform.windows.input-source.identifier-that-is-no-profile-is-refused
#[test]
fn an_identifier_that_is_no_input_profile_is_refused() {
    for identifier in [
        "",
        "layout:409:04090409",
        "layout:0409",
        "tip:0412:A028AE76:B5FE1F02",
        "tip:0412:A028AE76-01B1-46C2-99C4-ACD9858AE02F:B5FE1F02-D5F2-4445-9C03-C568F23C99AZ",
        "com.apple.keylayout.US",
    ] {
        assert_eq!(
            parse_identifier(identifier),
            Err(format!("{identifier:?} is no input profile of windows"))
        );
    }
    assert_eq!(role_of("greek"), None);
    assert_eq!(role_of_identifier("layout:0407:04070407"), None);
}
