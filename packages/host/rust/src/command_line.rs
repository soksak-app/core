//! Application arguments (docs/spec/hosts.md#application-arguments). Both hosts read the arguments with the same rules
//! and wording.

/// The application arguments.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arguments {
    /// The configuration directory. When it is absent, the identifier directory of this build under the user
    /// configuration directory is used.
    pub config_dir: Option<String>,
    /// The address of the deep link scheme with which Windows starts the program that is registered for the scheme.
    pub deep_link: Option<String>,
    /// --registry-ca of a diagnostic build. The PEM file of the certificate authority that the registry download
    /// trusts.
    #[cfg(feature = "diagnostics")]
    pub registry_ca: Option<String>,
    /// --system-notifications of a diagnostic build. Its one value, off, turns the system notifications off.
    #[cfg(feature = "diagnostics")]
    pub system_notifications: Option<String>,
}

/// Applies the arguments that were read before a window opens. --registry-ca of a diagnostic build sets the certificate
/// authority of the registry download, and --system-notifications off turns the system notifications off, so a window
/// check asks the person for no permission. A release build has no argument to apply.
#[cfg_attr(not(feature = "diagnostics"), allow(unused_variables))]
pub fn apply_arguments(arguments: &Arguments) -> Result<(), String> {
    #[cfg(feature = "diagnostics")]
    if let Some(path) = &arguments.registry_ca {
        soksak_sok::fetch::use_registry_authorities(std::path::Path::new(path))
            .map_err(|error| format!("--registry-ca {error}"))?;
    }
    #[cfg(feature = "diagnostics")]
    match arguments.system_notifications.as_deref() {
        None => {}
        Some("off") => crate::notifications::turn_off(),
        Some(_) => return Err("--system-notifications must be off".to_string()),
    }
    Ok(())
}

/// Whether name is the name of an argument of the macOS argument domain: a letter or an underscore, then letters, digits
/// and underscores.
fn defaults_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// Whether arg is an address of the deep link scheme, whose name a URL compares without letter case.
fn deep_link_address(arg: &str) -> bool {
    let prefix = format!("{}:", crate::deep_link::SCHEME);
    arg.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(&prefix))
}

/// Reads the application arguments. An undeclared argument, a flag without a value and a flag given twice are errors.
/// A pair `-Name value` whose name is an identifier belongs to the argument domain of macOS, which Foundation reads from
/// the command line itself (NSArgumentDomain of NSUserDefaults); it is accepted and passed over, with the same rules for
/// a missing value and a repetition. One address of the deep link scheme is the deep link of the start, because Windows
/// starts the program of a URL scheme with the address as an argument.
pub fn parse_arguments(args: impl IntoIterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let mut defaults = std::collections::HashSet::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if deep_link_address(&arg) {
            if parsed.deep_link.is_some() {
                return Err("the deep link is given twice".to_string());
            }
            parsed.deep_link = Some(arg);
            continue;
        }
        if let Some(name) = arg.strip_prefix('-').filter(|name| defaults_name(name)) {
            match args.next() {
                Some(value) if !value.is_empty() => {}
                _ => return Err(format!("-{name} needs a value")),
            }
            if !defaults.insert(name.to_string()) {
                return Err(format!("-{name} is given twice"));
            }
            continue;
        }
        let Some(flag) = arg.strip_prefix("--") else {
            return Err(format!("unknown argument {arg}"));
        };
        let (name, inline) = match flag.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (flag, None),
        };
        let target = match name {
            "config-dir" => &mut parsed.config_dir,
            #[cfg(feature = "diagnostics")]
            "registry-ca" => &mut parsed.registry_ca,
            #[cfg(feature = "diagnostics")]
            "system-notifications" => &mut parsed.system_notifications,
            _ => return Err(format!("unknown argument {arg}")),
        };
        let value = match inline {
            Some(value) => value,
            None => args
                .next()
                .ok_or_else(|| format!("--{name} needs a value"))?,
        };
        if value.is_empty() {
            return Err(format!("--{name} needs a value"));
        }
        if target.is_some() {
            return Err(format!("--{name} is given twice"));
        }
        *target = Some(value);
    }
    Ok(parsed)
}
