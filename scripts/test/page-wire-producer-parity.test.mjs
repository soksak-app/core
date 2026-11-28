// The Go producer and the Rust replayer of the page-wire cases answer the same call names. Each side is read from its source: the
// call names of the function `pageWireInvoke` of the Go producer and of `invoke` of the Rust replayer. The comparison is repository
// level, because it reads a source of each host package, which a test of one package may not read (make check-boundaries).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// A case label, a Rust match arm or a Rust comparison that names a call.
const CALL_BRANCH = /case "(\w+)":|"(\w+)" =>|name == "(\w+)"/g;

/** The sorted call names that the function starting at `signature` answers in `source`. It ends at the first line that is a closing brace. */
function callNames(source, signature, file) {
  const start = source.indexOf(`\n${signature}`);
  assert.notEqual(start, -1, `${file}: ${signature} is missing`);
  const body = start + 1;
  const end = source.indexOf("\n}\n", body);
  assert.notEqual(end, -1, `${file}: ${signature} has no closing brace at the start of a line`);
  const names = new Set();
  for (const match of source.slice(body, body + end).matchAll(CALL_BRANCH)) {
    for (const name of match.slice(1)) if (name) names.add(name);
  }
  return [...names].sort();
}

test("the Go producer and the Rust replayer answer the same page-wire call names", () => {
  const goFile = "packages/host/go/tests/page_wire_test.go";
  const rustFile = "packages/host/rust/tests/page_wire_test.rs";
  const goNames = callNames(readFileSync(new URL(`../../${goFile}`, import.meta.url), "utf8"), "func pageWireInvoke(", goFile);
  const rustNames = callNames(readFileSync(new URL(`../../${rustFile}`, import.meta.url), "utf8"), "fn invoke(", rustFile);
  assert.deepEqual(goNames, rustNames, `the Go producer answers ${goNames.join(", ")}, the Rust replayer answers ${rustNames.join(", ")}`);
});
