//! Reads one request of the placement rules on each line of stdin and writes its answer on a line of stdout, the bytes of `answer_json`: the
//! native side of the tests that hold the module built for wasm32 to the native crate (packages/engine-wasm, F2190).

use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        out.write_all(&soksak_placement::answer_json(line?.as_bytes()))?;
        out.write_all(b"\n")?;
    }
    out.flush()
}
