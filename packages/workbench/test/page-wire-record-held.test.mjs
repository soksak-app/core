// A reply that the test releases is recorded with "held": true, because the test holds it until its release (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { createWire } from "@soksak/plugin-api/wire-case";
import { SHAPE, openPageWire } from "./runtime/page-wire.js";

const CASE = "held-record";
const SHAPE_WITH_REPLY = { ...SHAPE, recordReplies: { "workspace:snapshot": { result: { common: {}, projects: [] } } } };

test("a recorded reply that the test releases is recorded with held true", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = createWire(CASE, { name: CASE, description: "A recording of one held reply.", replay: true, steps: [] }, SHAPE_WITH_REPLY);
    const outcome = wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } }));
    assert.equal(outcome.error, undefined);
    wire.release();
    assert.deepEqual(wire.recorded.at(-1), { reply: { result: { common: {}, projects: [] }, held: true } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a release marks the reply that the test holds, not a reply answered before the notice", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = createWire(CASE, { name: CASE, description: "A recording of a reply held after a notice.", replay: true, steps: [] }, SHAPE_WITH_REPLY);
    assert.equal(wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } })).error, undefined);
    wire.recordNotice({ event: "workspace-changed" });
    assert.equal(wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } })).error, undefined);
    wire.release();
    const replies = wire.recorded.filter((step) => "reply" in step).map((step) => step.reply.held ?? false);
    assert.deepEqual(replies, [false, true], "the held reply is the one after the notice");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("each holdNext of a key holds one later reply of that key, so two writes in a row both wait for their releases", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = CASE;
  try {
    const wire = createWire(CASE, { name: CASE, description: "A recording of two held replies of one key.", replay: true, steps: [] }, SHAPE_WITH_REPLY);
    wire.holdNext("workspace:snapshot");
    wire.holdNext("workspace:snapshot");
    const held = [1, 2, 3].map(() => wire.match(wire.onTheWire({ name: "workspace", payload: { kind: "snapshot" } })).reply.held ?? false);
    assert.deepEqual(held, [true, true, false], "the two declared replies wait, the third is answered");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

// A notice that names a workspace is written with the change of the stored workspace before the notice (docs/spec/cases/page-wire/README.md).
const NOTICE_CASE = "notice-change";
const NOTICE_WORKSPACE = { settings: { format: 1, gap: 9 } };
const directoryURL = (directory) => pathToFileURL(`${directory}/`);

test("a notice that names a workspace records the stored change before the notice", async () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  const directory = mkdtempSync(join(tmpdir(), "page-wire-notice-change-"));
  process.env.PAGE_WIRE_RECORD = NOTICE_CASE;
  try {
    const wire = openPageWire(NOTICE_CASE, directoryURL(directory));
    await wire.on("workspace-changed", () => {});
    wire.deliverNotice({ event: "workspace-changed", workspace: NOTICE_WORKSPACE });
    await wire.finish();
    const { steps } = JSON.parse(readFileSync(join(directory, `${NOTICE_CASE}.json`), "utf8"));
    const notice = steps.findIndex((step) => "notice" in step);
    assert.deepEqual(steps[notice - 1], { change: { state: "workspace", value: NOTICE_WORKSPACE } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a replay plays the stored change of a notice before the notice", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-notice-replay-"));
  writeFileSync(join(directory, `${NOTICE_CASE}.json`), JSON.stringify({
    name: NOTICE_CASE,
    description: "A notice that follows the stored change of the workspace.",
    replay: true,
    steps: [{ change: { state: "workspace", value: NOTICE_WORKSPACE } }, { notice: { event: "workspace-changed" } }],
  }));
  try {
    const wire = openPageWire(NOTICE_CASE, directoryURL(directory));
    await wire.on("workspace-changed", () => {});
    wire.deliverNotice({ event: "workspace-changed", workspace: NOTICE_WORKSPACE });
    await wire.finish();
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

// A seed of the workspace holds the project files as their stored text, and refuses a member that is not a stored document.
test("seedWorkspace refuses a member that is not a stored document, and a project file that is not text", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-seed-files-"));
  writeFileSync(join(directory, "seed-files.json"), JSON.stringify({ name: "seed-files", description: "d", replay: true, steps: [] }));
  try {
    const wire = openPageWire("seed-files", directoryURL(directory));
    assert.throws(() => wire.seedWorkspace({ unknown: {} }), /unknown/);
    assert.throws(() => wire.seedWorkspace({ projectFiles: { "$root": { ".soksak/settings.json": { format: 1 } } } }), /projectFiles/);
    wire.seedWorkspace({ projectFiles: { "$root": { ".soksak/settings.json": "{\"format\": 1}" } } });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
