// The diagnostic PAGE_WIRE_NOTICE_LOG records, for each deliverNotice() without an argument, the call site and the notice that the replay
// plays (docs/spec/cases/page-wire/README.md). The test names the call site of its own call.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "notice-log";
const EVENT = "window-active";

test("the notice log names the call site and the event and payload of a deliverNotice() without an argument", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-notice-log-"));
  writeFileSync(join(directory, `${CASE}.json`), `${JSON.stringify({ name: CASE, description: "A case of the notice log test.", replay: true, steps: [{ notice: { event: EVENT, payload: { count: 2 } } }] }, null, 2)}\n`);
  const saved = { log: process.env.PAGE_WIRE_NOTICE_LOG, record: process.env.PAGE_WIRE_RECORD };
  const log = join(directory, "notices.jsonl");
  process.env.PAGE_WIRE_NOTICE_LOG = log;
  delete process.env.PAGE_WIRE_RECORD;
  try {
    const wire = openPageWire(CASE, pathToFileURL(`${directory}/`));
    await wire.on(EVENT, () => {});
    wire.deliverNotice();
    await wire.finish();
    const [entry] = readFileSync(log, "utf8").trim().split("\n").map((line) => JSON.parse(line));
    assert.equal(entry.event, EVENT);
    assert.deepEqual(entry.payload, { count: 2 });
    assert.match(entry.frames[0], /page-wire-notice-log\.test\.mjs:\d+:\d+/);
  } finally {
    for (const [key, value] of [["PAGE_WIRE_NOTICE_LOG", saved.log], ["PAGE_WIRE_RECORD", saved.record]]) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    rmSync(directory, { recursive: true, force: true });
  }
});
