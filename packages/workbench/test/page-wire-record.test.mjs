// A recording (PAGE_WIRE_RECORD) writes only the case that its command names: a recording of another case is refused with an
// error that names the case file, and no case file is written before the first call of the page.
import assert from "node:assert/strict";
import test from "node:test";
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

test("a recording of a committed run case refuses to open it when the command names another case", () => {
  withRecord("settings-start-dark", () => {
    assert.throws(() => openPageWire("settings-plugin-list-run"), /PAGE_WIRE_RECORD names settings-start-dark.*settings-plugin-list-run\.json/);
  });
});

test("a recording without a case name refuses to open a committed run case", () => {
  withRecord("1", () => {
    assert.throws(() => openPageWire("settings-plugin-list-run"), /settings-plugin-list-run\.json/);
  });
});
