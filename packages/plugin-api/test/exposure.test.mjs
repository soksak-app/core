import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import {
  EXPOSURE_ERRORS, ExposureError, actOn, createExpose, declarationMap, exposureEntries, matchesSchema, pagePackage,
  acceptInstalledPlugins, mergeExposes, replyPayload, validateInstalledPlugins, validateDiagnostics, validateExposes, validateExposureFile,
  validateManifest,
} from "../index.js";

// The caller of a request that core made (docs/spec/exposure.md#the-caller-of-a-command).
const CORE = { kind: "core" };

const exposes = () => ({
  status: [{ name: "probe.lines", description: "Lines.", schema: { type: "array", items: { type: "string" } } }],
  commands: [{
    name: "probe.send", description: "Sends.",
    params: { type: "object", properties: { data: { type: "string" } } }, result: { type: "null" },
  }],
  element: [
    { name: "probe.input", description: "Input." },
    { name: "probe.row", description: "Rows.", many: true },
  ],
});

const page = {
  id: "probe", maker: "soksak", name: "Probe", description: "검사용 플러그인.", mark: "p", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
};

test("exposes with the three kinds are accepted in a manifest and in a core file", () => {
  assert.equal(validateManifest({ ...page, exposes: exposes() }).exposes.element[1].many, true);
  assert.deepEqual(validateExposes("probe", {}), {});
  const shared = exposes();
  shared.element[0].name = "probe.lines";
  assert.equal(validateExposes("probe", shared), shared, "a status and an element entry may share a name");
  const core = { exposes: { status: [{ name: "core.value", description: "Value.", schema: {} }] } };
  assert.equal(validateExposureFile(core), core);
});

// Only a core command declares inert, and only as true (docs/spec/exposure.md#entry-fields).
test("a core command declares inert true, and another value or a plugin command with inert is refused", () => {
  const core = { exposes: { commands: [{ name: "core.probe", description: "Probe.", params: { type: "object" }, result: { type: "null" }, inert: true }] } };
  assert.equal(validateExposureFile(core), core);
  core.exposes.commands[0].inert = false;
  assert.throws(() => validateExposureFile(core), { message: "core exposes core.probe: inert must be true" });
  const marked = exposes();
  marked.commands[0].inert = true;
  assert.throws(() => validateExposes("probe", marked), { message: "probe exposes probe.send: unknown field inert" });
});

// A command has no time limit: it ends by its reply or by the end of its peer (docs/spec/exposure.md, command `timeout`).
// contract: exposure.command.declaration-refuses-a-time-limit
test("a command declaration with timeout is refused by the manifest check, the exposure file check and the diagnostics check", () => {
  for (const timeout of [1, 10000, 600000, 0, "100"]) {
    const timed = exposes();
    timed.commands[0].timeout = timeout;
    const refusal = (where) => ({ message: `${where}: timeout is not a member of a command declaration` });
    assert.throws(() => validateExposes("probe", timed), refusal("probe exposes probe.send"), `exposes accepted timeout ${timeout}`);
    assert.throws(() => validateManifest({ ...page, exposes: timed }), refusal("probe exposes probe.send"),
      `the manifest check accepted timeout ${timeout}`);
    assert.throws(() => validateDiagnostics(page, { module: "ui/diagnostics.js", exposes: timed }), refusal("probe exposes probe.send"),
      `the diagnostics check accepted timeout ${timeout}`);
    const core = { exposes: { commands: [{ name: "core.wait", description: "Waits.", params: { type: "object" }, result: {}, timeout }] } };
    assert.throws(() => validateExposureFile(core), refusal("core exposes core.wait"), `the exposure file check accepted timeout ${timeout}`);
  }
});

test("the plugin API exports no time limit of a command declaration", async () => {
  assert.equal("COMMAND_TIMEOUT_MAX" in await import("../index.js"), false);
});

test("exposes are rejected for each invalid field", () => {
  const cases = [
    [(e) => { e.status[0].name = "other.lines"; }, /must be probe.<name>/],
    [(e) => { e.status[0].name = "probe.Lines"; }, /lowercase/],
    [(e) => { e.status[0].name = "probe."; }, /lowercase/],
    [(e) => { e.status[0].name = "probe.a_b"; }, /lowercase/],
    [(e) => { e.element[0].name = "probe.row"; }, /duplicate element probe.row/],
    [(e) => { e.status[0].description = ""; }, /description is required/],
    [(e) => { delete e.status[0].schema; }, /schema is required/],
    [(e) => { e.status[0].schema.minItems = 1; }, /unknown field minItems/],
    [(e) => { e.status[0].schema.items = { type: "text" }; }, /unknown schema type/],
    [(e) => { e.status[0].schema = { enum: [] }; }, /non-empty array/],
    [(e) => { delete e.commands[0].result; }, /result is required/],
    [(e) => { e.commands[0].params = { type: "string" }; }, /params must be an object schema/],
    [(e) => { e.element[0].many = "yes"; }, /many must be a boolean/],
    [(e) => { e.status[0].timeout = 10; }, /unknown field timeout/],
    [(e) => { e.element[0].schema = {}; }, /unknown field schema/],
    [(e) => { e.events = []; }, /unknown field events/],
    [(e) => { e.element = {}; }, /element must be an array/],
  ];
  for (const [change, message] of cases) {
    const value = exposes();
    change(value);
    assert.throws(() => validateExposes("probe", value), message);
  }
  assert.throws(() => validateExposes("Probe", {}), /invalid owner/);
  assert.throws(() => validateManifest({ id: "probe", maker: "soksak", name: "Probe", description: "검사용 플러그인.", sections: [{ id: "probe.list", name: "List", module: "ui/list.js" }], exposes: exposes() }),
    /section probe.list module is removed/);
  assert.throws(() => validateManifest({ id: "probe", maker: "soksak", name: "Probe", description: "검사용 플러그인.", exposes: exposes() }),
    /exposes require a surface, sections, a service or tab overlays/);
  assert.throws(() => validateExposureFile({ exposes: exposes() }), /must be core.<name>/);
  assert.throws(() => validateExposureFile({ exposes: {}, extra: 1 }), /unknown field extra/);
});

test("a surface drop names a command declared in the manifest's exposes", () => {
  const dropping = { ...page, surface: { ...page.surface, drop: "probe.send" }, exposes: exposes() };
  assert.equal(validateManifest(dropping).surface.drop, "probe.send");
  assert.throws(() => validateManifest({ ...dropping, surface: { ...page.surface, drop: "probe.missing" } }),
    /surface drop must name a command declared in exposes/);
  assert.throws(() => validateManifest({ ...dropping, surface: { ...page.surface, drop: 1 } }),
    /surface drop must name a command declared in exposes/);
  assert.throws(() => validateManifest({ ...page, surface: { ...page.surface, drop: "probe.send" } }),
    /surface drop must name a command declared in exposes/);
});

