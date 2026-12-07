// Checks the route of the command calls and the status watches of a view to the plugin that a category setting of its plugin names
// (docs/spec/native-surfaces.md#view-surfaces, docs/spec/plugins.md#plugin-categories): the view reaches the declared commands and
// statuses of that plugin as those of a dependency, under the same refusals, and reads no project data of it.
import assert from "node:assert/strict";
import test from "node:test";
import { answerViewCall } from "../view-answer.js";
import { createTestHost } from "../view-host.js";

/**
 * The options of answerViewCall for a view of agents, whose setting terminalPlugin of the category terminal names the plugin named:
 * terminal declares the command terminal.action.set and the status terminal.action.
 */
function agentsView(runs, named) {
  const declared = new Set(["command terminal.action.set", "status terminal.action"]);
  return {
    plugin: "agents", surface: "tab-a", pending: new Map(), emitEvent() {}, shortcuts: [], startProject: () => ({ id: "p1", root: "/p1" }),
    runOwned: async (name, params, owner, cids, surface, caller) => { runs.push({ name, params, owner, surface, caller }); return null; },
    runCore: async () => { throw new Error("no core command runs in this test"); },
    runtime: {
      dependsOn: () => false,
      chosen: (plugin, owner) => plugin === "agents" && owner === named,
      declared: (kind, name) => declared.has(`${kind} ${name}`),
      holdsSurface: (plugin, surface) => (plugin === "terminal" && surface === "tab-t") || (plugin === "agents" && surface === "tab-a"),
      subscribe: {
        statusWatch: async (name, surface) => { runs.push({ watch: name, surface }); },
        statusUnwatch: async (name, surface) => { runs.push({ unwatch: name, surface }); },
        data: async () => { throw new Error("no data subscription runs in this test"); },
      },
      data: { of: () => { throw new Error("no project data is read in this test"); } },
    },
  };
}

test("a view runs a command that the plugin named by a category setting of its plugin declares, under that plugin", async () => {
  const runs = [];
  const params = { session: "s1", action: { label: "a" } };
  assert.equal(await answerViewCall({ id: 1, command: "terminal.action.set", params }, agentsView(runs, "terminal")), null);
  assert.deepEqual(runs, [{ name: "terminal.action.set", params, owner: "terminal", surface: undefined, caller: "tab-a" }]);
});

test("a name of the named plugin that it does not declare as a command is refused and runs nothing", async () => {
  const runs = [];
  await assert.rejects(answerViewCall({ id: 2, command: "terminal.close", params: {} }, agentsView(runs, "terminal")),
    /^Error: view call terminal\.close is not a declared command$/);
  assert.deepEqual(runs, []);
});

test("a command of a plugin of the category that the setting does not name keeps the refusal of another owner", async () => {
  const runs = [];
  await assert.rejects(answerViewCall({ id: 3, command: "terminal.action.set", params: {} }, agentsView(runs, "term-other")),
    /^Error: command terminal\.action\.set belongs to terminal, not agents$/);
  await assert.rejects(answerViewCall({ id: 4, command: "terminal.action.set", params: {} }, agentsView(runs, undefined)),
    /^Error: command terminal\.action\.set belongs to terminal, not agents$/);
  assert.deepEqual(runs, []);
});

test("a view follows a status of the named plugin, and a status of a plugin that no setting names is refused", async () => {
  const runs = [];
  assert.equal(await answerViewCall({ id: 5, command: "runtime.status.watch", params: { name: "terminal.action" } }, agentsView(runs, "terminal")), null);
  assert.equal(await answerViewCall({ id: 6, command: "runtime.status.unwatch", params: { name: "terminal.action" } }, agentsView(runs, "terminal")), null);
  assert.deepEqual(runs, [{ watch: "terminal.action", surface: undefined }, { unwatch: "terminal.action", surface: undefined }]);
  await assert.rejects(answerViewCall({ id: 7, command: "runtime.status.watch", params: { name: "terminal.action" } }, agentsView([], undefined)),
    /^Error: view call runtime\.status\.watch terminal\.action is neither a core status nor a status of agents or of its dependencies$/);
});

test("the named plugin gives the view no project data", async () => {
  await assert.rejects(answerViewCall({ id: 8, command: "runtime.data.get", params: { plugin: "terminal", key: "notes" } }, agentsView([], "terminal")),
    /^Error: view call runtime\.data\.get terminal is not a dependency of agents$/);
});

test("the view test host reaches the plugin that a chosen fixture names while the setting holds its id", async () => {
  const host = createTestHost({
    plugin: "agents", surface: "tab-a",
    settings: { terminalPlugin: "terminal" },
    chosen: { terminalPlugin: { plugin: "terminal", status: [{ name: "terminal.action" }], commands: [{ name: "terminal.action.set" }] } },
    commands: { "terminal.action.set": (params) => ({ set: params.session }) },
    statuses: { "terminal.action": null },
  });
  try {
    assert.deepEqual(await answerViewCall({ id: 9, command: "terminal.action.set", params: { session: "s1" } }, host.options), { set: "s1" });
    assert.equal(await answerViewCall({ id: 10, command: "runtime.status.watch", params: { name: "terminal.action" } }, host.options), null);
    await assert.rejects(answerViewCall({ id: 11, command: "terminal.close", params: {} }, host.options),
      /^Error: view call terminal\.close is not a declared command$/);
    host.change.settings({ terminalPlugin: "term-other" });
    await assert.rejects(answerViewCall({ id: 12, command: "terminal.action.set", params: { session: "s1" } }, host.options),
      /^Error: command terminal\.action\.set belongs to terminal, not agents$/);
  } finally {
    host.close();
  }
});

test("a view runs a declared command of the named plugin on a named surface of that plugin, and a surface of another plugin is refused", async () => {
  const runs = [];
  const params = { tab: "tab-t", action: { label: "a" } };
  assert.equal(await answerViewCall({ id: 13, command: "runtime.command.run", params: { name: "terminal.action.set", params, surface: "tab-t" } }, agentsView(runs, "terminal")), null);
  assert.deepEqual(runs, [{ name: "terminal.action.set", params, owner: "terminal", surface: "tab-t", caller: "tab-a" }]);
  await assert.rejects(answerViewCall({ id: 14, command: "runtime.command.run", params: { name: "terminal.action.set", params, surface: "tab-a" } }, agentsView([], "terminal")),
    /^Error: view call runtime\.command\.run surface tab-a is not a surface of terminal$/);
  await assert.rejects(answerViewCall({ id: 15, command: "runtime.command.run", params: { name: "terminal.close", surface: "tab-t" } }, agentsView([], "terminal")),
    /^Error: view call runtime\.command\.run terminal\.close is not a declared command$/);
  await assert.rejects(answerViewCall({ id: 16, command: "runtime.command.run", params: { name: "terminal.action.set", surface: "tab-t" } }, agentsView([], undefined)),
    /^Error: view call runtime\.command\.run terminal\.action\.set is not a command of agents$/);
});

test("a view follows a status of the named plugin on a named surface of that plugin, and a surface of another plugin is refused", async () => {
  const runs = [];
  assert.equal(await answerViewCall({ id: 17, command: "runtime.status.watch", params: { name: "terminal.action", surface: "tab-t" } }, agentsView(runs, "terminal")), null);
  assert.deepEqual(runs, [{ watch: "terminal.action", surface: "tab-t" }]);
  await assert.rejects(answerViewCall({ id: 18, command: "runtime.status.watch", params: { name: "terminal.action", surface: "tab-a" } }, agentsView([], "terminal")),
    /^Error: view call runtime\.status\.watch surface tab-a is not a surface of terminal$/);
});
