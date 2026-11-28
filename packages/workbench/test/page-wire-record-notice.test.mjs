// A recording writes the notice that the test delivers as a notice step, with its generated identifiers named as page variables. A
// notice that the test delivers during a replay must match its notice step (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const EVENT = "window-active";
const GENERATED = "3f9a1c2e-5b7d-4e8f-9a0b-1c2d3e4f5a6b";

/** Runs the function with PAGE_WIRE_RECORD set to the case name in a directory of its own, and removes the directory afterwards. */
async function withRecording(caseName, initial, run) {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-notice-"));
  const file = join(directory, `${caseName}.json`);
  writeFileSync(file, `${JSON.stringify({ name: caseName, description: "A case of the notice recorder test.", replay: true, steps: initial }, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = caseName;
  try {
    return await run(pathToFileURL(`${directory}/`), file);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
}

test("a recording writes the notice that the test delivers, with its generated identifier as a page variable", async () => {
  await withRecording("notice-record", [], async (dir, file) => {
    const wire = openPageWire("notice-record", dir);
    let received;
    await wire.on(EVENT, (payload) => { received = payload; });
    wire.deliverNotice({ event: EVENT, payload: { id: GENERATED, count: 2 } });
    assert.deepEqual(received, { id: GENERATED, count: 2 });
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps, [{ notice: { event: EVENT, payload: { id: "$generated-1", count: 2 } } }]);
    assert.equal(written.variables["generated-1"].example, GENERATED);
    await wire.finish();
  });
});

test("a recording refuses a deliverNotice that names no event and payload, and writes nothing", async () => {
  await withRecording("notice-refused", [], async (dir, file) => {
    const before = readFileSync(file, "utf8");
    const wire = openPageWire("notice-refused", dir);
    await wire.on(EVENT, () => {});
    assert.throws(() => wire.deliverNotice(), (error) => error.message.includes("notice-refused: ") && error.message.includes("only when the test gives its event and payload"));
    assert.equal(readFileSync(file, "utf8"), before);
    await assert.rejects(wire.finish(), /only when the test gives its event and payload/);
  });
});

test("a replay refuses a delivered notice whose payload differs from its notice step", async () => {
  const kase = [{ notice: { event: EVENT, payload: { count: 2 } } }];
  const saved = process.env.PAGE_WIRE_RECORD;
  delete process.env.PAGE_WIRE_RECORD;
  const directory = mkdtempSync(join(tmpdir(), "page-wire-notice-"));
  writeFileSync(join(directory, "notice-replay.json"), `${JSON.stringify({ name: "notice-replay", description: "A replayed notice.", replay: true, steps: kase }, null, 2)}\n`);
  try {
    const wire = openPageWire("notice-replay", pathToFileURL(`${directory}/`));
    await wire.on(EVENT, () => {});
    assert.throws(() => wire.deliverNotice({ event: EVENT, payload: { count: 3 } }), (error) => error.message.includes("notice-replay: ") && error.message.includes("count"));
  } finally {
    if (saved !== undefined) process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