test("a surface menu lists declared commands with titles", () => {
  const menu = [{ command: "probe.send", title: "보내기" }];
  const listing = { ...page, surface: { ...page.surface, menu }, exposes: exposes() };
  assert.deepEqual(validateManifest(listing).surface.menu, menu);
  const cases = [
    [[], /surface menu must be an array of 1 to 16 items/],
    [Array.from({ length: 17 }, () => menu[0]), /surface menu must be an array of 1 to 16 items/],
    [["probe.send"], /a surface menu item must be an object/],
    [[{ command: "probe.missing", title: "x" }], /surface menu command probe.missing must name a command declared in exposes/],
    [[menu[0], menu[0]], /surface menu command probe.send is repeated/],
    [[{ command: "probe.send", title: "" }], /surface menu title of probe.send must be 1 to 40 characters/],
    [[{ command: "probe.send", title: "x".repeat(41) }], /surface menu title of probe.send must be 1 to 40 characters/],
    [[{ command: "probe.send", title: "x", key: "s" }], /unknown field key/],
  ];
  for (const [items, message] of cases) {
    assert.throws(() => validateManifest({ ...listing, surface: { ...page.surface, menu: items } }), message);
  }
});

test("a schema subset checks type, properties, items, and enum", () => {
  const schema = { type: "object", properties: { n: { type: "integer" }, mode: { enum: ["a", "b"] } } };
  assert.equal(matchesSchema(schema, { n: 1, mode: "a", other: true }), true);
  assert.equal(matchesSchema(schema, { n: 1.5 }), false);
  assert.equal(matchesSchema(schema, { mode: "c" }), false);
  assert.equal(matchesSchema(schema, []), false);
  assert.equal(matchesSchema({ type: ["string", "null"] }, null), true);
  assert.equal(matchesSchema({ items: { type: "number" } }, [1, "2"]), false);
  assert.equal(matchesSchema({}, undefined), true);
});

test("the package of a staged page is read from its path", () => {
  assert.equal(pagePackage("/modules/@scope/plugin-probe/ui/probe.html"), "@scope/plugin-probe");
  assert.equal(pagePackage("/modules/plugin-probe/probe.html"), "plugin-probe");
  assert.equal(pagePackage("/overlay.html"), null);
});

/** Imitates one element without jsdom. The event constructors are read from the document of the element. */
function element(rect = { left: 1, top: 2, width: 3, height: 4 }, { zoom = "1", parent = null, root = {} } = {}) {
  class Event { constructor(type, init) { this.type = type; this.init = init; } }
  class KeyboardEvent extends Event {}
  class MouseEvent extends Event {}
  const events = [];
  return {
    events,
    clicks: 0,
    value: "",
    dataset: {},
    isConnected: true,
    tagName: "DIV",
    getAttribute: () => null,
    hasAttribute: () => false,
    matches: () => false,
    // getComputedStyle reports the specified zoom of each element; the parent chain and the root node form the flat tree.
    ownerDocument: { defaultView: { Event, KeyboardEvent, MouseEvent, getComputedStyle: (node) => ({ zoom: node.specifiedZoom }) } },
    specifiedZoom: zoom,
    parentElement: parent,
    assignedSlot: null,
    getRootNode: () => root,
    getBoundingClientRect: () => rect,
    click() { this.clicks++; },
    dispatchEvent(event) { events.push(event); return true; },
  };
}

test("registered entries answer requests and reject undeclared or unregistered names", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  assert.throws(() => entries.status("probe.other", () => 1, () => {}), /not declared/);
  assert.throws(() => entries.command("probe.lines", () => {}), /command probe.lines is not declared/);
  const code = async (work) => (await replyPayload(work)).error?.code;
  assert.equal(await code(() => entries.answer("status.get", { name: "probe.lines" })), EXPOSURE_ERRORS.unregistered);
  assert.equal(await code(() => entries.answer("status.get", { name: "probe.none" })), EXPOSURE_ERRORS.unknownName);
  assert.equal(await code(() => entries.answer("command.run", { name: "probe.lines" })), EXPOSURE_ERRORS.unknownName);
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.input" })), EXPOSURE_ERRORS.unregistered);
  assert.equal(await code(() => entries.answer("element.move", { name: "probe.input" })), EXPOSURE_ERRORS.unknownMethod);
  assert.equal(await code(() => entries.answer("status.get", {})), EXPOSURE_ERRORS.invalidParams);

  const sent = [];
  entries.command("probe.send", ({ data }) => {
    if (data === "fail") throw new Error("refused");
    sent.push(data);
  });
  assert.deepEqual(await replyPayload(() => entries.answer("command.run", { name: "probe.send", params: { data: "x" }, caller: CORE })),
    { result: null });
  // command.run always carries params. It is not converted into empty parameters and run.
  assert.equal(await code(() => entries.answer("command.run", { name: "probe.send" })), EXPOSURE_ERRORS.invalidParams);
  assert.deepEqual(sent, ["x"]);
  assert.equal(await code(() => entries.answer("command.run", { name: "probe.send", params: { data: 1 } })),
    EXPOSURE_ERRORS.invalidParams);
  assert.deepEqual(await replyPayload(() => entries.answer("command.run", { name: "probe.send", params: { data: "fail" }, caller: CORE })),
    { error: { code: EXPOSURE_ERRORS.failed, message: "refused" } });
  assert.deepEqual(sent, ["x"]);
  assert.throws(() => entries.command("probe.send", () => {}), /already registered/);
});

