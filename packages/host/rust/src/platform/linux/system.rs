//! The system facts of Linux (host_api_system.h).

unsafe extern "C" {
    fn main_sp_application_active() -> bool;
}

/// The files that os-release(5) defines, in the order in which a reader reads them: /usr/lib/os-release only when
/// /etc/os-release does not exist.
const OS_RELEASE_FILES: [&str; 2] = ["/etc/os-release", "/usr/lib/os-release"];

/// The name and version of the Linux distribution, such as "Ubuntu 24.04.5 LTS": PRETTY_NAME of os-release(5). On macOS the
/// version is the product version, the release of the system that ships the frameworks; on Linux the distribution ships GTK,
/// WebKitGTK and the rest of the user space, so its release is the product version, and the kernel release of uname is not.
/// PRETTY_NAME is the field that names the distribution and its release for a person; VERSION_ID alone does not name the
/// distribution, and a distribution without releases, such as Arch Linux, has none. No library of the dependencies of the crate
/// reads os-release.
pub fn os_version() -> Result<String, String> {
    for file in OS_RELEASE_FILES {
        match std::fs::read_to_string(file) {
            Ok(text) => return pretty_name(&text, file),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{file}: {error}")),
        }
    }
    Err(format!("{} do not exist", OS_RELEASE_FILES.join(" and ")))
}

/// Returns the value of the last PRETTY_NAME assignment of the os-release text that file holds. A value is a double-quoted string
/// whose backslash escapes only `$`, `"`, `\` and `` ` ``, a single-quoted string without a single quote, or an unquoted string
/// without white space, quotes, backslashes, `$` and `` ` `` (os-release(5) takes the syntax of shell assignments); any other
/// value and an empty value are errors that name the file and the value.
pub fn pretty_name(text: &str, file: &str) -> Result<String, String> {
    let raw = text
        .split('\n')
        .filter_map(|line| line.strip_prefix("PRETTY_NAME="))
        .next_back()
        .ok_or_else(|| format!("{file} has no PRETTY_NAME"))?;
    let refused = || {
        format!("{file}: PRETTY_NAME has the value {raw}, not a nonempty value of os-release(5)")
    };
    let value = if let Some(inner) = raw
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        let mut value = String::new();
        let mut characters = inner.chars();
        while let Some(character) = characters.next() {
            match character {
                '\\' => match characters.next() {
                    Some(escaped @ ('$' | '"' | '\\' | '`')) => value.push(escaped),
                    _ => return Err(refused()),
                },
                '$' | '"' | '`' => return Err(refused()),
                other => value.push(other),
            }
        }
        value
    } else if let Some(inner) = raw
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        if inner.contains('\'') {
            return Err(refused());
        }
        inner.to_string()
    } else {
        if raw.chars().any(|character| {
            character.is_whitespace() || matches!(character, '"' | '\'' | '\\' | '$' | '`')
        }) {
            return Err(refused());
        }
        raw.to_string()
    };
    if value.is_empty() {
        return Err(refused());
    }
    Ok(value)
}

/// Whether a window of the application holds the focus of the window manager.
pub fn application_active() -> Result<bool, String> {
    // SAFETY: the function takes no arguments.
    Ok(unsafe { main_sp_application_active() })
}
