// A recording keeps the replay flag and the reason of the case that it writes, and the file keeps the order of the committed cases:
// name, description, replay, reason, start, steps, variables (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "status-record";

test("a recording keeps replay false and its reason, and writes the members in the committed order", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-status-"));
  const file = join(directory, `${CASE}.json`);
  writeFileSync(file, `${JSON.stringify({ name: CASE, description: "A case that does not replay.", replay: false, reason: "The window answers it.", steps: [] }, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = openPageWire(CASE, pathToFileURL(`${directory}/`));
    await wire.call("workspace", { kind: "snapshot" });
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.equal(written.replay, false);
    assert.equal(written.reason, "The window answers it.");
    assert.deepEqual(Object.keys(written), ["name", "description", "replay", "reason", "steps"]);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
