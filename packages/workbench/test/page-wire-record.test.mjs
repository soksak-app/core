// A recording (PAGE_WIRE_RECORD) writes only the case that its command names. Another case of the run replays and is not written.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { openPageWire } from "./runtime/page-wire.js";

/** Runs the function with PAGE_WIRE_RECORD set to the value, and restores the environment afterwards. */
function withRecord(value, run) {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = value;
  try {
    return run();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
}

test("a recording of another case opens it without writing its case file", () => {
  const file = fileURLToPath(new URL("../../../docs/spec/cases/page-wire/setup-parts-read.json", import.meta.url));
  const before = readFileSync(file, "utf8");
  withRecord("setup-parts-read-dark", () => {
    openPageWire("setup-parts-read");
  });
  assert.equal(readFileSync(file, "utf8"), before);
});

test("a recording without a case name opens a committed run case without writing it", () => {
  const file = fileURLToPath(new URL("../../../docs/spec/cases/page-wire/setup-parts-read.json", import.meta.url));
  const before = readFileSync(file, "utf8");
  withRecord("1", () => {
    openPageWire("setup-parts-read");
  });
  assert.equal(readFileSync(file, "utf8"), before);
});
