//! The window facts of Linux: a read that fails returns the reason of the native library as its error.

use super::WindowFactsRead;
use super::window::{answer_dialog, facts_finish};

// contract: platform.linux.failed-window-facts-read-gives-the-reason
#[test]
fn a_failed_read_of_the_window_facts_returns_the_reason_of_the_library() {
    // The end of a read that has no facts fails in the library, which answers its reason without the main thread.
    let read = WindowFactsRead { read: 0, order: 0 };
    assert_eq!(
        facts_finish(read).err(),
        Some("window state: there is no read of the window facts to finish".to_string())
    );
}

// A path with a NUL byte is refused before the library, because a C text ends at its first NUL and the library would answer the
// dialog with the path cut there.
// contract: platform.linux.dialog-answer-refuses-a-nul-path
#[test]
fn a_dialog_answer_with_a_nul_path_is_refused() {
    let (sender, answers) = std::sync::mpsc::channel();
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
