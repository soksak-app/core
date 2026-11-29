// A workspace change of a page-wire case holds the stored form of each file that it names, which the producers write before the next
// step (docs/spec/cases/page-wire/README.md#steps).
import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { readCase } from "@soksak/plugin-api/wire-case";
import { SHAPE } from "./runtime/page-wire.js";

const CASE = "workspace-change-form";

// Reads a case file of one workspace change from a folder of its own.
function readChange(value) {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-change-"));
  try {
    writeFileSync(join(directory, `${CASE}.json`), JSON.stringify({ name: CASE, description: "A workspace change.", replay: true, steps: [{ change: { state: "workspace", value } }] }));
    return readCase(pathToFileURL(`${directory}/`), CASE, SHAPE);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test("a workspace change whose projects member is an array and not the stored form of projects.json is refused", () => {
  assert.throws(() => readChange({ projects: [] }), /projects format must be 4/);
});

test("a workspace change that holds the stored form of projects.json is read", () => {
  assert.doesNotThrow(() => readChange({ projects: { format: 4, projects: [] } }));
});
