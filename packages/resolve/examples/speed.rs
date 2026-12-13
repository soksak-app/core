//! The time of the resolver on a list of 1,000 rows of four nodes: the first state, one changed row, a typed text and a row inserted
//! above, the least and the median of 50 (docs/spec/plugin-ui.md#the-resolver). The input is the file of packages/resolve/speed.mjs on stdin.

use std::io::Read;
use std::time::Instant;

use serde_json::Value;
use spec_resolve::Surface;

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let input: Value = serde_json::from_slice(&input).unwrap();
    let mut times = vec![Vec::new(); input["updates"][0].as_array().unwrap().len()];
    for round in input["updates"].as_array().unwrap() {
        let mut surface = Surface::mount_json(input["mount"].as_str().unwrap().as_bytes()).unwrap();
        for (i, update) in round.as_array().unwrap().iter().enumerate() {
            let started = Instant::now();
            let answer = surface.update_json(update.as_str().unwrap().as_bytes());
            let _: Value = serde_json::from_str(&answer).unwrap();
            times[i].push(started.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for (name, times) in input["names"].as_array().unwrap().iter().zip(&mut times) {
        times.sort_by(f64::total_cmp);
        println!(
            "native {}: least {:.2} ms, median {:.2} ms",
            name.as_str().unwrap(),
            times[0],
            times[times.len() / 2]
        );
    }
}