test("an element entry resolves one element, or one of many by index, and acts on it", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const input = element();
  const rows = [element({ left: 0, top: 0, width: 1, height: 1 }), element({ left: 0, top: 5, width: 1, height: 1 })];
  entries.element("probe.input", () => [input]);
  assert.throws(() => entries.element("probe.input", () => [input]), /already registered/);
  entries.element("probe.row", () => [rows[0]]);
  entries.element("probe.row", () => [rows[1]]);
  assert.equal(entries.registered("element", "probe.row"), true);
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.input" }),
    { x: 1, y: 2, width: 3, height: 4, zoom: 1, role: null });
  assert.equal((await entries.answer("element.rect", { name: "probe.row", index: 1 })).y, 5);
  await assert.rejects(entries.answer("element.rect", { name: "probe.row", index: 2 }), /no element at index 2/);

  await entries.answer("element.act", { name: "probe.input", action: "click" });
  assert.equal(input.clicks, 1);
  await entries.answer("element.act", { name: "probe.input", action: "input", value: "typed" });
  assert.equal(input.value, "typed");
  assert.deepEqual(input.events.map((e) => [e.type, e.init.bubbles]), [["input", true], ["change", true]]);
  await entries.answer("element.act", { name: "probe.input", action: "dispatch", event: { type: "keydown", key: "Enter" } });
  const key = input.events.at(-1);
  assert.equal(key.constructor.name, "KeyboardEvent");
  assert.equal(key.init.key, "Enter");
  assert.equal(actOn(input, { action: "dispatch", event: { type: "mousedown", bubbles: false } }), null);
  assert.equal(input.events.at(-1).constructor.name, "MouseEvent");
  assert.equal(input.events.at(-1).init.bubbles, false);
  assert.throws(() => actOn(input, { action: "hover" }), /unknown action/);
  input.isConnected = false;
  assert.equal(entries.registered("element", "probe.input"), false, "a removed element is no longer registered");
});

test("a status read receives the surface of its request when it names one", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const reads = [];
  entries.status("probe.lines", (surface) => { reads.push(surface); return ["a"]; }, (fn) => () => {});
  assert.deepEqual(await entries.answer("status.get", { name: "probe.lines", surface: "tab-aaaaaa" }), ["a"]);
  assert.deepEqual(await entries.answer("status.get", { name: "probe.lines" }), ["a"]);
  await entries.answer("status.watch", { name: "probe.lines", surface: "tab-bbbbbb" }, () => {});
  assert.deepEqual(reads, ["tab-aaaaaa", undefined, "tab-bbbbbb"]);
});

test("a watched status sends its current value and each change with its version and ends with unwatch", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  let value = ["a"];
  let emit = null;
  let stopped = 0;
  entries.status("probe.lines", () => value, (fn) => { emit = fn; return () => { stopped++; }; });
  const changes = [];
  const changed = (name, v, version) => changes.push([name, v, version]);
  assert.deepEqual(await entries.answer("status.get", { name: "probe.lines" }), ["a"]);
  assert.equal(await entries.answer("status.watch", { name: "probe.lines" }, changed), null);
  assert.deepEqual(changes.splice(0), [["probe.lines", ["a"], 1]], "a watch sends the current value");
  assert.equal(await entries.answer("status.watch", { name: "probe.lines" }, changed), null, "a second watch is the same watch");
  assert.deepEqual(changes.splice(0), [["probe.lines", ["a"], 1]], "a second watch sends the current value again with its version");
  emit(["a"]);
  value = ["a", "b"];
  emit(value);
  assert.deepEqual(changes.splice(0), [["probe.lines", ["a", "b"], 2]], "only a different value is sent, with the next version");
  assert.equal((await replyPayload(() => entries.answer("status.next", { name: "probe.lines", version: 2 }))).error?.code,
    EXPOSURE_ERRORS.unknownMethod, "status.next is not a method");
  await entries.answer("status.unwatch", { name: "probe.lines" });
  assert.equal(stopped, 1);
  emit(["c"]);
  assert.deepEqual(changes, [], "an unwatched status sends nothing");
});

// The first status.watch answers when its first read ended, and a watch while that read runs answers with the same outcome; a failed
// read ends the watch in that turn, so the next watch reads again and sends its value (docs/spec/exposure.md#relay).
test("a status watch answers at the end of its first read, and a failed read ends the watch", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const reads = [];
  let stopped = 0;
  entries.status("probe.lines", () => new Promise((resolve, reject) => reads.push({ resolve, reject })),
    () => () => { stopped++; });
  const changes = [];
  const changed = (name, v, version) => changes.push([name, v, version]);
  const answers = [];
  const watch = () => replyPayload(() => entries.answer("status.watch", { name: "probe.lines" }, changed))
    .then((payload) => { answers.push(payload); return payload; });
  const first = watch();
  const joined = watch();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(answers, [], "a watch answered before its first read ended");
  assert.equal(reads.length, 1, "a watch during the first read read again");
  reads.shift().reject(new Error("the document is gone"));
  const refusal = { error: { code: EXPOSURE_ERRORS.failed, message: "the document is gone" } };
  assert.deepEqual(await first, refusal);
  assert.deepEqual(await joined, refusal, "a watch during the read did not get the outcome of that read");
  assert.equal(stopped, 1, "the failed read did not end the watch");
  const again = watch();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(reads.length, 1, "the watch after the failure did not read again");
  reads.shift().resolve(["a"]);
  assert.deepEqual(await again, { result: null });
  assert.deepEqual(changes, [["probe.lines", ["a"], 1]]);
});

