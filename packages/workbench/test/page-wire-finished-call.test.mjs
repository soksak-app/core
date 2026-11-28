// A call that reaches a page-wire case after its test finished the case is refused with an error that names the case, because the
// page work that makes the call belongs to an earlier test (docs/spec/cases/page-wire/README.md#producer-runs).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

test("a call that reaches a case after its test finished the case is refused and names the case", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-finished-"));
  writeFileSync(join(directory, "finished-case.json"), JSON.stringify({
    name: "finished-case", description: "A case that one call answers.", replay: true,
    steps: [{ call: { name: "windowReady" } }, { reply: { result: null } }],
  }, null, 2) + "\n");
  const saved = process.env.PAGE_WIRE_RECORD;
  delete process.env.PAGE_WIRE_RECORD;
  try {
    const wire = openPageWire("finished-case", pathToFileURL(`${directory}/`));
    assert.equal(await wire.call("windowReady"), null);
    await wire.finish();
    await assert.rejects(wire.call("windowReady"), /finished-case.*after its test finished the case/);
  } finally {
    if (saved !== undefined) process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
