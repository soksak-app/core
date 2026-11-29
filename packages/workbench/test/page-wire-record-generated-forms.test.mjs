// A recording names each identifier that the page issues by a page variable. An identifier can appear in two forms in one case: the
// operation identifier p<identity>.<n> and the bare identity, so each form is named by its own variable, and a re-record replaces the
// variables of the earlier recording (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

const IDENTITY = "11111111-2222-4333-8444-555555555555";
const OTHER = "66666666-7777-4888-8999-aaaaaaaaaaaa";
const IDENTITY_B = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";

function logBatch(identity, cids) {
  return { action: "batch", events: [{ ts_us: 1, mono_ns: 2, start: identity, level: "info", event: "workbench.project.operation", fields: { action: "open", project: "prj-one" }, cids }] };
}

test("a recording names an identifier that appears first as an operation identifier and later as the bare identity, and both replay", async () => {
  const CASE = "generated-forms-record";
  const directory = mkdtempSync(join(tmpdir(), "page-wire-generated-forms-"));
  const file = join(directory, `${CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    process.env.PAGE_WIRE_RECORD = CASE;
    const recording = openPageWire(CASE, dir);
    await recording.call("log", logBatch(OTHER, [`p${IDENTITY}.1`]));
    await recording.call("log", logBatch(IDENTITY, []));
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    const first = written.steps[0].call.payload.events[0];
    const second = written.steps[2].call.payload.events[0];
    assert.equal(written.variables[first.cids[0].slice(1)].example, `p${IDENTITY}.1`, "the operation identifier is named by a variable whose example is the operation identifier");
    assert.equal(written.variables[second.start.slice(1)].example, IDENTITY, "the bare identity is named by a variable whose example is the bare identity");

    delete process.env.PAGE_WIRE_RECORD;
    const replay = openPageWire(CASE, dir);
    await replay.call("log", logBatch(OTHER, [`p${IDENTITY_B}.1`]));
    await replay.call("log", logBatch(IDENTITY_B, []));
    await replay.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a re-record drops the variables of the earlier recording that its steps no longer use", async () => {
  const CASE = "superseded-variable-record";
  const directory = mkdtempSync(join(tmpdir(), "page-wire-superseded-"));
  const file = join(directory, `${CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    // An earlier recording named an identifier in a batch of one event; the re-record sends the batch without that event.
    writeFileSync(file, JSON.stringify({
      name: CASE, description: "an earlier recording", replay: true,
      variables: { "old-id": { type: "string", example: IDENTITY, source: "page" } },
      steps: [{ call: { name: "log", payload: logBatch("$old-id", []) } }, { reply: { result: null } }],
    }, null, 2) + "\n");
    process.env.PAGE_WIRE_RECORD = CASE;
    const recording = openPageWire(CASE, dir);
    await recording.call("log", { action: "batch", events: [] });
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.equal(Object.hasOwn(written.variables ?? {}, "old-id"), false, "the re-record kept a variable that no step uses");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a re-record of a case with the same steps names each identifier by the value of the new run", async () => {
  const CASE = "generated-forms-rerecord";
  const directory = mkdtempSync(join(tmpdir(), "page-wire-generated-rerecord-"));
  const file = join(directory, `${CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    // An earlier recording of the same steps, with the identifiers of an earlier run.
    writeFileSync(file, JSON.stringify({
      name: CASE, description: "an earlier recording", replay: true,
      variables: {
        "generated-1": { type: "string", example: IDENTITY, source: "page" },
        "generated-2": { type: "string", example: `p${IDENTITY}.1`, source: "page" },
      },
      steps: [{ call: { name: "log", payload: logBatch("$generated-1", ["$generated-2"]) } }, { reply: { result: null } }],
    }, null, 2) + "\n");
    process.env.PAGE_WIRE_RECORD = CASE;
    const recording = openPageWire(CASE, dir);
    await recording.call("log", logBatch(OTHER, [`p${OTHER}.2`]));
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    const event = written.steps[0].call.payload.events[0];
    assert.equal(written.variables[event.start.slice(1)].example, OTHER, "the identity names a variable whose example is the identity of an earlier run");
    assert.equal(written.variables[event.cids[0].slice(1)].example, `p${OTHER}.2`, "the operation identifier names a variable whose example is the identifier of an earlier run");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a re-record keeps a page variable name only for the value it names, so a kept step never reads another identifier", async () => {
  const CASE = "generated-forms-kept-name";
  const directory = mkdtempSync(join(tmpdir(), "page-wire-generated-kept-"));
  const file = join(directory, `${CASE}.json`);
  const dir = pathToFileURL(`${directory}/`);
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    // An earlier recording names the identity generated-2 and the operation identifier generated-1.
    writeFileSync(file, JSON.stringify({
      name: CASE, description: "an earlier recording", replay: true,
      variables: {
        "generated-1": { type: "string", example: `p${IDENTITY}.1`, source: "page" },
        "generated-2": { type: "string", example: IDENTITY, source: "page" },
      },
      steps: [{ call: { name: "log", payload: logBatch("$generated-2", ["$generated-1"]) } }, { reply: { result: null } }],
    }, null, 2) + "\n");
    process.env.PAGE_WIRE_RECORD = CASE;
    const recording = openPageWire(CASE, dir);
    // The new run reaches the identity first, so its own naming gives the identity the first name.
    await recording.call("log", logBatch(OTHER, [`p${OTHER}.2`]));
    await recording.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    const event = written.steps[0].call.payload.events[0];
    assert.equal(written.variables[event.start.slice(1)].example, OTHER, "the identity names a variable whose example is another identifier");
    assert.equal(written.variables[event.cids[0].slice(1)].example, `p${OTHER}.2`, "the operation identifier names a variable whose example is another identifier");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