test("a surface page registers declared names once through its port and answers forwarded requests", async () => {
  const registered = [];
  const replies = [];
  let request = null;
  const port = {

    caller: { kind: "surface", surface: "probe-surface" },
    register: async (kind, name) => { registered.push([kind, name]); },
    onRequest: async (fn) => { request = fn; },
    reply: (id, payload) => { replies.push([id, payload]); },
    changed: async (name) => { throw new Error(`unexpected change of ${name}`); },
    report: async (message) => { throw new Error(`unexpected report: ${message}`); },
  };
  let loads = 0;
  const declared = exposes();
  declared.element[0].name = "probe.lines";
  const expose = createExpose(port, async () => { loads++; return declared; });
  await expose.command("probe.send", ({ data }) => data.length);
  const rows = [element(), element()];
  await expose.element("probe.row", rows[0]);
  await expose.element("probe.row", rows[1]);
  await assert.rejects(expose.status("probe.unknown", () => 1, () => {}), /not declared/);
  await expose.status("probe.lines", () => [], () => () => {});
  await expose.element("probe.lines", element());
  assert.equal(loads, 1);
  assert.deepEqual(registered, [["command", "probe.send"], ["element", "probe.row"], ["status", "probe.lines"], ["element", "probe.lines"]],
    "the same name registers once per kind");
  assert.equal(rows[1].dataset.expose, "probe.row");

  request({ id: 7, method: "command.run", params: { name: "probe.send", params: { data: "abc" }, caller: CORE } });
  request({ id: 8, method: "element.rect", params: { name: "probe.row", index: 1 } });
  request({ id: 9, method: "status.get", params: { name: "probe.missing" } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(replies.sort((a, b) => a[0] - b[0]), [
    [7, { result: 3 }],
    [8, { result: { x: 1, y: 2, width: 3, height: 4, zoom: 1, role: null } }],
    [9, { error: { code: EXPOSURE_ERRORS.unknownName, message: "unknown status probe.missing" } }],
  ]);
});

test("an element entry of many elements takes a provider of the current elements, which each request reads again", async () => {
  const registered = [];
  const replies = [];
  let request = null;
  const port = {

    caller: { kind: "surface", surface: "probe-surface" },
    register: async (kind, name) => { registered.push([kind, name]); },
    onRequest: async (fn) => { request = fn; },
    reply: (id, payload) => { replies.push([id, payload]); },
    changed: async (name) => { throw new Error(`unexpected change of ${name}`); },
    report: async (message) => { throw new Error(`unexpected report: ${message}`); },
  };
  const expose = createExpose(port, async () => exposes());
  // A list that draws only its visible rows replaces its row elements; the provider returns the rows drawn now.
  let rows = [element({ left: 0, top: 0, width: 10, height: 10 }), element({ left: 0, top: 10, width: 10, height: 10 })];
  await expose.element("probe.row", () => rows);
  assert.deepEqual(registered, [["element", "probe.row"]]);
  request({ id: 1, method: "element.rect", params: { name: "probe.row", index: 1 } });
  await new Promise((resolve) => setImmediate(resolve));
  rows = [element({ left: 0, top: 40, width: 10, height: 10 })];
  request({ id: 2, method: "element.rect", params: { name: "probe.row", index: 0 } });
  request({ id: 3, method: "element.rect", params: { name: "probe.row", index: 1 } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(replies.sort((x, y) => x[0] - y[0]), [
    [1, { result: { x: 0, y: 10, width: 10, height: 10, zoom: 1, role: null } }],
    [2, { result: { x: 0, y: 40, width: 10, height: 10, zoom: 1, role: null } }],
    [3, { error: { code: EXPOSURE_ERRORS.unregistered, message: "element probe.row has no element at index 1" } }],
  ], "a request reads the rows that the provider returns at that request, so a replaced row is not kept");
  await assert.rejects(expose.element("probe.row", 5), /element probe.row takes an element or a function that returns the current elements/);
});

// element.rect names the role by the rule of the audit, from the role attribute, from the tag, and null without either.
test("element.rect reports the ARIA role of the element", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const named = element();
  named.getAttribute = (attribute) => attribute === "role" ? "tab selected" : null;
  const button = element();
  button.tagName = "BUTTON";
  const plain = element();
  const grouping = element();
  grouping.getAttribute = (attribute) => attribute === "role" ? "group" : null;
  const list = element();
  list.tagName = "UL";
  entries.element("probe.input", () => [named]);
  entries.element("probe.row", () => [button, plain, grouping, list]);
  assert.equal((await entries.answer("element.rect", { name: "probe.input" })).role, "tab");
  assert.equal((await entries.answer("element.rect", { name: "probe.row", index: 0 })).role, "button");
  assert.equal((await entries.answer("element.rect", { name: "probe.row", index: 1 })).role, null);
  assert.equal((await entries.answer("element.rect", { name: "probe.row", index: 2 })).role, null);
  assert.equal((await entries.answer("element.rect", { name: "probe.row", index: 3 })).role, "list");
});

// element.rect reports the effective CSS zoom of the element from the computed zoom of the element and of its flat-tree ancestors,
// which every engine reports, so a reply is read the same way on an engine without currentCSSZoom.
test("element.rect reports the effective CSS zoom from the computed zoom of the element and its flat-tree ancestors", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const root = element(undefined, { zoom: "1" });
  const strip = element(undefined, { zoom: "1.5", parent: root });
  const tab = element({ left: 1, top: 2, width: 61, height: 26 }, { parent: strip });
  const host = element(undefined, { zoom: "2", parent: strip });
  const content = element({ left: 4, top: 5, width: 6, height: 7 }, { root: { host } });
  entries.element("probe.input", () => [tab]);
  entries.element("probe.row", () => [content]);
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.input" }), { x: 1, y: 2, width: 61, height: 26, zoom: 1.5, role: null });
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.row" }), { x: 4, y: 5, width: 6, height: 7, zoom: 3, role: null });
});

test("a rejected stale exposure reply is reported instead of becoming an unhandled promise", async () => {
  const reports = [];
  let request;
  const port = {

    caller: { kind: "surface", surface: "probe-surface" },
    register: async () => {},
    onRequest: async (fn) => { request = fn; },
    reply: async () => { throw new Error("exposure reply 11928 has no matching request"); },
    changed: async (name) => { throw new Error(`unexpected change of ${name}`); },
    report: async (message) => { reports.push(message); },
  };
  const expose = createExpose(port, async () => exposes());
  await expose.command("probe.send", ({ data }) => data.length);
  request({ id: 11928, method: "command.run", params: { name: "probe.send", params: { data: "abc" }, caller: CORE } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(reports, ["exposure reply 11928: exposure reply 11928 has no matching request"]);
});

test("a port without report is refused when the exposure is created, because a failed reply needs a place to be reported", () => {
  const port = { register: async () => {}, onRequest: async () => {}, reply: async () => {} };
  assert.throws(() => createExpose(port, async () => exposes()), /createExpose requires the port report function/);
});

test("a press of a document without a port caller and without surface start values is refused, because a press runs a command for a caller, and the exposure of that document still serves its statuses", async () => {
  const port = { register: async () => {}, onRequest: async () => {}, reply: async () => {}, report: async () => {}, changed: async () => {} };
  assert.throws(() => createExpose({ ...port, caller: { kind: "surface" } }, async () => exposes()), /createExpose port caller is not a command caller/);
  const expose = createExpose(port, async () => exposes());
  let ran = false;
  await expose.command("probe.send", () => { ran = true; });
  await assert.rejects(expose.run("probe.send", { data: "abc" }), /a press needs the port caller or the start values of a surface document/);
  assert.equal(ran, false);
});

test("a port without changed is refused when the exposure is created, because a watched value has no other way out", () => {
  const port = { register: async () => {}, onRequest: async () => {}, reply: async () => {}, report: async () => {} };
  assert.throws(() => createExpose(port, async () => exposes()), /createExpose requires the port changed function/);
});

test("a forwarded status watch sends the values through the port changed", async () => {
  const changes = [];
  let request = null;
  let emit = null;
  const port = {

    caller: { kind: "surface", surface: "probe-surface" },
    register: async () => {},
    onRequest: async (fn) => { request = fn; },
    reply: async () => {},
    changed: async (name, value, version) => { changes.push([name, value, version]); },
    report: async (message) => { throw new Error(`unexpected report: ${message}`); },
  };
  const expose = createExpose(port, async () => exposes());
  await expose.status("probe.lines", () => ["a"], (fn) => { emit = fn; return () => {}; });
  request({ id: 1, method: "status.watch", params: { name: "probe.lines" } });
  await new Promise((resolve) => setImmediate(resolve));
  emit(["a", "b"]);
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(changes, [["probe.lines", ["a"], 1], ["probe.lines", ["a", "b"], 2]]);
});

test("a report that fails is given with both errors to reportError, which dispatches the page error event", async (t) => {
  let request;
  const port = {

    caller: { kind: "surface", surface: "probe-surface" },
    register: async () => {},
    onRequest: async (fn) => { request = fn; },
    reply: async () => { throw new Error("the host refused the reply"); },
    changed: async (name) => { throw new Error(`unexpected change of ${name}`); },
    report: async () => { throw new Error("the report channel is closed"); },
  };
  const reported = [];
  // Node has no reportError; the page has it, and the test stands in for it.
  globalThis.reportError = (error) => { reported.push(error); };
  t.after(() => { delete globalThis.reportError; });
  const expose = createExpose(port, async () => exposes());
  await expose.command("probe.send", ({ data }) => data.length);
  request({ id: 31, method: "command.run", params: { name: "probe.send", params: { data: "abc" }, caller: CORE } });
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(reported.length, 1, "the failed report reaches the page error path once");
  assert.match(String(reported[0]?.message), /exposure reply 31: the host refused the reply; report failed: the report channel is closed/);
});

test("diagnostic declarations extend a plugin with a surface, sections, a service or tab overlays once and are rejected otherwise", () => {
  const manifest = { ...page, exposes: exposes() };
  const inject = {
    name: "probe.inject", description: "Injects.", params: { type: "object", properties: {} }, result: { type: "null" },
  };
  const diagnostics = { module: "ui/probe-diagnostics.js", exposes: { commands: [inject] } };
  assert.equal(validateDiagnostics(manifest, diagnostics), diagnostics);
  assert.deepEqual(mergeExposes(manifest.exposes, diagnostics.exposes).commands.map((entry) => entry.name),
    ["probe.send", "probe.inject"]);
  assert.throws(() => validateDiagnostics(manifest, { ...diagnostics, exposes: { commands: [manifest.exposes.commands[0]] } }),
    /command probe\.send is declared twice/);
  const section = { id: "probe.list", name: "List", composition: { kind: "view", page: "ui/list.html" }, height: "fill" };
  assert.equal(validateDiagnostics({ id: "probe", maker: "soksak", name: "Probe", description: "검사용 플러그인.", sections: [section] }, diagnostics), diagnostics);
  // A service is a view of the plugin, so a plugin whose only view is its service reads its diagnostic declaration from its start values.
  assert.equal(validateDiagnostics({ id: "probe", maker: "soksak", name: "Probe", description: "검사용 플러그인.", service: { page: "ui/service.html" } }, diagnostics), diagnostics);
  assert.throws(() => validateDiagnostics({ id: "probe", maker: "soksak", name: "Probe", description: "검사용 플러그인.", contributes: {} }, diagnostics),
    { message: "plugin probe diagnostics.json: diagnostics require a surface, sections, a service or tab overlays" });
  assert.throws(() => validateDiagnostics(manifest, { ...diagnostics, module: "../probe.js" }), /module must be a JavaScript path/);
  assert.throws(() => validateDiagnostics(manifest, { ...diagnostics, extra: true }), /extra/);
  assert.throws(() => validateDiagnostics(manifest, { module: "ui/probe-diagnostics.js", exposes: { commands: [{ ...inject, name: "other.inject" }] } }),
    /must be probe\.<name>/);

});

test("accepting the installed plugin document leaves out each refused plugin with its error and its id and keeps the others", () => {
  const alpha = { id: "alpha", package: "plugin-alpha", version: "1.0.0", folder: "/installed/plugin", manifest: { id: "alpha", maker: "soksak", name: "Alpha", description: "검사용.", exposes: { status: [{ name: "alpha.list", description: "검사용.", schema: { type: "object" } }] }, sections: [{ id: "alpha.list", name: "List", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }] } };
  const unnamed = { id: "beta", package: "plugin-beta", version: "0.0.1", folder: "/installed/plugin", manifest: { id: "beta", description: "이름이 없는 manifest." } };
  const badPackage = { ...alpha, id: "gamma", package: "Bad", manifest: { ...alpha.manifest, id: "gamma" } };
  const noId = { ...alpha, id: 7 };
  const { plugins, errors } = acceptInstalledPlugins({ plugins: [unnamed, alpha, badPackage, noId] });
  assert.deepEqual(plugins, [alpha]);
  // Each refusal names its plugin, so the page shows it as a notice of that plugin; an entry without a text id names none.
  assert.deepEqual(errors.map(({ plugin }) => plugin), ["beta", "gamma", null]);
  assert.match(errors[0].text, /^installed plugin beta 0\.0\.1 \(plugin-beta\): /);
  assert.match(errors[1].text, /plugin gamma package must be a package\.json name/);
  assert.deepEqual(acceptInstalledPlugins({ error: "plugins/installed.json: format must be 3" }),
    { plugins: [], errors: [{ plugin: null, text: "installed plugins: plugins/installed.json: format must be 3" }] });
  // A document of another form and two accepted plugins with one id are errors of the document.
  assert.throws(() => acceptInstalledPlugins([]), /expected an object/);
  assert.throws(() => acceptInstalledPlugins({ plugins: [alpha, alpha] }), /plugin alpha appears twice/);
});

test("the installed plugin document lists plugins with their manifests and diagnostics and reports the host's error", () => {
  const plugins = [
    { id: "alpha", package: "plugin-alpha", version: "1.0.0", folder: "/installed/plugin", manifest: { id: "alpha", maker: "soksak", name: "Alpha", description: "검사용.", exposes: { status: [{ name: "alpha.list", description: "검사용.", schema: { type: "object" } }] }, sections: [{ id: "alpha.list", name: "List", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }] } },
    { id: "probe", package: "@fixture/probe", version: "0.1.0", folder: "/installed/plugin", manifest: { id: "probe", maker: "soksak", name: "Probe", description: "검사용.", exposes: { status: [{ name: "probe.list", description: "검사용.", schema: { type: "object" } }] }, sections: [{ id: "probe.list", name: "List", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }] },
      diagnostics: { module: "ui/d.js", exposes: {} } },
  ];
  assert.equal(validateInstalledPlugins({ plugins }), plugins);
  assert.deepEqual(validateInstalledPlugins({ plugins: [] }), []);
  assert.throws(() => validateInstalledPlugins({ error: "plugins/installed.json: format must be 2" }),
    /^Error: installed plugins: plugins\/installed.json: format must be 2$/);
  assert.throws(() => validateInstalledPlugins({ plugins: [plugins[0], plugins[0]] }), /plugin alpha appears twice/);
  assert.throws(() => validateInstalledPlugins({ plugins: [{ ...plugins[0], package: "Bad" }] }), /package must be a package\.json name/);
  assert.throws(() => validateInstalledPlugins({ plugins: [{ ...plugins[0], extra: 1 }] }), /unknown field extra/);
  assert.throws(() => validateInstalledPlugins({ plugins: [{ ...plugins[1], diagnostics: [] }] }), /diagnostics must be an object/);
  assert.throws(() => validateInstalledPlugins([]), /expected an object/);
  const { manifest: _, ...unlisted } = plugins[0];
  assert.throws(() => validateInstalledPlugins({ plugins: [unlisted] }), /plugin alpha manifest is required/);
  assert.throws(() => validateInstalledPlugins({ plugins: [{ ...plugins[0], manifest: { ...plugins[0].manifest, id: "beta" } }] }),
    /plugin alpha has a plugin.json with id beta/);
  assert.throws(() => validateInstalledPlugins({ plugins: [{ ...plugins[0], manifest: { id: "alpha" } }] }), /name/);
});

// The sidecar facts of an installed plugin are the message form of each sidecar dependency (docs/spec/sidecars.md#messages).
test("the installed plugin document validates the sidecar facts of each sidecar dependency", () => {
  const manifest = { id: "probe", maker: "soksak", name: "Probe", description: "검사용.", mark: "p", icon: "<path/>", surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
    dependencies: { "@fixture/sidecar-probe": "^0.1.0" } };
  const facts = { message: { form: "json-object", operationField: "operation" } };
  const plugin = { id: "probe", package: "@fixture/probe", version: "0.1.0", folder: "/installed/plugin", manifest };
  const withSidecars = (sidecars) => ({ plugins: [{ ...plugin, sidecars }] });
  assert.deepEqual(validateInstalledPlugins({ plugins: [plugin] }), [plugin]);
  assert.deepEqual(validateInstalledPlugins(withSidecars({ "@fixture/sidecar-probe": facts })), withSidecars({ "@fixture/sidecar-probe": facts }).plugins);
  assert.deepEqual(validateInstalledPlugins(withSidecars({ "@fixture/sidecar-probe": {} })).length, 1, "a sidecar with no declared facts is valid");
  assert.throws(() => validateInstalledPlugins(withSidecars([])), /sidecars must map sidecars to facts/);
  assert.throws(() => validateInstalledPlugins(withSidecars({ "@fixture/other": facts })), /sidecars @fixture\/other is not a dependency/);
  assert.throws(() => validateInstalledPlugins(withSidecars({ "@fixture/sidecar-probe": { executable: "build/worker" } })), /unknown field executable/);
  assert.throws(() => validateInstalledPlugins(withSidecars({ "@fixture/sidecar-probe": { message: { form: "text", operationField: "operation" } } })),
    /message form must be json-object/);
  assert.throws(() => validateInstalledPlugins(withSidecars({ "@fixture/sidecar-probe": { message: { form: "json-object", operationField: "" } } })),
    /message operationField must be a field name/);
  assert.throws(() => validateInstalledPlugins(withSidecars({ "@fixture/sidecar-probe": { hostReadOperations: ["list"] } })),
    /unknown field hostReadOperations/);
});

test("a rejected installed manifest names the plugin, its version and package", () => {
  const plugin = { id: "alpha", package: "plugin-alpha", version: "0.0.3", folder: "/installed/plugin",
    manifest: { id: "alpha", maker: "soksak", name: "Alpha", description: "검사용.", sidecars: ["@fixture/sidecar"] } };
  assert.throws(() => validateInstalledPlugins({ plugins: [plugin] }),
    /^Error: installed plugin alpha 0\.0\.3 \(plugin-alpha\): plugin\.json: unknown field sidecars$/);
});

// The address form of an element request (docs/spec/exposure.md, requests): an entry that resolves addresses answers the address through its resolver.
test("an element request gives an index or an address, never both, and an address resolves through the entry's resolver", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const input = element();
  const found = element({ left: 9, top: 9, width: 1, height: 1 });
  const seen = [];
  entries.element("probe.input", () => [input]);
  const code = async (work) => (await replyPayload(work)).error?.code;
  // index and address together are refused.
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.input", index: 0, address: {} })), EXPOSURE_ERRORS.invalidParams);
  // An entry without a resolver takes no address.
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.input", address: {} })), EXPOSURE_ERRORS.invalidParams);
  entries.element("probe.row", () => [element()], (address, elements) => {
    seen.push({ address, count: elements.length });
    if (address.key === "none") throw new ExposureError(1009, "no control matches");
    return found;
  });
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.row", address: { key: "go" } }),
    { x: 9, y: 9, width: 1, height: 1, zoom: 1, role: null });
  assert.deepEqual(seen, [{ address: { key: "go" }, count: 1 }], "the resolver did not receive the address and the elements");
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.row", address: { key: "none" } })), 1009);
});

test("a command run hands the cids of its cause, the surface it names and its caller to the handler as its context, and refuses a list a line cannot hold", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const contexts = [];
  const core = { kind: "core" };
  const tab = { kind: "surface", surface: "tab-bbbbbb" };
  entries.command("probe.send", (params, context) => { contexts.push(context); return null; });
  await replyPayload(() => entries.answer("command.run", { name: "probe.send", params: { data: "x" }, cids: ["p1700000000000.7"], caller: core }));
  await replyPayload(() => entries.answer("command.run", { name: "probe.send", params: { data: "y" }, caller: { kind: "outside" } }));
  await replyPayload(() => entries.answer("command.run", { name: "probe.send", params: { data: "w" }, surface: "tab-aaaaaa", caller: tab }));
  assert.deepEqual(contexts, [
    { cids: ["p1700000000000.7"], caller: core },
    { cids: undefined, caller: { kind: "outside" } },
    { cids: undefined, surface: "tab-aaaaaa", caller: tab },
  ]);
  const code = async (work) => (await replyPayload(work)).error?.code;
  assert.equal(await code(() => entries.answer("command.run", { name: "probe.send", params: { data: "z" }, cids: ["p1.7\"x"], caller: core })),
    EXPOSURE_ERRORS.invalidParams);
  assert.equal(contexts.length, 3, "a refused list reaches no handler");
});

test("a command run without a valid caller is refused with its text and reaches no handler", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  let runs = 0;
  entries.command("probe.send", () => { runs += 1; return null; });
  for (const caller of [undefined, null, "core", { kind: "surface" }, { kind: "surface", surface: "" }, { kind: "core", surface: "tab-a" }, { kind: "tab", surface: "tab-a" }]) {
    const reply = await replyPayload(() => entries.answer("command.run", { name: "probe.send", params: { data: "x" }, ...(caller === undefined ? {} : { caller }) }));
    assert.deepEqual(reply.error, { code: EXPOSURE_ERRORS.invalidParams, message: "command.run for probe.send requires a caller" }, JSON.stringify(caller));
  }
  assert.equal(runs, 0);
});

