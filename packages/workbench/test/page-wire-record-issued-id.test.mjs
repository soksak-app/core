// A recording writes an identifier that the page issues (packages/workbench/ids.js) as a page variable, so a replay that the page runs
// with another issued identifier matches the case (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const CASE = "issued-id-record";

test("a recording names a page-issued space id by a page variable, and a replay with another issued id matches the case", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-issued-id-"));
  const file = join(directory, `${CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = CASE;
    const recording = openPageWire(CASE, dir);
    await recording.call("workspace", { kind: "patch", id: "prj-one", patch: { activeSpaceId: "spc-abcdef" } });
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.equal(written.steps[0].call.payload.patch.activeSpaceId, "$generated-1", "the recorded call holds the id of the run as a literal");
    assert.equal(written.variables["generated-1"].source, "page");

    delete process.env.PAGE_WIRE_RECORD;
    const replay = openPageWire(CASE, dir);
    await replay.call("workspace", { kind: "patch", id: "prj-one", patch: { activeSpaceId: "spc-zyxwvu" } });
    await replay.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

const SEEDED_CASE = "seeded-workspace-patch-record";

test("a recording answers a workspace patch from the seeded workspace: true for its project and false for another", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-seeded-patch-"));
  const file = join(directory, `${SEEDED_CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = SEEDED_CASE;
    const recording = openPageWire(SEEDED_CASE, dir);
    recording.seedWorkspace({ settings: { format: 1 }, projects: { format: 4, projects: [{ id: "prj-one", root: "$root", title: "one", spaces: [], settings: {} }] }, "plugin-data": { format: 1, plugins: {} } });
    assert.equal(await recording.call("workspace", { kind: "patch", id: "prj-two", patch: { activeSpaceId: "spc-abcdef" } }), false);
    assert.equal(await recording.call("workspace", { kind: "patch", id: "prj-one", patch: { activeSpaceId: "spc-abcdef" } }), true);
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    const replies = written.steps.filter((step) => "reply" in step).map((step) => step.reply);
    assert.deepEqual(replies, [{ result: false }, { result: true }]);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
