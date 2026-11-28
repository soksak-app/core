// A case is the record of one test. A recording that a second test of the same run opens for a case file that the run already recorded
// fails at its opening and writes nothing (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "one-test-record";

test("a second test of one run that records a case the run already recorded fails at its opening and writes nothing", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-record-"));
  const file = join(directory, `${CASE}.json`);
  const before = JSON.stringify({ name: CASE, description: "A case of the recorder test.", replay: true, steps: [] }, null, 2) + "\n";
  writeFileSync(file, before);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const dir = pathToFileURL(`${directory}/`);
    await openPageWire(CASE, dir).finish();
    assert.throws(() => openPageWire(CASE, dir),
      (error) => error.message.includes(`${CASE}: `) && error.message.includes("recorded by a second test of this run") && error.message.includes("record of one test"));
    assert.equal(readFileSync(file, "utf8"), before);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
