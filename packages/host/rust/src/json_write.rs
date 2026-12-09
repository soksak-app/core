//! The JSON writer of the host for values that JSON may not carry (docs/spec/hosts.md#rules). serde_json writes NaN, Infinity and
//! -Infinity as `null`, and `to_value` turns them into `Value::Null`, so a page or a process would read a value that it never held.

#[cfg(test)]
#[path = "json_write_test.rs"]
mod tests;

use serde::Serialize;
use serde_json::Value;

/// The JSON text of value as bytes, or the refusal of a value that JSON cannot carry.
pub fn write_json<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec(value).map_err(|error| error.to_string())
}

/// The JSON text of value, or the refusal of a value that JSON cannot carry.
pub fn write_json_string<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

/// The JSON value of value, or the refusal of a value that JSON cannot carry.
pub fn json_value<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}
