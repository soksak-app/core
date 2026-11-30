// The mark of the end of the page start (markStart): a replay checks the steps played before the mark against the start member of
// the case, and a recording splits the start from the own steps of the case (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test, { afterEach } from "node:test";
import { closeOpenWires, openPageWire } from "./runtime/page-wire.js";

// A test that fails before it finishes its case leaves the case open; the next recording refuses to start while a case is open.
afterEach(() => closeOpenWires());

const NOTIFICATION = { call: { name: "notificationState", payload: {} } };
const NOTIFICATION_REPLY = { reply: { result: { authorization: "notDetermined", error: null } } };
const SIDECARS = { call: { name: "sidecarsOutdated", payload: {} } };
const SIDECARS_REPLY = { reply: { result: [] } };
const START_STEPS = [NOTIFICATION, NOTIFICATION_REPLY];
const OWN_STEPS = [SIDECARS, SIDECARS_REPLY];

// The JSON text of a value with the keys of each object in sorted order, as docs/spec/cases/page-wire/README.md states it for the hash.
function canonicalJson(value) {
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`;
  if (value !== null && typeof value === "object") return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${canonicalJson(value[key])}`).join(",")}}`;
  return JSON.stringify(value);
}

// The name of the start case that a recording of the case `caseName` writes for the steps: start-<hash>, where hash is the first eight hex
// digits of the SHA-256 of the canonical JSON of the case name, the steps and the variables that the steps use
// (docs/spec/cases/page-wire/README.md, Reader semantics).
function startName(caseName, steps, variables = {}) {
  const stepText = JSON.stringify(steps);
  const used = Object.fromEntries(Object.entries(variables).filter(([variable]) => stepText.includes(`"$${variable}"`)));
  return `start-${createHash("sha256").update(canonicalJson({ case: caseName, steps, variables: used })).digest("hex").slice(0, 8)}`;
}
const START_NAME = startName("record-without-start", START_STEPS);

// Writes a case file of the directory with the members of the case; every case of this file has the replay flag and a description.
function writeCase(directory, name, members) {
  const kase = { name, description: "A case of the page start mark test.", replay: true, ...members };
  writeFileSync(join(directory, `${name}.json`), `${JSON.stringify(kase, null, 2)}\n`);
}

function readCase(directory, name) {
  return JSON.parse(readFileSync(join(directory, `${name}.json`), "utf8"));
}

// Runs the body with PAGE_WIRE_RECORD set to the name (or unset when the name is undefined), and restores the variable afterwards.
async function withRecord(name, body) {
  const saved = process.env.PAGE_WIRE_RECORD;
  if (name === undefined) delete process.env.PAGE_WIRE_RECORD;
  else process.env.PAGE_WIRE_RECORD = name;
  try {
    return await body();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
}

// Plays the steps of a call list of the wire in order: a call step is sent with its payload, and its reply is the result of the call.
async function play(wire, steps) {
  for (const step of steps) {
    if ("call" in step) await wire.call(step.call.name, step.call.payload);
  }
}

test("a replay with a start member and a mark after the start passes", async () => withRecord(undefined, async () => {
    const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
    try {
      writeCase(directory, "start-1", { steps: START_STEPS });
      writeCase(directory, "replay-with-start", { start: "start-1", steps: OWN_STEPS });
      const wire = openPageWire("replay-with-start", pathToFileURL(`${directory}/`));
      await play(wire, START_STEPS);
      wire.markStart();
      await play(wire, OWN_STEPS);
      await wire.finish();
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
}));

test("a replay without a start member refuses the mark", async () => withRecord(undefined, async () => {
    const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
    try {
      writeCase(directory, "replay-without-start", { steps: [...START_STEPS, ...OWN_STEPS] });
      const wire = openPageWire("replay-without-start", pathToFileURL(`${directory}/`));
      await play(wire, [...START_STEPS, ...OWN_STEPS]);
      assert.throws(() => wire.markStart(), { message: "replay-without-start: the test starts the page, so the case names its start case in start" });
      await wire.finish();
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
}));

test("a mark after the own steps refuses the replay with the steps played", async () => withRecord(undefined, async () => {
    const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
    try {
      writeCase(directory, "start-1", { steps: START_STEPS });
      writeCase(directory, "mark-at-wrong-step", { start: "start-1", steps: OWN_STEPS });
      const wire = openPageWire("mark-at-wrong-step", pathToFileURL(`${directory}/`));
      await play(wire, [...START_STEPS, ...OWN_STEPS]);
      assert.throws(() => wire.markStart(), { message: "mark-at-wrong-step: the start ended after 4 steps, and the start case start-1 holds 2" });
      await wire.finish();
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
}));

test("a recording without a start member writes start-<hash> and the own steps after the mark", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
  try {
    writeCase(directory, "record-without-start", { steps: [] });
    await withRecord("record-without-start", async () => {
      const wire = openPageWire("record-without-start", pathToFileURL(`${directory}/`));
      await play(wire, START_STEPS);
      wire.markStart();
      await play(wire, OWN_STEPS);
      await wire.finish();
    });
    const start = readCase(directory, START_NAME);
    assert.deepEqual(start.steps, START_STEPS);
    assert.equal(start.replay, true);
    assert.equal(start.description, "The page start of the tests that compose it, written by PAGE_WIRE_RECORD.");
    const written = readCase(directory, "record-without-start");
    assert.equal(written.start, START_NAME);
    assert.deepEqual(written.steps, [SIDECARS, SIDECARS_REPLY]);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

// A start case belongs to the test that records it, so two recordings with the same start steps write one start case each.
test("two recordings with the same start steps write a start case of each name", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
  try {
    writeCase(directory, "record-first", { steps: [] });
    writeCase(directory, "record-second", { steps: [] });
    for (const name of ["record-first", "record-second"]) {
      await withRecord(name, async () => {
        const wire = openPageWire(name, pathToFileURL(`${directory}/`));
        await play(wire, START_STEPS);
        wire.markStart();
        await play(wire, OWN_STEPS);
        await wire.finish();
      });
    }
    const names = { first: startName("record-first", START_STEPS), second: startName("record-second", START_STEPS) };
    assert.equal(readCase(directory, "record-first").start, names.first);
    assert.equal(readCase(directory, "record-second").start, names.second);
    assert.deepEqual(readdirSync(directory).filter((file) => /^start-[0-9a-f]{8}\.json$/.test(file)).sort(), [`${names.first}.json`, `${names.second}.json`].sort());
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("markStart called twice throws", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
  try {
    writeCase(directory, "start-1", { steps: START_STEPS });
    writeCase(directory, "mark-twice", { start: "start-1", steps: OWN_STEPS });
    const wire = openPageWire("mark-twice", pathToFileURL(`${directory}/`));
    await play(wire, START_STEPS);
    wire.markStart();
    await play(wire, OWN_STEPS);
    assert.throws(() => wire.markStart(), { message: "mark-twice: markStart is called twice" });
    await wire.finish();
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a recording whose mark follows no call writes no start case and no start member", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-start-empty-"));
  try {
    writeCase(directory, "no-start-recorded", { steps: OWN_STEPS });
    await withRecord("no-start-recorded", async () => {
      const wire = openPageWire("no-start-recorded", pathToFileURL(`${directory}/`));
      wire.markStart();
      await play(wire, OWN_STEPS);
      await wire.finish();
    });
    assert.deepEqual(readdirSync(directory).filter((file) => file.startsWith("start-")), [], "the recording wrote a start case with no steps");
    assert.equal("start" in readCase(directory, "no-start-recorded"), false, "the recording named a start case that the mark did not record");
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

// A start case that a recording writes again declares each variable of the earlier start case that its steps keep, such as a host
// variable that the earlier start case declared.
test("a recording that writes a start case again declares the variables of the earlier start case that its steps keep", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-start-mark-"));
  try {
    const PRESENTED = [{ call: { name: "waitPresented" } }, { reply: { result: "$presented-ms" } }];
    writeCase(directory, "start-old", { variables: { "presented-ms": { type: "number", example: 12.5 } }, steps: [...PRESENTED, ...START_STEPS] });
    writeCase(directory, "record-start-variable", { start: "start-old", steps: OWN_STEPS });
    await withRecord("record-start-variable", async () => {
      const wire = openPageWire("record-start-variable", pathToFileURL(`${directory}/`));
      wire.declareReply("waitPresented", { result: "$presented-ms" });
      await wire.call("waitPresented");
      wire.markStart();
      await play(wire, OWN_STEPS);
      await wire.finish();
    });
    const written = readCase(directory, "record-start-variable");
    assert.notEqual(written.start, "start-old");
    const start = readCase(directory, written.start);
    assert.deepEqual(start.steps, PRESENTED);
    assert.deepEqual(start.variables, { "presented-ms": { type: "number", example: 12.5 } });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
