// A recording writes the calls that the page sent in their order, so a step of the case that the page no longer sends is removed, and
// a test that fails before it finishes its case closes the case (docs/spec/cases/page-wire/README.md#reader-semantics).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import * as pageWire from "./runtime/page-wire.js";

const { closeOpenWires, openPageWire, openWireMark } = pageWire;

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

test("a recording of a case that the page no longer calls writes no step of the case", async () => {
  const { directory, url } = directoryWith({ "stale-case": STALE });
  try {
    await withRecording("stale-case", () => openPageWire("stale-case", url).finish());
    const written = JSON.parse(readFileSync(join(directory, "stale-case.json"), "utf8"));
    assert.deepEqual(written.steps, [], "the recording kept a step that the page no longer sends");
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

test("closing the cases of a test keeps the case that a file opened before the test", async () => {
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
});
