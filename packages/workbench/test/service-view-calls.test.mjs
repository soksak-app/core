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
