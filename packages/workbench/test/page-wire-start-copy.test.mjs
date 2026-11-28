// A case with a start member holds no start steps of its own: the start case plays them (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const startSteps = [
  { call: { name: "workspace", payload: { kind: "snapshot" } } },
  { reply: { result: { common: {}, projects: [], open: [] } } },
];

function caseDirectory(cases) {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-start-copy-"));
  for (const kase of cases) writeFileSync(join(directory, `${kase.name}.json`), `${JSON.stringify(kase, null, 2)}\n`);
  return { directory, url: pathToFileURL(`${directory}/`) };
}

test("a case that copies the steps of its start case is refused", () => {
  const { directory, url } = caseDirectory([
    { name: "start-snapshot", description: "A start case.", replay: true, steps: startSteps },
    { name: "copy-snapshot", description: "A case that copies its start.", replay: true, start: "start-snapshot",
      steps: [...startSteps, { call: { name: "log", payload: { action: "clock" } } }, { reply: { result: { ts_us: 1, mono_ns: 2 } } }] },
  ]);
  try {
    assert.throws(() => openPageWire("copy-snapshot", url), /copies the steps of its start case start-snapshot/);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a case with a start member and its own steps only is accepted", () => {
  const { directory, url } = caseDirectory([
    { name: "start-snapshot", description: "A start case.", replay: true, steps: startSteps },
    { name: "own-snapshot", description: "A case with its own steps.", replay: true, start: "start-snapshot",
      steps: [{ call: { name: "log", payload: { action: "clock" } } }, { reply: { result: { ts_us: 1, mono_ns: 2 } } }] },
  ]);
  try {
    assert.doesNotThrow(() => openPageWire("own-snapshot", url));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
