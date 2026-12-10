//! The words of a text that keeps them whole, as word-break keep-all of the page does: a word joiner between two adjacent letters of
//! Hangul, Han or kana, so that no line breaks between them ([settings text layout](../../../docs/spec/settings.md#text-layout)).

use gpui_kit::SharedString;
use soksak_workbench_gpuikit::components::kept_words;

#[test]
fn the_syllables_of_a_hangul_word_stay_joined_and_the_space_between_words_stays_a_break() {
    let kept = kept_words(SharedString::from("사용자가 설정"));
    assert_eq!(kept.as_ref(), "사\u{2060}용\u{2060}자\u{2060}가 설\u{2060}정");
}

#[test]
fn a_latin_word_and_a_space_get_no_joiner_and_a_hangul_word_beside_them_keeps_its_own() {
    let kept = kept_words(SharedString::from("open 열기 ok"));
    assert_eq!(kept.as_ref(), "open 열\u{2060}기 ok");
}

#[test]
fn the_kana_and_the_han_of_a_japanese_word_stay_joined() {
    let kept = kept_words(SharedString::from("ひらがな漢字"));
    assert_eq!(kept.as_ref(), "ひ\u{2060}ら\u{2060}が\u{2060}な\u{2060}漢\u{2060}字");
}
