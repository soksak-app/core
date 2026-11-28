// A recording writes the calls that the page sent in their order, so a step of the case that the page no longer sends is removed, and
// a test that fails before it finishes its case closes the case (docs/spec/cases/page-wire/README.md#reader-semantics).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import * as pageWire from "./runtime/page-wire.js";

const { openPageWire } = pageWire;

const withRecording = (name, body) => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = name;
  try {
    return body();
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

test("a recording of a case that the page no longer calls writes no step of the case", () => {
  const { directory, url } = directoryWith({ "stale-case": STALE });
  try {
    withRecording("stale-case", () => openPageWire("stale-case", url).finish());
    const written = JSON.parse(readFileSync(join(directory, "stale-case.json"), "utf8"));
    assert.deepEqual(written.steps, [], "the recording kept a step that the page no longer sends");
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a test that leaves its recording open does not block the recording of the next test", () => {
  const { directory, url } = directoryWith({ "left-open": [], recorded: STALE });
  try {
    withRecording("recorded", () => {
      openPageWire("left-open", url);
      pageWire.closeOpenWires();
      assert.doesNotThrow(() => openPageWire("recorded", url).finish());
    });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