test("an element request refuses an index that is not a non-negative integer instead of reading it as the first element", async () => {
  const entries = exposureEntries(declarationMap(exposes()));
  const input = element();
  entries.element("probe.input", () => [input]);
  const code = async (work) => (await replyPayload(work)).error?.code;
  // null is a value of the wrong type. It is refused with -32602 for element.rect and element.act alike.
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.input", index: null })), EXPOSURE_ERRORS.invalidParams);
  assert.equal(await code(() => entries.answer("element.act", { name: "probe.input", index: null, action: "click" })), EXPOSURE_ERRORS.invalidParams);
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.input", index: "0" })), EXPOSURE_ERRORS.invalidParams);
  assert.equal(await code(() => entries.answer("element.rect", { name: "probe.input", index: -1 })), EXPOSURE_ERRORS.invalidParams);
  assert.equal(input.clicks ?? 0, 0, "a refused element.act does not reach the element");
});

test("an undefined status value or command result is refused with an error that names it, and null is the no-value", async () => {
  const declared = { ...exposes(), commands: [...exposes().commands, {
    name: "probe.value", description: "Returns a value.", params: { type: "object" }, result: { type: "string" },
  }] };
  const entries = exposureEntries(declarationMap(declared));
  entries.status("probe.lines", () => undefined, () => () => {});
  entries.command("probe.value", () => undefined);
  const failure = async (method, params) => replyPayload(() => entries.answer(method, params));
  const status = await failure("status.get", { name: "probe.lines" });
  assert.equal(status.error?.code, EXPOSURE_ERRORS.failed, JSON.stringify(status));
  assert.match(status.error.message, /status probe\.lines value is undefined/);
  const command = await failure("command.run", { name: "probe.value", params: {}, caller: CORE });
  assert.equal(command.error?.code, EXPOSURE_ERRORS.failed, JSON.stringify(command));
  assert.match(command.error.message, /command probe\.value result is undefined/);
  const nullResult = exposureEntries(declarationMap(exposes()));
  nullResult.command("probe.send", () => null);
  assert.deepEqual(await replyPayload(() => nullResult.answer("command.run", { name: "probe.send", params: {}, caller: CORE })), { result: null });
});

