use super::{main_language_tag, preferred_language, preferred_ui_languages};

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
