import assert from "node:assert/strict";
import test from "node:test";

import { footprintOf } from "../../../../measure-page-memory.mjs";

// The physical footprint of a process is a value of the macOS kernel, which the process table reads only on darwin.
test("the footprint of this process is read and an unknown pid is refused", () => {
  assert.ok(footprintOf(process.pid) > 0, "this process has a footprint");
  assert.throws(() => footprintOf(2_000_000_000), new Error("the footprint of pid 2000000000 is not readable"));
});
