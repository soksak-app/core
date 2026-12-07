use std::cell::RefCell;
use std::rc::Rc;

use super::input_source::{restore, select};

// A role or an identifier with a NUL byte, and a role that names no input source of macOS, are answered to the adoption at once,
// with an end that does nothing, and no selection starts.
// contract: platform.darwin.input-source-selection-refuses-what-names-no-source
#[test]
fn a_selection_of_no_source_is_refused_at_once() {
    type Start = fn(&str, Box<dyn Fn(Result<(), String>)>) -> super::super::InputSourceEnd;
    let steps: [(&str, Start, &str); 3] = [
        ("hangul\0", select, "input source role contains NUL"),
        (
            "no-such-role",
            select,
            "the input source role \"no-such-role\" has no input source on macOS",
        ),
        (
            "com.apple.keylayout.ABC\0",
            restore,
            "input source identifier contains NUL",
        ),
    ];
    for (value, start, want) in steps {
        let answers: Rc<RefCell<Vec<Result<(), String>>>> = Rc::default();
        let record = Rc::clone(&answers);
        let end = start(
            value,
            Box::new(move |answer| record.borrow_mut().push(answer)),
        );
        end("the test ended");
        assert_eq!(
            *answers.borrow(),
            [Err(want.to_string())],
            "the answers of {value:?}"
        );
    }
}
