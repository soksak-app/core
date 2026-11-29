// A recording stores a settings write in the scope that it names: a write with the id of a project removes its keys from that project's
// settings, so the next snapshot of the recording does not hold them (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "project-settings-record";

test("a recording removes the project key of a project-scope settings write from the next snapshot", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-project-settings-"));
  writeFileSync(join(directory, `${CASE}.json`), `${JSON.stringify({ name: CASE, description: "A case that resets a project setting.", replay: true, steps: [] }, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = openPageWire(CASE, pathToFileURL(`${directory}/`));
    wire.seedWorkspace({
      projects: { format: 4, projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: { mode: "light", top: true } }] },
    });
    await wire.call("workspace", { kind: "settings", id: "prj-a", patch: {}, remove: ["mode"] });
    const snapshot = await wire.call("workspace", { kind: "snapshot" });
    const project = snapshot.projects.find((item) => item.id === "prj-a");
    assert.deepEqual(project.settings, { top: true }, "the project settings still hold the key that the reset removed");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
