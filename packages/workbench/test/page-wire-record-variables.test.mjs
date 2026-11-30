// A recording keeps each variable that the recorded case declares: a step that the recording reproduces unchanged keeps its variable,
// and a recorded value is written as a literal only where the step differs (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

test("a re-record keeps the host variable of a reply that the recording reproduces unchanged", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-variables-"));
  const file = join(directory, "keep-variables-record.json");
  const initial = {
    name: "keep-variables-record",
    description: "A case of the variable recorder test.",
    replay: true,
    variables: { authorization: { type: "string", example: "notDetermined" } },
    steps: [
      { call: { name: "notificationState", payload: {} } },
      { reply: { result: { authorization: "$authorization", error: null } } },
    ],
  };
  writeFileSync(file, `${JSON.stringify(initial, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-variables-record";
  try {
    const wire = openPageWire("keep-variables-record", pathToFileURL(`${directory}/`));
    const reply = await wire.call("notificationState", {});
    assert.equal(reply.authorization, "notDetermined");
    await wire.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps, initial.steps);
    assert.equal(written.variables.authorization.example, "notDetermined");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a re-record names the menu language that the page chooses as a page variable of type string", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-language-"));
  const file = join(directory, "keep-language-record.json");
  const initial = {
    name: "keep-language-record",
    description: "A case of the menu language recorder test.",
    replay: true,
    steps: [
      { call: { name: "setMenuLanguage", payload: "ko" } },
      { reply: { result: null } },
    ],
  };
  writeFileSync(file, `${JSON.stringify(initial, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-language-record";
  try {
    const wire = openPageWire("keep-language-record", pathToFileURL(`${directory}/`));
    await wire.call("setMenuLanguage", "ko");
    await wire.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps[0], { call: { name: "setMenuLanguage", payload: "$language-1" } });
    assert.deepEqual(written.variables["language-1"], { type: "string", example: "ko", source: "page" });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a re-record does not keep a theme variable of setTheme for a different call that carries an object", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-theme-call-"));
  const file = join(directory, "keep-theme-call-record.json");
  const initial = {
    name: "keep-theme-call-record",
    description: "A case of the theme call recorder test.",
    replay: true,
    variables: { "theme-1": { type: "object", example: { scheme: "dark", tokens: {} }, source: "page" } },
    steps: [
      { call: { name: "setTheme", payload: "$theme-1" } },
      { reply: { result: null } },
      { call: { name: "workspace", payload: { kind: "snapshot" } } },
      { reply: { result: { common: {}, projects: [], open: [] } } },
    ],
  };
  writeFileSync(file, `${JSON.stringify(initial, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-theme-call-record";
  try {
    const wire = openPageWire("keep-theme-call-record", pathToFileURL(`${directory}/`));
    await wire.call("workspace", { kind: "snapshot" });
    await wire.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps[0], { call: { name: "workspace", payload: { kind: "snapshot" } } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("the reader refuses a case that holds a theme variable as the payload of a call other than setTheme", () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-theme-reader-"));
  const file = join(directory, "theme-other-call.json");
  const kase = {
    name: "theme-other-call",
    description: "A case that holds a theme variable on a log call.",
    replay: true,
    variables: { "theme-1": { type: "object", example: { scheme: "dark", tokens: {} }, source: "page" } },
    steps: [
      { call: { name: "log", payload: "$theme-1" } },
      { reply: { result: null } },
    ],
  };
  writeFileSync(file, `${JSON.stringify(kase, null, 2)}\n`);
  try {
    assert.throws(() => openPageWire("theme-other-call", pathToFileURL(`${directory}/`)), /theme-1.*setTheme/);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a recorded call keeps the variables of an old step only when the step names the same call", async () => {
  const { createWire } = await import("@soksak/plugin-api/wire-case");
  const { SHAPE } = await import("./runtime/page-wire.js");
  const kase = {
    name: "keep-same-call-record",
    description: "A case of the same-call recorder test.",
    replay: true,
    variables: { language: { type: "string", example: "ko" } },
    steps: [
      { call: { name: "setMenuLanguage", payload: "$language" } },
      { reply: { result: null } },
    ],
  };
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-same-call-record";
  try {
    const wire = createWire("keep-same-call-record", kase, { ...SHAPE, recordReplies: { projectFolder: { result: null } } });
    wire.match({ name: "projectFolder", payload: "/work/x" });
    assert.deepEqual(wire.keptSteps(kase.steps, 0), [
      { call: { name: "projectFolder", payload: "/work/x" } },
      { reply: { result: null } },
    ]);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a recording names the time that the page sends in a notice as a page variable of type string", async () => {
  const { createWire } = await import("@soksak/plugin-api/wire-case");
  const { SHAPE } = await import("./runtime/page-wire.js");
  const kase = { name: "keep-time-record", description: "A case of the time recorder test.", replay: true, steps: [] };
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-time-record";
  try {
    const wire = createWire("keep-time-record", kase, { ...SHAPE, recordReplies: { noticesPut: { result: null } } });
    const at = "2026-11-28T22:08:15.969+09:00";
    wire.match({ name: "noticesPut", payload: { notices: [{ id: "n1", at }] } });
    assert.deepEqual(wire.recorded[0].call.payload, { notices: [{ id: "n1", at: "$notice-at-1" }] });
    assert.deepEqual(wire.recordedVariables["notice-at-1"], { type: "string", example: at, source: "page" });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a recording writes the started_at number that the page sends as the measured marker", async () => {
  const { createWire } = await import("@soksak/plugin-api/wire-case");
  const { SHAPE } = await import("./runtime/page-wire.js");
  const kase = { name: "keep-measured-record", description: "A case of the measured field recorder test.", replay: true, steps: [] };
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-measured-record";
  try {
    const wire = createWire("keep-measured-record", kase, { ...SHAPE, recordReplies: { noticesPut: { result: null } } });
    wire.match({ name: "noticesPut", payload: { notices: [{ id: "n1", started_at: 1791500000000.5 }] } });
    assert.deepEqual(wire.recorded[0].call.payload, { notices: [{ id: "n1", started_at: "<measured>" }] });
    assert.equal(Object.hasOwn(wire.recordedVariables, "started_at"), false);
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a recording keeps the literal that the case declares at the path of a call, and names only the generated identifier", async () => {
  const { createWire } = await import("@soksak/plugin-api/wire-case");
  const { SHAPE } = await import("./runtime/page-wire.js");
  const kase = {
    name: "keep-literal-record",
    description: "A case of the literal recorder test.",
    replay: true,
    steps: [
      { call: { name: "projectOpen", payload: { id: "prj-spaces", cids: ["$generated-1"] } } },
      { reply: { result: null } },
    ],
    variables: { "generated-1": { type: "string", example: "p00000000-0000-0000-0000-000000000000.1", source: "page" } },
  };
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-literal-record";
  try {
    const wire = createWire("keep-literal-record", kase, { ...SHAPE, recordReplies: { projectOpen: { result: null } } });
    const cid = "p11111111-2222-3333-4444-555555555555.1";
    wire.match({ name: "projectOpen", payload: { id: "prj-spaces", cids: [cid] } });
    assert.deepEqual(wire.recorded[0].call.payload, { id: "prj-spaces", cids: ["$generated-1"] });
    assert.deepEqual(wire.recordedVariables, { "generated-1": { type: "string", example: cid, source: "page" } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a recording keeps the literal that the case declares at the path of a call, and names only the generated identifier", async () => {
  const { createWire } = await import("@soksak/plugin-api/wire-case");
  const { SHAPE } = await import("./runtime/page-wire.js");
  const kase = {
    name: "keep-literal-record",
    description: "A case of the literal recorder test.",
    replay: true,
    steps: [
      { call: { name: "projectOpen", payload: { id: "prj-spaces", cids: ["$generated-1"] } } },
      { reply: { result: null } },
    ],
    variables: { "generated-1": { type: "string", example: "p00000000-0000-0000-0000-000000000000.1", source: "page" } },
  };
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "keep-literal-record";
  try {
    const wire = createWire("keep-literal-record", kase, { ...SHAPE, recordReplies: { projectOpen: { result: null } } });
    const cid = "p11111111-2222-3333-4444-555555555555.1";
    wire.match({ name: "projectOpen", payload: { id: "prj-spaces", cids: [cid] } });
    assert.deepEqual(wire.recorded[0].call.payload, { id: "prj-spaces", cids: ["$generated-1"] });
    assert.deepEqual(wire.recordedVariables, { "generated-1": { type: "string", example: cid, source: "page" } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a recording names the identifier that a call of the run bound in a reply that the test declares by the variable of the case", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-reply-variable-"));
  const file = join(directory, "reply-variable-record.json");
  const initial = {
    name: "reply-variable-record",
    description: "A case of the reply variable recorder test.",
    replay: true,
    variables: { "main-surface": { type: "string", example: "tab-main00", source: "page" } },
    steps: [
      { call: { name: "presentSurfaces", payload: { placements: [{ id: "$main-surface" }] } } },
      { reply: { result: [{ id: "$main-surface" }] } },
    ],
  };
  writeFileSync(file, `${JSON.stringify(initial, null, 2)}\n`);
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "reply-variable-record";
  try {
    const wire = openPageWire("reply-variable-record", pathToFileURL(`${directory}/`));
    // The test declares the reply with the identifier that the page issued in this run.
    wire.declareReply("presentSurfaces", { result: [{ id: "tab-q1w2e3" }] });
    await wire.call("presentSurfaces", { placements: [{ id: "tab-q1w2e3" }] });
    await wire.finish();
    const written = JSON.parse(readFileSync(file, "utf8"));
    assert.deepEqual(written.steps, initial.steps);
    assert.equal(written.variables["main-surface"].example, "tab-q1w2e3");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
