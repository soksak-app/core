//! The answers of the link opening: no failure, the refusal that the library allocates, and a URL with a NUL byte that never reaches
//! the library. The library opens the link through AppKit on the main thread, which a test of the library does not run.

use super::link::{answer, open};

// An accepted opening answers no error, a refused one answers the refusal of the library and frees it, and a URL with a NUL byte
// is refused before the library.
// contract: platform.darwin.link-opening-answers-the-refusal-of-the-library
#[test]
fn open_link_returns_the_failure_of_the_library() {
    assert_eq!(answer(std::ptr::null_mut()), Ok(()));
    let text = std::ffi::CString::new("NSWorkspace did not open the link URL").unwrap();
    // SAFETY: strdup copies the NUL-terminated text into memory that answer frees with free().
    let refusal = unsafe { libc::strdup(text.as_ptr()) };
    assert_eq!(
        answer(refusal),
        Err("NSWorkspace did not open the link URL".to_string())
    );
    assert_eq!(
        open("https://example.com/\0"),
        Err("link URL contains a NUL byte".to_string())
    );
}
