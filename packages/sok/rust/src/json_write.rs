//! The JSON writer of the Rust product code for values that JSON may not carry (docs/spec/hosts.md#rules). serde_json writes NaN,
//! Infinity and -Infinity as `null`, and `to_value` turns them into `Value::Null`, so a page or a process would read a value that
//! it never held. Each write and conversion of the command line, the host library, the gpuikit workbench and the framework
//! adapters therefore goes through this writer: it first walks the value with a serializer that writes nothing and stops at the
//! first such number, and it refuses the value with the path of that number from the root of the value, as `a.b[2]` with the
//! serialized names of the fields, or `the value` for the root itself. A refusal is the error of the write and never ends the
//! process; the caller returns it as the error of its operation, or writes it as an error record in place of a record.

#[cfg(test)]
#[path = "json_write_test.rs"]
mod tests;

use std::fmt;
use std::io::Write;

use serde::Serialize;
use serde::ser::{
    self, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant, Serializer,
};
use serde_json::Value;

/// The reason that JSON cannot carry value, or None when it can. A value whose serialization fails for another reason is left to
/// serde_json, which gives its own error.
pub fn json_refusal<T: Serialize + ?Sized>(value: &T) -> Option<String> {
    match value.serialize(Check {
        path: String::new(),
    }) {
        Err(Stop::Refused(reason)) => Some(reason),
        _ => None,
    }
}

/// The JSON text of value as bytes, or the refusal of a value that JSON cannot carry.
pub fn write_json<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, String> {
    refuse(value)?;
    serde_json::to_vec(value).map_err(|error| error.to_string())
}

/// The indented JSON text of value as bytes, or the refusal of a value that JSON cannot carry.
pub fn write_json_pretty<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, String> {
    refuse(value)?;
    serde_json::to_vec_pretty(value).map_err(|error| error.to_string())
}

/// The JSON text of value, or the refusal of a value that JSON cannot carry.
pub fn write_json_string<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
    refuse(value)?;
    serde_json::to_string(value).map_err(|error| error.to_string())
}

/// The indented JSON text of value, or the refusal of a value that JSON cannot carry.
pub fn write_json_pretty_string<T: Serialize + ?Sized>(value: &T) -> Result<String, String> {
    refuse(value)?;
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}

/// Writes the JSON text of value to writer, indented when pretty, or refuses a value that JSON cannot carry before it writes.
pub fn write_json_to<W: Write, T: Serialize + ?Sized>(
    writer: W,
    value: &T,
    pretty: bool,
) -> Result<(), String> {
    refuse(value)?;
    let written = if pretty {
        serde_json::to_writer_pretty(writer, value)
    } else {
        serde_json::to_writer(writer, value)
    };
    written.map_err(|error| error.to_string())
}

/// The JSON value of value, or the refusal of a value that JSON cannot carry.
pub fn json_value<T: Serialize>(value: T) -> Result<Value, String> {
    refuse(&value)?;
    serde_json::to_value(value).map_err(|error| error.to_string())
}

/// The JSON number of a float that a `json!` member holds, or the refusal of a number that JSON cannot carry with path, the path of
/// the member in the built value. `json!` turns such a number into `null` while it builds the value, before any writer walks it,
/// so a member that holds a float from the platform or from arithmetic takes it through this function:
/// `json!({"x": json_number("x", x)?})`.
pub fn json_number(path: &str, value: impl Into<f64>) -> Result<Value, String> {
    let value = value.into();
    match refusal_of(path, value) {
        Some(reason) => Err(reason),
        None => Ok(Value::from(value)),
    }
}

/// A number that JSON can carry: a finite `f64`, made only through [`Finite::at`] or `try_from`, which refuse NaN, Infinity and
/// -Infinity with the path of the value. A length, a point or a scale enters the system as `Finite` where it is read, so a `json!`
/// member holds it and writes its number, and a drawing path without an error channel never holds a number JSON cannot carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Finite(f64);

impl Finite {
    /// The finite number of value, or the refusal of a number JSON cannot carry with path, the path of the value where it is read.
    pub fn at(path: &str, value: impl Into<f64>) -> Result<Finite, String> {
        let value = value.into();
        match refusal_of(path, value) {
            Some(reason) => Err(reason),
            None => Ok(Finite(value)),
        }
    }

    /// The whole number value, which is always finite, for a constant.
    pub const fn whole(value: i32) -> Finite {
        Finite(value as f64)
    }

