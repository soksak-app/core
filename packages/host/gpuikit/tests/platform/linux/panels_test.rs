//! Tests of the folder panel and the save panel of Linux before and after the native library shows them.

use std::ffi::{CString, c_void};
use std::path::PathBuf;
use std::sync::mpsc;

use super::super::super::PanelAnswer;
use super::{answered, choose_folder, save_file};

/// The answer of a panel and the receiver of what it answers.
fn answer() -> (PanelAnswer, mpsc::Receiver<Result<Option<PathBuf>, String>>) {
    let (sender, receiver) = mpsc::channel();
    let answer: PanelAnswer = Box::new(move |chosen| {
        sender.send(chosen).expect("the test receives the answer");
    });
    (answer, receiver)
}

// A text with a NUL character cannot reach the native library, so the panel answers its error at once and shows nothing.
// contract: gpuikit.linux.panel-refuses-a-text-with-nul
#[test]
fn a_panel_with_a_nul_character_answers_its_error_without_a_panel() {
    let (folder, folders) = answer();
    choose_folder(0, "Open\0Folder", folder);
    assert_eq!(
        folders.try_recv(),
        Ok(Err(
            "the title of the folder panel holds a NUL character".to_string()
        ))
    );
    let (name, names) = answer();
    save_file(0, "file\0.txt", None, name);
    assert_eq!(
        names.try_recv(),
        Ok(Err(
            "the name of the save panel holds a NUL character".to_string()
        ))
    );
    let (directory, directories) = answer();
    save_file(0, "file.txt", Some(PathBuf::from("/tmp/a\0b")), directory);
    assert_eq!(
        directories.try_recv(),
        Ok(Err(
            "the folder of the save panel holds a NUL character".to_string()
        ))
    );
}

// The answer of the native library gives the panel the chosen path, None for a cancel and the error text of a failure.
// contract: gpuikit.linux.panel-refuses-a-text-with-nul
#[test]
fn the_answer_of_the_library_is_the_chosen_path_a_cancel_or_an_error() {
    let path = CString::new("/home/person/project").expect("the path holds no NUL");
    let error = CString::new("the panel failed").expect("the error holds no NUL");
    let cases = [
        (
            path.as_ptr(),
            std::ptr::null(),
            Ok(Some(PathBuf::from("/home/person/project"))),
        ),
        (std::ptr::null(), std::ptr::null(), Ok(None)),
        (
            std::ptr::null(),
            error.as_ptr(),
            Err("the panel failed".to_string()),
        ),
    ];
    for (path, error, expected) in cases {
        let (chosen, receiver) = answer();
        let context = Box::into_raw(Box::new(chosen)).cast::<c_void>();
        answered(context, path, error);
        assert_eq!(receiver.try_recv(), Ok(expected));
    }
}
