// The generated copies of the region trees (scripts/generate-regions.mjs): the page module and the files that mygo embeds.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { regionFiles, regionFindings } from "../generate-regions.mjs";

test("a copy that differs, is missing or has no source is a finding", (t) => {
  const root = mkdtempSync(join(tmpdir(), "soksak-regions-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const write = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  write("docs/spec/regions/one.json", '{ "kind": "Column" }\n');
  assert.equal(regionFindings(root).length, 2, "the page module and the mygo copy are missing");
  for (const [path, text] of Object.entries(regionFiles(root))) write(path, text);
  assert.deepEqual(regionFindings(root), []);
  write("docs/spec/regions/one.json", '{ "kind": "Row" }\n');
  assert.equal(regionFindings(root).length, 2);
  for (const [path, text] of Object.entries(regionFiles(root))) write(path, text);
  write("packages/workbench-mygo/src/regions/two.json", "{}\n");
  assert.deepEqual(regionFindings(root), ["packages/workbench-mygo/src/regions/two.json: has no source in docs/spec/regions; run node scripts/generate-regions.mjs"]);
});
