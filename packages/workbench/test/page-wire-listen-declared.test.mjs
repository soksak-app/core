// A recording answers a listener registration with the reply that the test declares for its listen key, and the committed case is not read
// for it, so the case file may be absent (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "listen-declared-record";

test("a recorded listen that the test declares held waits for its release, with no case file", async () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  const directory = mkdtempSync(join(tmpdir(), "page-wire-listen-"));
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = openPageWire(CASE, pathToFileURL(`${directory}/`));
    wire.declareReply("listen:view-call#1", { held: true });
    let settled = false;
    const registration = wire.on("view-call", () => {}).then(() => { settled = true; });
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(settled, false, "the registration is pending until the test releases it");
    wire.release("view-call");
    await registration;
    assert.equal(settled, true);
    await wire.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