test("the owner of a document can place an element that the document does not lay out", async () => {
  const placed = element();
  const own = element({ left: 5, top: 6, width: 7, height: 8 });
  const entries = exposureEntries(declarationMap(exposes()), { place: (target) => target === placed ? { x: 10, y: 20, width: 30, height: 40, document: { x: 100, y: 200 } } : null });
  entries.element("probe.row", () => [placed, own]);
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.row", index: 0 }), { x: 10, y: 20, width: 30, height: 40, zoom: 1, role: null, document: { x: 100, y: 200 } });
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.row", index: 1 }), { x: 5, y: 6, width: 7, height: 8, zoom: 1, role: null });
});

// An open dialog makes the elements outside it inert (docs/spec/exposure.md): the layout stays, an action is refused.
test("an inert element answers its rectangle and refuses every action", async () => {
  const input = element();
  const other = element();
  const entries = exposureEntries(declarationMap(exposes()), { inert: (found) => found === input });
  entries.element("probe.input", () => [input]);
  entries.element("probe.row", () => [input, other], (address, elements) => elements[address.at]);
  assert.deepEqual(await entries.answer("element.rect", { name: "probe.input" }), { x: 1, y: 2, width: 3, height: 4, zoom: 1, role: null });
  const refusal = { code: EXPOSURE_ERRORS.inert, message: "element probe.input is behind the open dialog and takes no action" };
  for (const request of [{ action: "click" }, { action: "input", value: "typed" }, { action: "dispatch", event: { type: "keydown" } }]) {
    await assert.rejects(entries.answer("element.act", { name: "probe.input", ...request }), refusal);
  }
  assert.deepEqual([input.clicks, input.value, input.events], [0, "", []]);
  await assert.rejects(entries.answer("element.act", { name: "probe.row", address: { at: 0 }, action: "click" }), { code: EXPOSURE_ERRORS.inert });
  await entries.answer("element.act", { name: "probe.row", address: { at: 1 }, action: "click" });
  assert.deepEqual([input.clicks, other.clicks], [0, 1]);
  assert.equal(EXPOSURE_ERRORS.inert, 1010);
});

