//! The one text rule of an absolute folder path of an operating system (docs/spec/hosts.md#absolute-paths).

/// Whether path is the absolute path of a folder of an operating system by the text rule of plugin-api (`isAbsolutePath` of
/// `packages/plugin-api/absolute-path.js`). A host writes such a path with the path interface of its own system, and the readers of
/// the page apply the rule without knowing that system, so the rule accepts the absolute form of each system that a host runs on: a
/// POSIX path that starts with `/`, and a Windows path that starts with a drive letter, a colon and a separator, or with `\\` and a
/// name (a UNC share or the `\\?\` prefix). The forms that name no absolute folder on either system are refused: `//`
/// (implementation-defined on POSIX), `/<letter>:` (the path of a file URL with a drive letter), a drive letter without a separator
/// (relative to the current folder of that drive letter), a single `\` at the start (relative to the drive letter of the current
/// folder), and a NUL byte. `Path::is_absolute` judges the form of its own system only, so it refuses `/a` on Windows.
pub fn is_absolute_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if path.contains('\0') {
        return false;
    }
    if bytes.first() == Some(&b'/') {
        let drive_url = bytes.len() >= 3 && bytes[1].is_ascii_alphabetic() && bytes[2] == b':';
        return !path.starts_with("//") && !drive_url;
    }
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let share = bytes.len() >= 3
        && bytes[0] == b'\\'
        && bytes[1] == b'\\'
        && !matches!(bytes[2], b'\\' | b'/');
    drive || share
}

#[cfg(test)]
#[path = "absolute_path_test.rs"]
mod tests;