    /// The number.
    pub fn get(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for Finite {
    type Error = String;

    fn try_from(value: f64) -> Result<Finite, String> {
        Finite::at("the value", value)
    }
}

impl TryFrom<f32> for Finite {
    type Error = String;

    fn try_from(value: f32) -> Result<Finite, String> {
        Finite::at("the value", value)
    }
}

impl From<Finite> for f64 {
    fn from(value: Finite) -> f64 {
        value.0
    }
}

impl From<Finite> for Value {
    fn from(value: Finite) -> Value {
        Value::from(value.0)
    }
}

impl<'de> serde::Deserialize<'de> for Finite {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Finite, D::Error> {
        let value = <f64 as serde::Deserialize>::deserialize(deserializer)?;
        Finite::try_from(value).map_err(serde::de::Error::custom)
    }
}

/// The refusal of value at path when JSON cannot carry it, or None for a finite number.
fn refusal_of(path: &str, value: f64) -> Option<String> {
    let number = if value.is_nan() {
        "NaN"
    } else if value == f64::INFINITY {
        "Infinity"
    } else if value == f64::NEG_INFINITY {
        "-Infinity"
    } else {
        return None;
    };
    Some(format!("{path} is {number}, which JSON cannot carry"))
}

fn refuse<T: Serialize + ?Sized>(value: &T) -> Result<(), String> {
    match json_refusal(value) {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}

/// The end of the walk: a number that JSON cannot carry, or an error of the serialization of the value itself.
#[derive(Debug)]
enum Stop {
    Refused(String),
    Failed(String),
}

impl fmt::Display for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stop::Refused(text) | Stop::Failed(text) => formatter.write_str(text),
        }
    }
}

impl std::error::Error for Stop {}

impl ser::Error for Stop {
    fn custom<M: fmt::Display>(message: M) -> Self {
        Stop::Failed(message.to_string())
    }
}

fn named(path: &str) -> &str {
    if path.is_empty() { "the value" } else { path }
}

fn member(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

/// The text of a map key as JSON writes it: a string key is its text, and another key is its JSON text.
fn key_text<T: Serialize + ?Sized>(key: &T) -> String {
    match key.serialize(serde_json::value::Serializer) {
        Ok(Value::String(text)) => text,
        Ok(other) => other.to_string(),
        Err(_) => String::from("?"),
    }
}

/// The serializer that writes nothing and refuses the first number that JSON cannot carry, at path.
struct Check {
    path: String,
}

/// The elements of a sequence or a tuple, numbered from 0.
struct Items {
    path: String,
    next: usize,
}

/// The entries of a map, under the text of the key that came before each value.
struct Entries {
    path: String,
    key: String,
}

/// The fields of a struct, under their serialized names.
struct Fields {
    path: String,
}

impl Items {
    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Stop> {
        let path = format!("{}[{}]", self.path, self.next);
        self.next += 1;
        value.serialize(Check { path })
    }
}

impl Serializer for Check {
    type Ok = ();
    type Error = Stop;
    type SerializeSeq = Items;
    type SerializeTuple = Items;
    type SerializeTupleStruct = Items;
    type SerializeTupleVariant = Items;
    type SerializeMap = Entries;
    type SerializeStruct = Fields;
    type SerializeStructVariant = Fields;

    fn serialize_bool(self, _: bool) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_i8(self, _: i8) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_i16(self, _: i16) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_i32(self, _: i32) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_i64(self, _: i64) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_i128(self, _: i128) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_u8(self, _: u8) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_u16(self, _: u16) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_u32(self, _: u32) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_u64(self, _: u64) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_u128(self, _: u128) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_f32(self, value: f32) -> Result<(), Stop> {
        self.serialize_f64(f64::from(value))
    }
    fn serialize_f64(self, value: f64) -> Result<(), Stop> {
        match refusal_of(&named(&self.path), value) {
            Some(reason) => Err(Stop::Refused(reason)),
            None => Ok(()),
        }
    }
    fn serialize_char(self, _: char) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_str(self, _: &str) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_none(self) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Stop> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result<(), Stop> {
        Ok(())
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Stop> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Stop> {
        value.serialize(Check {
            path: member(&self.path, variant),
        })
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Items, Stop> {
        Ok(Items {
            path: self.path,
            next: 0,
        })
    }
    fn serialize_tuple(self, _: usize) -> Result<Items, Stop> {
        Ok(Items {
            path: self.path,
            next: 0,
        })
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Items, Stop> {
        Ok(Items {
            path: self.path,
            next: 0,
        })
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Items, Stop> {
        Ok(Items {
            path: member(&self.path, variant),
            next: 0,
        })
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Entries, Stop> {
        Ok(Entries {
            path: self.path,
            key: String::new(),
        })
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Fields, Stop> {
        Ok(Fields { path: self.path })
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Fields, Stop> {
        Ok(Fields {
            path: member(&self.path, variant),
        })
    }
}

impl SerializeSeq for Items {
    type Ok = ();
    type Error = Stop;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}

impl SerializeTuple for Items {
    type Ok = ();
    type Error = Stop;
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}

impl SerializeTupleStruct for Items {
    type Ok = ();
    type Error = Stop;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}

impl SerializeTupleVariant for Items {
    type Ok = ();
    type Error = Stop;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Stop> {
        self.element(value)
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}

impl SerializeMap for Entries {
    type Ok = ();
    type Error = Stop;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Stop> {
        self.key = key_text(key);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Stop> {
        value.serialize(Check {
            path: member(&self.path, &self.key),
        })
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}

impl SerializeStruct for Fields {
    type Ok = ();
    type Error = Stop;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Stop> {
        value.serialize(Check {
            path: member(&self.path, key),
        })
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}

impl SerializeStructVariant for Fields {
    type Ok = ();
    type Error = Stop;
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Stop> {
        value.serialize(Check {
            path: member(&self.path, key),
        })
    }
    fn end(self) -> Result<(), Stop> {
        Ok(())
    }
}