test("the snapshot of a document lists a status whose read fails with the error of the read, and the inert of each item on request", async () => {
  const declared = declarationMap({
    status: [{ name: "probe.lines", description: "Lines.", schema: { type: "array" } }, { name: "probe.broken", description: "Broken.", schema: { type: "object" } }],
    element: [{ name: "probe.row", description: "Rows.", many: true }],
  });
  const { window } = new JSDOM("<ul><li id='a'>a</li><li id='b'>b</li></ul>");
  const rows = [...window.document.querySelectorAll("li")];
  for (const row of rows) row.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
  const entries = exposureEntries(declared, { inert: (element) => element.id === "b" });
  entries.status("probe.lines", () => ["one"], () => () => {});
  entries.status("probe.broken", () => { throw new Error("the store is closed"); }, () => () => {});
  entries.element("probe.row", () => rows);
  const group = await entries.snapshot({ withInert: true });
  assert.deepEqual(group.status, [
    { name: "probe.lines", description: "Lines.", schema: { type: "array" }, value: ["one"] },
    { name: "probe.broken", description: "Broken.", schema: { type: "object" }, error: "the store is closed" },
  ]);
  assert.deepEqual(group.element[0].items.map(({ index, inert, role }) => ({ index, inert, role })),
    [{ index: 0, inert: false, role: "listitem" }, { index: 1, inert: true, role: "listitem" }]);
  assert.deepEqual(group.commands, []);
  window.close();
});

