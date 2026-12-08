//! The operations that are not implemented on Windows yet; each returns "<operation> is not implemented on windows".

use std::path::Path;

pub fn create_symlink(_target: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "symbolic links are not implemented on windows",
    ))
}

pub fn exec(_program: &Path, _arguments: &[String]) -> String {
    "process replacement is not implemented on windows".into()
}
