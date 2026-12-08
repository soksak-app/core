//! The `file:` URL of a local path, which the tests write in a registry index and in the release entries of its plugins and
//! sidecars (docs/spec/installation.md#file-urls).

#![allow(dead_code)]

use std::path::Path;

/// file:// before the path with each separator of the system written as /, a / before a path that does not begin with one, such
/// as a path on a drive letter of Windows (C:\a b names /C:/a b), and %XX for each byte that has a meaning in a URL, each space
/// and control byte and each byte outside ASCII.
pub fn file_url(path: impl AsRef<Path>) -> String {
    let text = path
        .as_ref()
        .to_str()
        .expect("a path of a test is UTF-8 text")
        .replace(std::path::MAIN_SEPARATOR, "/");
    let slashed = if text.starts_with('/') {
        text
    } else {
        format!("/{text}")
    };
    let mut url = String::from("file://");
    for byte in slashed.bytes() {
        if matches!(byte, b'%' | b'?' | b'#') || byte <= b' ' || byte >= 0x7f {
            url.push_str(&format!("%{byte:02X}"));
        } else {
            url.push(char::from(byte));
        }
    }
    url
}
