// The tab actions that the loaded plugins declare (docs/spec/plugins.md#tab-actions): the actions that stand on a tab by the category of
// its plugin and the app of its program state, in the order of the plugin ids and of each list, and the params of the tab that an action
// opens.
import assert from "node:assert/strict";
import test from "node:test";
import { actionsOnTab, declaredTabActions, tabActionParams } from "../tab-actions.js";

const OPEN = { params: { tab: "$tab" } };
const units = [
  { id: "zetaprobe", tabActions: [{ id: "view", label: "VIEW", on: { category: "terminal" }, open: OPEN }] },
  { id: "termprobe", tabActions: [] },
  { id: "guiprobe", tabActions: [
    { id: "gui", label: "GUI", on: { category: "terminal", apps: ["claude-code", "codex"] }, open: OPEN },
    { id: "edit", label: "EDIT", on: { category: "edit" }, open: OPEN },
  ] },
];
const program = (app) => ({ state: "idle", pid: 7, app });

test("the declared actions are named <plugin>.<id> in the order of the plugin ids and of each list", () => {
  assert.deepEqual(declaredTabActions(units).map(({ action, plugin, label }) => [action, plugin, label]), [
    ["guiprobe.gui", "guiprobe", "GUI"], ["guiprobe.edit", "guiprobe", "EDIT"], ["zetaprobe.view", "zetaprobe", "VIEW"],
  ]);
});

test("an action stands on a tab whose plugin lists its category and, with apps, whose program state names a listed app", () => {
  const declared = declaredTabActions(units);
  assert.deepEqual(actionsOnTab(declared, ["terminal"], program("claude-code")),
    [{ action: "guiprobe.gui", label: "GUI" }, { action: "zetaprobe.view", label: "VIEW" }]);
  assert.deepEqual(actionsOnTab(declared, ["terminal"], program("codex")).map(({ action }) => action), ["guiprobe.gui", "zetaprobe.view"]);
  assert.deepEqual(actionsOnTab(declared, ["terminal"], program("bash")), [{ action: "zetaprobe.view", label: "VIEW" }], "another app");
  assert.deepEqual(actionsOnTab(declared, ["terminal"], program(null)), [{ action: "zetaprobe.view", label: "VIEW" }], "app null");
  assert.deepEqual(actionsOnTab(declared, ["terminal"], null), [{ action: "zetaprobe.view", label: "VIEW" }], "no program state");
  assert.deepEqual(actionsOnTab(declared, ["edit", "terminal"], null).map(({ action }) => action), ["guiprobe.edit", "zetaprobe.view"]);
  assert.deepEqual(actionsOnTab(declared, [], program("claude-code")), [], "a plugin without the category");
});

test("the opened params give each member the id of the tab", () => {
  assert.deepEqual(tabActionParams({ params: { tab: "$tab", source: "$tab" } }, "tab-aaaaa1"), { tab: "tab-aaaaa1", source: "tab-aaaaa1" });
});
