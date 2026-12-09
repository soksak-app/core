// Checks that the main page, through answerViewCall of @soksak/plugin-api, serves a service no view call that presents (docs/spec/plugins.md#services): the tab calls, the surface
// menu, the open of a dialog and the registration of an element are refused, and its command and status registrations are served.
import assert from "node:assert/strict";
import test from "node:test";
import { answerViewCall } from "@soksak/plugin-api/view-answer";

/** The options of answerViewCall for a view of surface whose runtime and tab record each call that reaches them in calls. */
function optionsWith(surface, calls) {
  const record = (name) => (...args) => { calls.push([name, ...args]); return null; };
  return {
    plugin: "fieldprobe",
    surface,
    pending: new Map(),
    emitEvent() {},
    tab: { title: record("tab.title"), focus: record("tab.focus"), footer: record("tab.footer") },
    runtime: {
      dialog: { open: record("dialog.open") },
      menu: { declared: () => true, frame: () => ({ x: 0, y: 0 }) },
      command: { register: record("command.register") },
      exposure: { registered: record("registered") },
    },
    runCore: record("runCore"),
  };
}

const SERVICE = "service/main/fieldprobe";

// contract: service.refuses-presentation
test("a service is refused tab.title, tab.focus, tab.footer, surface.menu and runtime.dialog.open, and nothing runs", async () => {
  const calls = [];
  let id = 1;
  for (const [command, params] of [
    ["tab.title", "Sessions"], ["tab.focus", null], ["tab.footer", "ok"], ["surface.menu", { x: 1, y: 2 }],
    ["runtime.dialog.open", { name: "edit" }],
  ]) {
    await assert.rejects(answerViewCall({ id: id++, command, params }, optionsWith(SERVICE, calls)),
      { message: `view call ${command} is not served to a service` });
  }
  assert.deepEqual(calls, []);
});

test("a service registering an element is refused, and its status and command registrations are served", async () => {
  const calls = [];
  const options = optionsWith(SERVICE, calls);
  await assert.rejects(answerViewCall({ id: 1, command: "runtime.native.call",
    params: { name: "registered", payload: { kind: "element", name: "fieldprobe.row" } } }, options),
  { message: "view call registered element fieldprobe.row is not served to a service" });
  await answerViewCall({ id: 2, command: "runtime.native.call",
    params: { name: "registered", payload: { kind: "status", name: "fieldprobe.rows" } } }, options);
  await answerViewCall({ id: 3, command: "runtime.command.register", params: { name: "fieldprobe.read" } }, options);
  assert.deepEqual(calls, [["registered", { kind: "status", name: "fieldprobe.rows" }], ["command.register", "fieldprobe.read"]]);
});

test("a tab surface and a section surface are served the tab calls and the registration of an element", async () => {
  for (const surface of ["tab-aaaaa1", "spc-2wcnnb/right/fieldprobe.tree"]) {
    const calls = [];
    const options = optionsWith(surface, calls);
    await answerViewCall({ id: 1, command: "tab.title", params: "Sessions" }, options);
    await answerViewCall({ id: 2, command: "runtime.native.call",
      params: { name: "registered", payload: { kind: "element", name: "fieldprobe.row" } } }, options);
    assert.deepEqual(calls, [["tab.title", "Sessions"], ["registered", { kind: "element", name: "fieldprobe.row" }]]);
  }
});

/** The options of a service whose plugin has the spec surface tab-spec1 in the window, with a tab state and params that record calls. */
function specOptionsWith(calls) {
  const options = optionsWith(SERVICE, calls);
  let stored = null;
  return { ...options, specTab: (surface) => surface !== "tab-spec1" ? null : {
    state: { read: () => stored, write: (value) => { stored = value; calls.push(["state.write", surface, value]); } },
    replaceParams: (params) => { calls.push(["params", surface, params]); },
  } };
}

// contract: service.serves-its-spec-surfaces
test("a service reads and writes the tab state and replaces the params of a spec surface of its plugin, and registers a status on it", async () => {
  const calls = [];
  const options = specOptionsWith(calls);
  assert.equal(await answerViewCall({ id: 1, command: "tab.state.read", params: { surface: "tab-spec1" } }, options), null);
  await answerViewCall({ id: 2, command: "tab.state.write", params: { surface: "tab-spec1", state: { open: 2 } } }, options);
  assert.deepEqual(await answerViewCall({ id: 3, command: "tab.state.read", params: { surface: "tab-spec1" } }, options), { open: 2 });
  await answerViewCall({ id: 4, command: "tab.params", params: { surface: "tab-spec1", params: { room: "a" } } }, options);
  await answerViewCall({ id: 5, command: "runtime.native.call",
    params: { name: "registered", payload: { kind: "status", name: "fieldprobe.rows", surface: "tab-spec1" } } }, options);
  assert.deepEqual(calls, [["state.write", "tab-spec1", { open: 2 }], ["params", "tab-spec1", { room: "a" }],
    ["registered", { kind: "status", name: "fieldprobe.rows", surface: "tab-spec1" }]]);
});

test("a service naming a surface that is not a spec surface of its plugin is refused, and nothing runs", async () => {
  const calls = [];
  const options = specOptionsWith(calls);
  for (const [command, params] of [
    ["tab.state.read", { surface: "tab-view1" }], ["tab.state.write", { surface: "tab-view1", state: 1 }],
    ["tab.params", { surface: "tab-view1", params: null }],
  ]) {
    await assert.rejects(answerViewCall({ id: 1, command, params }, options),
      { message: "ui tab-view1: not a mounted spec surface of fieldprobe" });
  }
  await assert.rejects(answerViewCall({ id: 2, command: "runtime.native.call",
    params: { name: "registered", payload: { kind: "status", name: "fieldprobe.rows", surface: "tab-view1" } } }, options),
  { message: "view call registered status fieldprobe.rows surface tab-view1 is not a spec surface of fieldprobe" });
  await assert.rejects(answerViewCall({ id: 3, command: "tab.state.write", params: { surface: "tab-spec1" } }, options),
    { message: "view call tab.state.write takes only surface and state" });
  await assert.rejects(answerViewCall({ id: 4, command: "tab.state.read", params: null }, options),
    { message: "view call tab.state.read is not served to a service" });
  assert.deepEqual(calls, []);
});
