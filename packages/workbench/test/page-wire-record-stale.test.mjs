// A recording writes the calls that the page sent in their order. A recording that sent no call writes no case, so the committed steps stay,
// and a test that fails before it finishes its case closes the case (docs/spec/cases/page-wire/README.md#reader-semantics).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import * as pageWire from "./runtime/page-wire.js";

const { closeOpenWires, openPageWire, openWireMark } = pageWire;

// The recorder refuses a second open while one is open in a recording, so this test, which opens two cases of a temporary folder,
// runs with no recording: the batch that records the page tests sets PAGE_WIRE_RECORD for every test file of its run.
const withoutRecording = async (body) => {
  const saved = process.env.PAGE_WIRE_RECORD;
  delete process.env.PAGE_WIRE_RECORD;
  try {
    return await body();
  } finally {
    if (saved !== undefined) process.env.PAGE_WIRE_RECORD = saved;
  }
};

const withRecording = async (name, body) => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = name;
  try {
    return await body();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
};

const directoryWith = (cases) => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-stale-"));
  for (const [name, steps] of Object.entries(cases)) {
    writeFileSync(join(directory, `${name}.json`), JSON.stringify({ name, description: "A case of the recorder test.", replay: true, steps }, null, 2) + "\n");
  }
  return { directory, url: pathToFileURL(`${directory}/`) };
};

const STALE = [{ call: { name: "gone" } }, { reply: { result: 1 } }];

test("a recording whose test sends no call of the case writes no case, so the committed steps stay", async () => {
  const { directory, url } = directoryWith({ "stale-case": STALE });
  const before = readFileSync(join(directory, "stale-case.json"), "utf8");
  try {
    await withRecording("stale-case", () => openPageWire("stale-case", url).finish());
    assert.equal(readFileSync(join(directory, "stale-case.json"), "utf8"), before, "the recording wrote a case that no call of the test recorded");
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a test that leaves its recording open does not block the recording of the next test", async () => {
  const { directory, url } = directoryWith({ "left-open": [], recorded: STALE });
  try {
    await withRecording("recorded", async () => {
      openPageWire("left-open", url);
      await pageWire.closeOpenWires();
      await assert.doesNotReject(openPageWire("recorded", url).finish());
    });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("closing the cases of a test keeps the case that a file opened before the test", () => withoutRecording(async () => {
  const { directory, url } = directoryWith({ outer: [], inner: [] });
  try {
    const outer = openPageWire("outer", url);
    const mark = openWireMark();
    const inner = openPageWire("inner", url);
    await closeOpenWires(mark);
    const innerError = await inner.call("probe").then(() => "", (error) => error.message);
    assert.match(innerError, /after its test finished the case/);
    const outerError = await outer.call("probe").then(() => "", (error) => error.message);
    assert.doesNotMatch(outerError, /after its test finished the case/, "the case that the file opened was closed with the test");
    await assert.rejects(outer.finish());
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}));
