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

/** specOptionsWith whose spec tab records its title and keep, and whose spec surface starts with the project p-spec. */
function specTabOptionsWith(calls) {
  const options = specOptionsWith(calls);
  const of = options.specTab;
  const data = (project, owner) => ({
    declares: () => true, scope: () => "project",
    get: (key) => { calls.push(["data.get", project?.id ?? null, owner, key]); return 7; },
    set: async (key, value) => { calls.push(["data.set", project?.id ?? null, owner, key, value]); },
    replace: (key, base, value) => { calls.push(["data.replace", project?.id ?? null, owner, key, base, value]); return true; },
  });
  return { ...options,
    startProject: () => ({ id: "p-window", root: "/w" }),
    specTab: (surface) => { const tab = of(surface); return tab && { ...tab,
      title: (text) => calls.push(["spec.title", surface, text]),
      keep: (reason, on) => calls.push(["spec.keep", surface, reason, on]),
      project: () => ({ id: "p-spec", root: "/s" }) }; },
    runtime: { ...options.runtime, dependsOn: () => false, data: { of: data },
      subscribe: { data: (owner, surface) => { calls.push(["data.on", owner ?? null, surface ?? null]); } } } };
}

// contract: service.serves-its-spec-surfaces
test("a service sets the title and the keep of a spec surface of its plugin, and is refused other members", async () => {
  const calls = [];
  const options = specTabOptionsWith(calls);
  await answerViewCall({ id: 1, command: "tab.title", params: { surface: "tab-spec1", title: "Room" } }, options);
  await answerViewCall({ id: 2, command: "tab.keep", params: { surface: "tab-spec1", reason: "busy", on: true } }, options);
  assert.deepEqual(calls, [["spec.title", "tab-spec1", "Room"], ["spec.keep", "tab-spec1", "busy", true]]);
  await assert.rejects(answerViewCall({ id: 3, command: "tab.title", params: { surface: "tab-spec1" } }, options),
    { message: "view call tab.title takes only surface and title" });
  await assert.rejects(answerViewCall({ id: 4, command: "tab.keep", params: { surface: "tab-spec1", on: true } }, options),
    { message: "view call tab.keep takes only surface and reason and on" });
  await assert.rejects(answerViewCall({ id: 5, command: "tab.title", params: { surface: "tab-view1", title: "x" } }, options),
    { message: "ui tab-view1: not a mounted spec surface of fieldprobe" });
  assert.equal(calls.length, 2);
});

// contract: service.serves-its-spec-surfaces
test("the project data calls of a service that name a spec surface use the project of that surface", async () => {
  const calls = [];
  const options = specTabOptionsWith(calls);
  assert.equal(await answerViewCall({ id: 1, command: "runtime.data.get", params: { key: "rooms" } }, options), 7);
  assert.equal(await answerViewCall({ id: 2, command: "runtime.data.get", params: { key: "rooms", surface: "tab-spec1" } }, options), 7);
  await answerViewCall({ id: 3, command: "runtime.data.set", params: { key: "rooms", value: 1, surface: "tab-spec1" } }, options);
  await answerViewCall({ id: 4, command: "runtime.data.replace", params: { key: "rooms", base: 1, value: 2, surface: "tab-spec1" } }, options);
  await answerViewCall({ id: 5, command: "runtime.data.on", params: { surface: "tab-spec1" } }, options);
  await assert.rejects(answerViewCall({ id: 6, command: "runtime.data.get", params: { key: "rooms", surface: "tab-view1" } }, options),
    { message: "ui tab-view1: not a mounted spec surface of fieldprobe" });
  assert.deepEqual(calls, [["data.get", "p-window", "fieldprobe", "rooms"], ["data.get", "p-spec", "fieldprobe", "rooms"],
    ["data.set", "p-spec", "fieldprobe", "rooms", 1], ["data.replace", "p-spec", "fieldprobe", "rooms", 1, 2],
    ["data.on", null, "tab-spec1"]]);
});

/** specOptionsWith whose runtime records the data file calls of the host with their surface (docs/spec/native-surfaces.md#data-files). */
function specFileOptionsWith(calls) {
  const options = specOptionsWith(calls);
  const file = (name) => (...args) => { calls.push([name, ...args]); return name === "dataFile.read" ? { text: "", size: 0 } : { offset: 0, size: 2 }; };
  return { ...options, runtime: { ...options.runtime, dataFile: { tabFiles: false, append: file("dataFile.append"), read: file("dataFile.read"),
    remove: file("dataFile.remove"), of: (surface) => ({ tabFiles: surface === "tab-spec1", append: file(`${surface}.append`),
      read: file(`${surface}.read`), remove: file(`${surface}.remove`) }) } } };
}

// contract: service.serves-its-spec-surfaces
test("a service names the tab files of a spec surface of its plugin with tab true and surface", async () => {
  const calls = [];
  const options = specFileOptionsWith(calls);
  await answerViewCall({ id: 1, command: "runtime.dataFile.append", params: { name: "room.jsonl", text: "x\n", tab: true, surface: "tab-spec1" } }, options);
  await answerViewCall({ id: 2, command: "runtime.dataFile.read", params: { name: "room.jsonl", from: 0, to: 0, tab: true, surface: "tab-spec1" } }, options);
  await answerViewCall({ id: 3, command: "runtime.dataFile.remove", params: { name: "room.jsonl", tab: true, surface: "tab-spec1" } }, options);
  await answerViewCall({ id: 4, command: "runtime.dataFile.append", params: { name: "log.jsonl", text: "y\n" } }, options);
  assert.deepEqual(calls, [["tab-spec1.append", "room.jsonl", "x\n", true], ["tab-spec1.read", "room.jsonl", 0, 0, true],
    ["tab-spec1.remove", "room.jsonl", true], ["dataFile.append", "log.jsonl", "y\n", false]]);
  await assert.rejects(answerViewCall({ id: 5, command: "runtime.dataFile.append", params: { name: "room.jsonl", text: "x\n", surface: "tab-spec1" } }, options),
    { message: "view call runtime.dataFile.append takes surface only with tab true" });
  await assert.rejects(answerViewCall({ id: 6, command: "runtime.dataFile.read", params: { name: "room.jsonl", from: 0, to: 0, tab: true, surface: "tab-view1" } }, options),
    { message: "ui tab-view1: not a mounted spec surface of fieldprobe" });
  assert.equal(calls.length, 4);
});
