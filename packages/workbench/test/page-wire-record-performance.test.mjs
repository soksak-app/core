// A recording answers the performance switch `on` with the reply that the page receives for it, so a recording of a case that switches the
// performance trace on (settings-debug-switch) completes: the call holds the reply of the recorded case that switches it.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "performance-record";

test("a recording answers the performance switch on with the reply of the page", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-performance-"));
  const file = join(directory, `${CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = CASE;
    const recording = openPageWire(CASE, dir);
    const reply = await recording.call("performance", { action: "on" });
    assert.equal(reply, null);
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps, [
      { call: { name: "performance", payload: { action: "on" } } },
      { reply: { result: null } },
    ]);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
