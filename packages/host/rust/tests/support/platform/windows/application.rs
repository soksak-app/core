//! Windows has no application form of the application update, so the tests that build one end with the reason.

use std::path::{Path, PathBuf};

pub const APPLICATION: &str = "soksak";

pub const OTHER_APPLICATION: &str = "other";

pub fn declaration(_application: &Path) -> PathBuf {
    panic!("the application form is not implemented on windows")
}

pub fn executable_folder(_application: &Path) -> PathBuf {
    panic!("the application form is not implemented on windows")
}

pub fn version_declaration(_version: &str) -> String {
    panic!("the application form is not implemented on windows")
}

pub fn write_release(_parent: &Path, _release: &Path) -> PathBuf {
    panic!("the application form is not implemented on windows")
}

pub fn unreadable_location_error(_application: &Path, _executable: &Path) -> String {
    panic!("the application form is not implemented on windows")
}
