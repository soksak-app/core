//! The JSON writer of the host is the refusing writer of the command line library (docs/spec/hosts.md#rules), which the host, the
//! command line and the gpuikit workbench share, so a value that JSON cannot carry is refused with its path in each of them alike.

pub use soksak_sok::json_write::{
    Finite, json_number, json_refusal, json_value, write_json, write_json_pretty,
    write_json_pretty_string, write_json_string, write_json_to,
};
