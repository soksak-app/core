//! Runs the resolver natively on the surfaces of stdin, a JSON array of {mount, updates}, and writes the answer of each call on a line,
//! so a test compares the bytes of the native crate with those of its wasm32 module.

use std::io::{Read, Write};

use serde_json::Value;
use spec_resolve::Surface;

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let surfaces: Vec<Value> = serde_json::from_slice(&input).unwrap();
    let mut out = std::io::stdout().lock();
    for each in surfaces {
        match Surface::mount_json(each["mount"].as_str().unwrap().as_bytes()) {
            Ok(mut surface) => {
                for update in each["updates"].as_array().unwrap() {
                    writeln!(
                        out,
                        "{}",
                        surface.update_json(update.as_str().unwrap().as_bytes())
                    )
                    .unwrap();
                }
            }
            Err(error) => writeln!(out, "{}", serde_json::json!({ "error": error })).unwrap(),
        }
    }
}