// A disabled element takes no action, and its item says so (docs/spec/exposure.md#window-snapshot): a disabled button is `disabled` and an
// enabled one is not.
test("the snapshot marks an item disabled while its element takes no action", async () => {
  const declared = declarationMap({ element: [{ name: "probe.button", description: "Buttons.", many: true }] });
  const { window } = new JSDOM("<div><button id='a' disabled>a</button><button id='b'>b</button></div>");
  const buttons = [...window.document.querySelectorAll("button")];
  for (const button of buttons) button.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
  const entries = exposureEntries(declared, {});
  entries.element("probe.button", () => buttons);
  const group = await entries.snapshot();
  assert.deepEqual(group.element[0].items.map(({ index, disabled }) => ({ index, disabled })),
    [{ index: 0, disabled: true }, { index: 1, disabled: false }]);
  window.close();
});

// An item tells the font size, the font weight and the corner radius that its element is drawn with, the values that the mygo workbench
// reads from its element tree (docs/spec/exposure.md#window-snapshot).
test("the snapshot tells the font size, font weight and corner radius of an item", async () => {
  const declared = declarationMap({ element: [{ name: "probe.text", description: "Texts.", many: true }] });
  const { window } = new JSDOM("<div><p id='a' style='font-size: 12.5px; font-weight: 650; border-top-left-radius: 6px; border-top-right-radius: 6px; border-bottom-right-radius: 6px; border-bottom-left-radius: 6px'>a</p></div>");
  const text = window.document.querySelector("p");
  text.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
  const entries = exposureEntries(declared, {});
  entries.element("probe.text", () => [text]);
  const group = await entries.snapshot();
  assert.deepEqual(group.element[0].items.map(({ fontSize, fontWeight, radius }) => ({ fontSize, fontWeight, radius })),
    [{ fontSize: 12.5, fontWeight: 650, radius: [6, 6, 6, 6] }]);
  window.close();
});

// The text of an item is cut to its first 120 Unicode scalar values (docs/spec/exposure.md#window-snapshot), so a character outside
// the Basic Multilingual Plane at the cut is kept whole, and the page and the mygo workbench give the same text.
test("the snapshot cuts the text of an item to 120 Unicode scalar values without splitting a character", async () => {
  const declared = declarationMap({ element: [{ name: "probe.row", description: "Rows." }] });
  const { window } = new JSDOM("<p></p>");
  const row = window.document.querySelector("p");
  row.textContent = `${"a".repeat(119)}\u{1F600}b`;
  row.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
  const entries = exposureEntries(declared);
  entries.element("probe.row", () => [row]);
  const [item] = (await entries.snapshot({ withInert: false })).element[0].items;
  assert.equal(item.text, `${"a".repeat(119)}\u{1F600}`);
  assert.equal([...item.text].length, 120);
  window.close();
});

// An element entry of a snapshot lists only the elements that the document draws (docs/spec/exposure.md#window-snapshot): an element
// that is hidden, under a hidden ancestor, of hidden visibility or of an empty box leaves the items and keeps its element.rect index in
// the others, and a name whose elements are all undrawn stays as an entry with no item.
test("the snapshot lists only the drawn elements of an element entry with their element.rect indexes", async () => {
  const declared = declarationMap({ element: [{ name: "probe.row", description: "Rows.", many: true }, { name: "probe.tools", description: "Tools." }] });
  const { window } = new JSDOM("<ul><li id='a'>a</li><li id='b' hidden>b</li><li id='c' style='visibility:hidden'>c</li><li id='d'>d</li><li id='e'>e</li></ul><div hidden><p id='t'>t</p></div>");
  const rows = [...window.document.querySelectorAll("li")];
  for (const row of rows) {
    const width = row.id === "d" ? 0 : 3;
    row.getBoundingClientRect = () => ({ left: 1, top: 2, width, height: 4, right: 1 + width, bottom: 6 });
  }
  const tools = window.document.querySelector("#t");
  tools.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
  const entries = exposureEntries(declared);
  entries.element("probe.row", () => rows);
  entries.element("probe.tools", () => [tools]);
  const group = await entries.snapshot({ withInert: false });
  assert.deepEqual(group.element.map(({ name, items }) => ({ name, items: items.map(({ index, text }) => ({ index, text })) })), [
    { name: "probe.row", items: [{ index: 0, text: "a" }, { index: 4, text: "e" }] },
    { name: "probe.tools", items: [] },
  ]);
  for (const item of group.element[0].items) assert.equal("visible" in item, false, `the item ${item.index} carries visible`);
  window.close();
});

// An item carries the level of a heading, whether a radio is checked and whether a button holds its list open, as the element states
// them, and leaves out each state that the element does not state, by the shared cases of docs/spec/cases/snapshot-item-states.json,
// which mygo and gpuikit read too (docs/spec/exposure.md#window-snapshot).
test("the snapshot carries the level, the checked state and the expanded state of an item by the shared cases", async () => {
  const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/snapshot-item-states.json", import.meta.url), "utf8"));
  for (const { name, element, item } of cases) {
    const declared = declarationMap({ element: [{ name: "probe.state", description: "States.", many: true }] });
    const { window } = new JSDOM("<div></div>");
    const doc = window.document;
    const el = doc.createElement(element.role === "heading" ? `h${element.level}` : element.role === "paragraph" ? "p" : "button");
    if (element.role === "radio") el.setAttribute("role", "radio");
    if (element.checked !== undefined) el.setAttribute("aria-checked", String(element.checked));
    if (element.expanded !== undefined) el.setAttribute("aria-expanded", String(element.expanded));
    el.textContent = name;
    doc.body.firstChild.append(el);
    el.getBoundingClientRect = () => ({ left: 1, top: 2, width: 3, height: 4, right: 4, bottom: 6 });
    const entries = exposureEntries(declared, {});
    entries.element("probe.state", () => [el]);
    const [got] = (await entries.snapshot()).element[0].items;
    assert.equal(got.role, element.role, name);
    const states = Object.fromEntries(["level", "checked", "expanded"].filter((key) => Object.hasOwn(got, key)).map((key) => [key, got[key]]));
    assert.deepEqual(states, item, name);
    window.close();
  }
});
