// A recording answers the windowState call of the page with the null reply of the reply table of the recorder (knownReplies in
// page-wire.js), and writes the call with that reply. A recording without that entry stops at the call (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./page-wire.js";

test("a recording answers windowState with the null reply of the reply table, and writes the call with that reply", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-window-state-"));
  const file = join(directory, "window-state-record.json");
  writeFileSync(file, `${JSON.stringify({ name: "window-state-record", description: "A case of the window-state recorder test.", replay: true, steps: [] }, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "window-state-record";
  try {
    const wire = openPageWire("window-state-record", pathToFileURL(`${directory}/`));
    const reply = await wire.call("windowState");
    assert.equal(reply, null);
    // The recording writes its case file when it finishes (page-wire.js finish), so the file is read after the finish.
    await wire.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps, [{ call: { name: "windowState" } }, { reply: { result: null } }]);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
