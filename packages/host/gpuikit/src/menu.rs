//! The keys of the application menu: the key format of the contract table (the host.menu report format), which the
//! platform module converts into the key of its system.

/// A modifier key of a menu key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Command,
    Shift,
    Control,
    Option,
}

/// The modifiers and the key of a menu key of the contract table. The modifier keys are joined with + in the order cmd, shift,
/// ctrl, opt, and the last cell is the key.
pub fn menu_key(key: &str) -> Result<(Vec<Modifier>, String), String> {
    let parts: Vec<&str> = key.split('+').collect();
    let Some((last, modifiers)) = parts.split_last() else {
        return Err(format!("menu key {key:?} has no key"));
    };
    if last.is_empty() {
        return Err(format!("menu key {key:?} has no key"));
    }
    let modifiers = modifiers
        .iter()
        .map(|modifier| match *modifier {
            "cmd" => Ok(Modifier::Command),
            "shift" => Ok(Modifier::Shift),
            "ctrl" => Ok(Modifier::Control),
            "opt" => Ok(Modifier::Option),
            unknown => Err(format!("menu key {key:?} has unknown modifier {unknown:?}")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((modifiers, last.to_string()))
}
