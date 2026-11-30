// A recording writes an identifier that the page issues (packages/workbench/ids.js) as a page variable, so a replay that the page runs
// with another issued identifier matches the case (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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

const TEXT_CASE = "issued-id-in-text-record";

// A text that holds an issued identifier, such as the place of an error, changes with each run; the case declares a page variable at its
// path, and a recording keeps that variable, so a replay with another issued identifier matches the case.
test("a recording keeps the page variable that the case declares at the path of a text", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-issued-text-"));
  const file = join(directory, `${TEXT_CASE}.json`);
  writeFileSync(file, `${JSON.stringify({ name: TEXT_CASE, description: "d", replay: true,
    variables: { "failure-where": { type: "string", example: "surface status main tab-abcdef", source: "page" } },
    steps: [{ call: { name: "probe", payload: { where: "$failure-where" } } }, { reply: { result: null } }] }, null, 2)}\n`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = TEXT_CASE;
    const recording = openPageWire(TEXT_CASE, dir);
    recording.declareReply("probe", { result: null });
    await recording.call("probe", { where: "surface status main tab-ghijkl" });
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.equal(written.steps[0].call.payload.where, "$failure-where", "the recorded call holds the text of the run as a literal");
    assert.equal(written.variables["failure-where"].source, "page");

    delete process.env.PAGE_WIRE_RECORD;
    const replay = openPageWire(TEXT_CASE, dir);
    await replay.call("probe", { where: "surface status main tab-mnopqr" });
    await replay.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

const MEASURED_CASE = "measured-variable-record";

// A producer replays a case with the example of each variable, so a measured time that the case names by a page variable keeps the variable
// in a recording, and does not become the measured marker, which a producer cannot send.
test("a recording keeps the page variable that the case declares at a measured field", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-measured-variable-"));
  const file = join(directory, `${MEASURED_CASE}.json`);
  writeFileSync(file, `${JSON.stringify({ name: MEASURED_CASE, description: "d", replay: true,
    variables: { "ts-us-1": { type: "integer", example: 1791000000000456, source: "page" } },
    steps: [{ call: { name: "probe", payload: { ts_us: "$ts-us-1" } } }, { reply: { result: null } }] }, null, 2)}\n`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = MEASURED_CASE;
    const recording = openPageWire(MEASURED_CASE, dir);
    recording.declareReply("probe", { result: null });
    await recording.call("probe", { ts_us: 1792000000000001 });
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.equal(written.steps[0].call.payload.ts_us, "$ts-us-1", "the recorded call holds the measured marker in place of the variable");
    assert.equal(written.variables["ts-us-1"].type, "integer");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a recording names a second measured value at a path that the case names by a page variable with a new variable of its kind", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-measured-variable-"));
  const file = join(directory, `${MEASURED_CASE}.json`);
  writeFileSync(file, `${JSON.stringify({ name: MEASURED_CASE, description: "d", replay: true,
    variables: { "ts-us-1": { type: "integer", example: 1791000000000456, source: "page" } },
    steps: [{ call: { name: "probe", payload: { events: [{ ts_us: "$ts-us-1" }, { ts_us: "$ts-us-1" }] } } }, { reply: { result: null } }] }, null, 2)}\n`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = MEASURED_CASE;
    const recording = openPageWire(MEASURED_CASE, dir);
    recording.declareReply("probe", { result: null });
    await recording.call("probe", { events: [{ ts_us: 1792000000000001 }, { ts_us: 1792000000000002 }] });
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    // A producer sends the example of each variable, and a measured marker is no value that it can send.
    assert.deepEqual(written.steps[0].call.payload.events, [{ ts_us: "$ts-us-1" }, { ts_us: "$ts-us-2" }]);
    assert.deepEqual(written.variables["ts-us-2"], { type: "integer", example: 1792000000000002, source: "page" });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
