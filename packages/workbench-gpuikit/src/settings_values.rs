//! The values of the core settings ([values](../../../docs/spec/settings.md#values)): the form that each setting accepts, read from the
//! settings of `workbench.json`, and the conversion of the text of a control into the boolean or the number that a setting declares.

use serde_json::{Number, Value};
use soksak_host::log_policy::LogPolicy;

use crate::declarations::declarations;

/// control_value returns input, the value of a change of the setting key: a text of a control becomes the boolean or the number that
/// the setting declares when it reads as one, and every other value stays as it is, so that the form check refuses it.
pub fn control_value(key: &str, input: &Value) -> Value {
    let d = declarations();
    if d.is_switch(key) {
        return boolean_text(input);
    }
    if d.setting_range(key).is_none() && key != "textSize" {
        return input.clone();
    }
    number_text(input)
}

/// boolean_text returns the boolean of input when it is the text `true` or `false`, and input itself otherwise.
pub fn boolean_text(input: &Value) -> Value {
    match input.as_str() {
        Some("true") => Value::Bool(true),
        Some("false") => Value::Bool(false),
        _ => input.clone(),
    }
}

/// number_text returns the number of input when it is a text that reads as a number without its surrounding spaces, and input itself
/// otherwise.
pub fn number_text(input: &Value) -> Value {
    let Value::String(text) = input else {
        return input.clone();
    };
    let trimmed = text.trim();
    if let Ok(whole) = trimmed.parse::<i64>() {
        return Value::from(whole);
    }
    // silent: a text that is no number is kept as the text that was typed.
    match trimmed.parse::<f64>().ok().and_then(Number::from_f64) {
        Some(number) => Value::Number(number),
        None => input.clone(),
    }
}

/// texts returns the values joined by `, ` in their JSON text.
fn texts(values: &[Value]) -> String {
    values
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// same returns whether the two values are equal, a number as a number, so that 1 and 1.0 are the same text size step.
fn same(one: &Value, other: &Value) -> bool {
    match (one.as_f64(), other.as_f64()) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

/// whole returns whether value is an integer from low to high.
fn whole(value: &Value, (low, high): (f64, f64)) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.fract() == 0. && number >= low && number <= high)
}

/// is_order returns whether value is a list that holds each of values once.
pub fn is_order(value: &Value, values: &[Value]) -> bool {
    value.as_array().is_some_and(|items| {
        items.len() == values.len() && values.iter().all(|item| items.contains(item))
    })
}

/// check_order returns the error of value as the value of the setting key, which is an order of values, or none for a list that holds
/// each of values once.
pub fn check_order(key: &str, value: &Value, values: &[Value]) -> Result<(), String> {
    match is_order(value, values) {
        true => Ok(()),
        false => Err(format!(
            "Invalid setting {key}: {value} is not an order of {}",
            texts(values)
        )),
    }
}

/// check returns the error of value as the value of the setting key, a key that the workbench declares, or none for a value of its
/// form. The texts follow the form `Invalid setting <key>: <value>` and the reason.
pub fn check(key: &str, value: &Value) -> Result<(), String> {
    let d = declarations();
    let refused = |reason: &str| Err(format!("Invalid setting {key}: {value}{reason}"));
    if let Some(choices) = d.setting_choices(key)
        && !choices.iter().any(|choice| same(choice, value))
    {
        return refused(&format!(" is not one of {}", texts(&choices)));
    }
    if d.is_switch(key) && !value.is_boolean() {
        return refused(" is not a boolean");
    }
    if let Some(order) = d.setting_order(key) {
        check_order(key, value, order)?;
    }
    if let Some(range) = d.setting_range(key)
        && !whole(value, range)
    {
        return match key {
            // The values table states the refusal of memorySaverDelay without a reason.
            "memorySaverDelay" => refused(""),
            _ => refused(&format!(
                " is not an integer from {} to {}",
                range.0, range.1
            )),
        };
    }
    match key {
        "projectsFolder" => {
            let folder = value
                .as_str()
                .is_some_and(|text| text.starts_with('/') || text.starts_with("~/"));
            if !folder {
                return refused(" is not an absolute path or a path that starts with ~/");
            }
        }
        "diagnostics.log" => {
            // The setting names the level of some classes, and a class that it does not name takes the default policy, so the policy
            // file that the setting gives holds each class at error and the named classes at their level; the reader of the policy file
            // of the log contract refuses a class or a level outside the contract with the text of the contract.
            let Value::Object(levels) = value else {
                return refused(" is not an object of the classes and their levels");
            };
            let mut classes = LogPolicy::default().classes();
            classes.extend(levels.clone());
            let file = serde_json::json!({"schema": 1, "classes": classes}).to_string();
            LogPolicy::parse(&format!("Invalid setting {key}"), file.as_bytes())?;
        }
        _ => {}
    }
    Ok(())
}
