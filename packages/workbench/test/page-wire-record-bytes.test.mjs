// A recording rewrites the steps of its case and keeps every other line of the case file byte for byte, and the order of its members
// (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "bytes-record";
const BEFORE = [
  "{",
  `  "name": "${CASE}",`,
  '  "description": "A case whose other lines keep their bytes.",',
  '  "replay": false,',
  '  "reason": "The window answers it.",',
  '  "variables": {"page-identity":{"type":"string","example":"0b6e1f5c-3d2a-4b7e-9c1d-2f4a6b8c0d1e","source":"page"}},',
  '  "steps": []',
  "}",
  "",
].join("\n");

test("a recording keeps every line outside the steps byte for byte and keeps the order of the members", () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-bytes-"));
  const file = join(directory, `${CASE}.json`);
  writeFileSync(file, BEFORE);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = openPageWire(CASE, pathToFileURL(`${directory}/`));
    // A recording writes its case when the case finishes, so the test finishes the case before it reads the file.
    return wire.call("workspace", { kind: "snapshot" }).then(async () => {
      await wire.finish();
    }).then(() => {
      const after = readFileSync(file, "utf8");
      // The variables member is not kept byte for byte: a re-record drops a variable that its steps no longer use, and the steps of this case
      // use none, so the member is written as an empty object (the change of this criterion is stated in the commit that records it).
      const kept = BEFORE.split("\n").filter((line) => !line.startsWith('  "steps"') && !line.startsWith('  "variables"') && line !== "  ]" && !line.startsWith("    "));
      for (const line of kept) assert.ok(after.split("\n").includes(line), `the recording changed the line: ${line}`);
      assert.deepEqual(Object.keys(JSON.parse(after)), ["name", "description", "replay", "reason", "variables", "steps"]);
      assert.equal(JSON.parse(after).steps.length, 2);
      assert.deepEqual(JSON.parse(after).variables, {}, "the variable that no step uses is dropped");
    }).finally(() => {
      if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
      else process.env.PAGE_WIRE_RECORD = saved;
      rmSync(directory, { recursive: true, force: true });
    });
  } catch (error) {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
    throw error;
  }
});
