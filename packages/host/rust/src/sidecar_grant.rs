//! The folder that a grant request reads (docs/spec/sidecars.md#requests). The folder is the real path of the value that the
//! common settings hold as `<plugin>.<key>`; a grant that the installed plugins do not declare, an unset or invalid value, and a
//! folder that is not grantable are refused with the texts of the refusal table.

use std::path::{Component, Path, PathBuf};

use crate::installed::installed_grants;
use crate::workspace::common_settings;

/// The longest folder value of a setting in characters (docs/spec/settings.md).
const MAX_GRANT_VALUE_LENGTH: usize = 2048;

/// Returns the real path of the folder that the grant of plugin names for sidecar with the setting key. `config_dir` holds the
/// installed plugins and the common settings, and `home` is the home folder of the user.
pub fn resolve_grant_folder(
    config_dir: &Path,
    home: &Path,
    plugin: &str,
    sidecar: &str,
    key: &str,
) -> Result<PathBuf, String> {
    let mut declared = false;
    for entry in installed_grants(config_dir)? {
        if entry.plugin != plugin {
            continue;
        }
        if let Some(error) = entry.error {
            return Err(error);
        }
        declared |= entry
            .grants
            .iter()
            .any(|grant| grant.sidecar == sidecar && grant.setting == key);
    }
    if !declared {
        return Err(format!("plugin {plugin} grant {key}: not declared"));
    }
    // default: a settings file that does not exist holds no settings, so the grant below reports the folder as not set.
    let settings = common_settings(&config_dir.join("settings.json"))?.unwrap_or_default();
    let value = match settings.get(&format!("{plugin}.{key}")) {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(text)) if text.is_empty() => None,
        Some(value) => Some(value),
    };
    let Some(value) = value else {
        return Err(format!("plugin {plugin} grant {key}: folder is not set"));
    };
    let serde_json::Value::String(text) = value else {
        return Err(format!(
            "plugin {plugin} grant {key}: {} is not an absolute path",
            json_type_name(value)
        ));
    };
    let path = if let Some(rest) = text.strip_prefix("~/") {
        home.join(rest)
    } else if Path::new(text).is_absolute() {
        PathBuf::from(text)
    } else {
        return Err(format!(
            "plugin {plugin} grant {key}: {text} is not an absolute path"
        ));
    };
    check_grant_value_length(plugin, key, text)?;
    let path = clean(&path);
    let shown = path.display();
    let real = match dunce::canonicalize(&path) {
        Ok(real) if real.is_dir() => real,
        Ok(_) => {
            return Err(format!(
                "plugin {plugin} grant {key}: {shown} is not a directory"
            ));
        }
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Err(format!(
                "plugin {plugin} grant {key}: {shown} is not a directory"
            ));
        }
        Err(error) => {
            return Err(format!(
                "plugin {plugin} grant {key}: {shown} cannot be read: {error}"
            ));
        }
    };
    if real.to_str().is_none() {
        return Err(format!(
            "plugin {plugin} grant {key}: the real path is not UTF-8"
        ));
    }
    if !grantable(&real, config_dir, home)? {
        return Err(format!(
            "plugin {plugin} grant {key}: {shown} is not grantable"
        ));
    }
    Ok(real)
}

/// Refuses a folder value of a grant that is longer than `MAX_GRANT_VALUE_LENGTH` characters, Unicode scalar values
/// ([requests](../../../../docs/spec/sidecars.md#requests)).
pub fn check_grant_value_length(plugin: &str, key: &str, text: &str) -> Result<(), String> {
    if text.chars().count() > MAX_GRANT_VALUE_LENGTH {
        return Err(format!(
            "plugin {plugin} grant {key}: folder value is longer than {MAX_GRANT_VALUE_LENGTH} characters"
        ));
    }
    Ok(())
}

/// The JSON type name of a setting value, which a refusal shows in place of a value that is not a string.
fn json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

/// Whether the real path of a granted folder is outside the folders that the host keeps: the root of a file system, the home
/// folder itself, and the configuration folder with the plugin data folders inside it. A folder inside the home folder is
/// grantable. A root is a real path without a parent: `/` on macOS and Linux, and on Windows the root of a volume that a letter
/// or a GUID names or of a UNC share (docs/spec/sidecars.md#requests).
fn grantable(real: &Path, config_dir: &Path, home: &Path) -> Result<bool, String> {
    let real_home = dunce::canonicalize(home).map_err(|error| error.to_string())?;
    let real_config = dunce::canonicalize(config_dir).map_err(|error| error.to_string())?;
    if real.parent().is_none() || real == real_home {
        return Ok(false);
    }
    Ok(!real.starts_with(&real_config))
}

/// The lexical form of a path with its `.` and `..` segments resolved, as the Go host reads a folder value.
fn clean(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                cleaned.pop();
            }
            Component::CurDir => {}
            other => cleaned.push(other.as_os_str()),
        }
    }
    cleaned
}
