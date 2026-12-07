//! The answers of the action of a person: the refusal that the library stores, a NUL that never reaches the library, and a
//! failure without a reason.

use super::input_person::{answer, dispatch};

// A dispatched action answers no error, and a refused one answers the refusal of the library and frees it.
// contract: platform.darwin.person-action-answers-the-refusal-of-the-library
#[test]
fn the_action_of_a_person_answers_the_refusal_of_the_library_and_frees_it() {
    assert_eq!(answer(true, std::ptr::null_mut()), Ok(()));
    let text = std::ffi::CString::new("a press of a person reaches only the key window").unwrap();
    // SAFETY: strdup copies the NUL-terminated text into memory that answer frees with free().
    let refusal = unsafe { libc::strdup(text.as_ptr()) };
    assert_eq!(
        answer(false, refusal),
        Err("a press of a person reaches only the key window".to_string())
    );
}

// An action with a NUL byte is refused before the library.
// contract: platform.darwin.person-action-refuses-a-nul
#[test]
fn the_action_of_a_person_refuses_a_nul_before_the_library() {
    assert_eq!(
        dispatch(3, "press\0", 1.0, 1.0),
        Err("action must be press, move or scroll".to_string())
    );
}

// A failure of the library without a reason is named.
// contract: platform.darwin.person-action-failure-without-a-reason-is-named
#[test]
fn the_action_of_a_person_names_a_failure_without_a_native_reason() {
    assert_eq!(
        answer(false, std::ptr::null_mut()),
        Err("the action of a person failed without a native reason".to_string())
    );
}
