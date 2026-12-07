//! The answer of a held dialog of the macOS module (window.rs). The library answers the dialog on the main thread, which a unit test
//! does not run, so the test checks the refusal before the library.

use std::sync::mpsc;

use super::window::answer_dialog;

// A path with a NUL byte is refused before the library, because a C text ends at its first NUL and the library would answer the
// dialog with the path cut there.
// contract: platform.darwin.dialog-answer-refuses-a-nul-path
#[test]
fn a_dialog_answer_with_a_nul_path_is_refused() {
    let (sender, answers) = mpsc::channel();
    answer_dialog(
        1,
        vec!["/tmp/a".into(), "/tmp/b\0c".into()],
        false,
        Box::new(move |answer| sender.send(answer).expect("the test waits")),
    );
    assert_eq!(
        answers.try_recv(),
        Ok(Err("a path holds a NUL byte".into()))
    );
}
