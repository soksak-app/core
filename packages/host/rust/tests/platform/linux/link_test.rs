//! The link opening of the Linux module (src/platform/linux/link.rs) against the native library.

// The library refuses a URL that does not parse before it asks the portal, and the module returns that reason; a URL with a NUL
// byte is refused before the library.
// contract: platform.linux.link-opening-answers-the-refusal-of-the-library
pub fn a_url_that_does_not_parse_is_refused_with_the_reason_of_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    match platform.open_link("no scheme") {
        Err(error) if error.starts_with("link URL does not parse: ") => {}
        other => return Err(format!("a URL without a scheme was answered {other:?}")),
    }
    match platform.open_link("https://example.com/\0") {
        Err(error) if error == "link URL contains a NUL byte" => Ok(()),
        other => Err(format!("a URL with a NUL byte was answered {other:?}")),
    }
}
