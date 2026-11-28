// A refused recording leaves its case file byte for byte as it was, and writes no start case: a recording writes its case and the start
// cases that it names only after the whole recording succeeds (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "refused-record";
const EVENT = "window-active";

test("a recording refused after its start leaves the case file and the start case files as they were", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-refused-"));
  const file = join(directory, `${CASE}.json`);
  const before = `${JSON.stringify({ name: CASE, description: "A case of the refused recorder test.", replay: true, steps: [] }, null, 2)}\n`;
  writeFileSync(file, before);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = openPageWire(CASE, pathToFileURL(`${directory}/`));
    await wire.on(EVENT, () => {});
    wire.deliverNotice({ event: EVENT, payload: { count: 1 } });
    wire.markStart();
    assert.throws(() => wire.deliverNotice(), (error) => error.message.includes("only when the test gives its event and payload"));
    await assert.rejects(wire.finish(), /only when the test gives its event and payload/);
    assert.equal(readFileSync(file, "utf8"), before, "the refused recording changed the case file");
    assert.deepEqual(readdirSync(directory), [`${CASE}.json`], "the refused recording wrote a start case file");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
