// A recording refuses to start while a page-wire case that another test opened is not finished, because the page sends the calls of
// that case to the wire that is open at the time (docs/spec/cases/page-wire/README.md#producer-runs).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const EMPTY = (name) => JSON.stringify({ name, description: "An empty case of the recorder test.", replay: true, steps: [] }, null, 2) + "\n";

test("a recording refuses to start while an earlier case is not finished, and names that case", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-unfinished-"));
  writeFileSync(join(directory, "left-open.json"), EMPTY("left-open"));
  writeFileSync(join(directory, "recorded.json"), EMPTY("recorded"));
  const url = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "recorded";
  try {
    const leftOpen = openPageWire("left-open", url);
    assert.throws(() => openPageWire("recorded", url), /left-open/);
    await leftOpen.finish();
    await assert.doesNotReject(openPageWire("recorded", url).finish());
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
