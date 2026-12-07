// Checks the route of a command call of a view to a plugin in its dependencies (docs/spec/native-surfaces.md#view-surfaces): a command
// that the dependency declares runs through the owner check under the dependency, an undeclared name of the dependency is refused and
// runs nothing, and a name of a plugin that is no dependency keeps the refusal of another owner.
import assert from "node:assert/strict";
import test from "node:test";
import { answerViewCall } from "../view-answer.js";

/** The options of answerViewCall for a view of launcher, which lists agents in its dependencies; agents declares agents.session.start. */
function launcherView(runs) {
  return {
    plugin: "launcher", surface: "tab-l", pending: new Map(), emitEvent() {}, shortcuts: [],
    runOwned: async (name, params, owner, cids, surface, caller) => { runs.push({ name, params, owner, surface, caller }); return "started"; },
    runCore: async () => { throw new Error("no core command runs in this test"); },
    runtime: {
      dependsOn: (plugin, owner) => plugin === "launcher" && owner === "agents",
      chosen: () => false,
      declared: (kind, name) => kind === "command" && name === "agents.session.start",
    },
  };
}

test("a view runs a command that a plugin in its dependencies declares, under the owner of the dependency", async () => {
  const runs = [];
  const result = await answerViewCall({ id: 1, command: "agents.session.start", params: { agent: "a" } }, launcherView(runs));
  assert.equal(result, "started");
  assert.deepEqual(runs, [{ name: "agents.session.start", params: { agent: "a" }, owner: "agents", surface: undefined, caller: "tab-l" }]);
});

test("a name of a dependency that the dependency does not declare as a command is refused and runs nothing", async () => {
  const runs = [];
  await assert.rejects(answerViewCall({ id: 2, command: "agents.session.stop", params: null }, launcherView(runs)),
    /^Error: view call agents\.session\.stop is not a declared command$/);
  assert.deepEqual(runs, []);
});

test("a command of a plugin that is not a dependency keeps the refusal of another owner and runs nothing", async () => {
  const runs = [];
  await assert.rejects(answerViewCall({ id: 3, command: "terminal.open", params: null }, launcherView(runs)),
    /^Error: command terminal\.open belongs to terminal, not launcher$/);
  assert.deepEqual(runs, []);
});

test("the view test host runs a command that a dependency fixture declares through the fixture commands", async () => {
  const { createTestHost } = await import("../view-host.js");
  const host = createTestHost({
    plugin: "launcher", surface: "tab-l",
    dependencies: { "@scope/plugin-agents": { plugin: "agents", commands: [{ name: "agents.session.start" }] } },
    commands: { "agents.session.start": (params) => ({ started: params.agent }) },
  });
  try {
    assert.deepEqual(await answerViewCall({ id: 4, command: "agents.session.start", params: { agent: "a" } }, host.options), { started: "a" });
    assert.deepEqual(host.observed.commands.map(({ name, surface }) => [name, surface]), [["agents.session.start", "tab-l"]]);
    await assert.rejects(answerViewCall({ id: 5, command: "agents.session.stop", params: {} }, host.options),
      /^Error: view call agents\.session\.stop is not a declared command$/);
  } finally {
    host.close();
  }
});
