//! Windows has no application form of the application update, so the tests that build one end with the reason.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub const APPLICATION: &str = "soksak";

pub const RELEASE_EXTENSION: &str = "zip";

pub fn declaration(_application: &Path) -> PathBuf {
    panic!("the application form is not implemented on windows")
}

pub fn executable_folder(_application: &Path) -> PathBuf {
    panic!("the application form is not implemented on windows")
}

pub fn version_declaration(_version: &str) -> String {
    panic!("the application form is not implemented on windows")
}

pub fn write_release(_parent: &Path, _release: &Path) {
    panic!("the application form is not implemented on windows")
}
