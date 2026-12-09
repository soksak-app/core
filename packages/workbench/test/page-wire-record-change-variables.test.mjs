// A recording writes a change that the test makes with the variables that the change step of the case holds at the same place: a
// project root of a workspace change stays the variable of the case, as the project root of a reply does
// (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

test("a recording keeps the variables of the change step of the case", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-change-variables-"));
  const file = join(directory, "change-variables-record.json");
  const project = (root) => ({ id: "prj-one", root, title: "one" });
  const initial = {
    name: "change-variables-record",
    description: "A case of the change variable recorder test.",
    replay: true,
    variables: { "root-prj-one": { type: "string", example: "/work/one" } },
    steps: [{ change: { state: "workspace", value: { projects: { format: 5, projects: [project("$root-prj-one")] } } } }],
  };
  writeFileSync(file, `${JSON.stringify(initial, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "change-variables-record";
  try {
    const wire = openPageWire("change-variables-record", pathToFileURL(`${directory}/`));
    wire.change({ state: "workspace", value: { projects: { format: 5, projects: [project("/work/one")] } } });
    await wire.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps, initial.steps);
    assert.deepEqual(written.variables, initial.variables);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
