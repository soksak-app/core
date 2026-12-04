//! The operations that are not implemented on Windows yet; each returns "<operation> is not implemented on windows".

use std::path::{Path, PathBuf};

use super::super::Connection;

pub fn connect(_address: &str) -> Result<Box<dyn Connection>, String> {
    Err("endpoint connection is not implemented on windows".into())
}

pub fn user_path() -> Result<(), String> {
    Err("user PATH registration is not implemented on windows".into())
}

pub fn user_config_folder(
    _home: &Path,
    _variables: &std::collections::BTreeMap<String, String>,
) -> Result<PathBuf, String> {
    Err("user PATH registration is not implemented on windows".into())
}

pub fn create_symlink(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "symbolic links are not implemented on windows",
    ))
}

pub fn create_replacement_file(path: &Path) -> Result<(std::fs::File, PathBuf), String> {
    Err(format!(
        "replacement file {} is not implemented on windows",
        path.display()
    ))
}

pub fn owns_folder(path: &Path) -> Result<bool, String> {
    Err(format!(
        "the owner of {} is not implemented on windows",
        path.display()
    ))
}

pub fn extract_bundle(_zip: &Path, _folder: &Path) -> Result<(), String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn copy_bundle(_source: &Path, _destination: &Path) -> Result<(), String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn open_application(
    _bundle: &Path,
    _arguments: &[String],
    _activate: bool,
) -> Result<(), String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn bundle_version(_bundle: &Path) -> Result<String, String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn is_bundle(_path: &Path) -> Result<bool, String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn executable_bundle(_executable: &Path) -> Result<Option<PathBuf>, String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn registrable_sok(_sok: &Path) -> Result<bool, String> {
    Err("application bundles are not implemented on windows".into())
}

pub fn exec(_program: &Path, _arguments: &[String]) -> String {
    "process replacement is not implemented on windows".into()
}
