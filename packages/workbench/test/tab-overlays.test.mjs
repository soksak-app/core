// The tab overlays that the loaded plugins declare (docs/spec/plugins.md#tab-overlays): the overlays of a tab by the category of its plugin,
// the app of its program state and the overlays open on it, in the order of the plugin ids and of each list, and the surface id of an overlay.
import assert from "node:assert/strict";
import test from "node:test";
import { declaredTabOverlays, overlaySurfaceId, overlaysOnTab } from "../tab-overlays.js";

const VIEW = { kind: "view", page: "ui/gui.html" };
const units = [
  { id: "zetaprobe", tabOverlays: [{ id: "view", label: "VIEW", on: { category: "terminal" }, composition: VIEW }] },
  { id: "termprobe", tabOverlays: [] },
  { id: "guiprobe", tabOverlays: [
    { id: "gui", label: "GUI", on: { category: "terminal", apps: ["claude-code", "codex"] }, composition: VIEW },
    { id: "edit", label: "EDIT", on: { category: "edit" }, composition: VIEW },
  ] },
];
const program = (app) => ({ state: "idle", pid: 7, app });

test("the declared overlays are named <plugin>.<id> in the order of the plugin ids and of each list", () => {
  assert.deepEqual(declaredTabOverlays(units).map(({ overlay, plugin, label }) => [overlay, plugin, label]), [
    ["guiprobe.gui", "guiprobe", "GUI"], ["guiprobe.edit", "guiprobe", "EDIT"], ["zetaprobe.view", "zetaprobe", "VIEW"],
  ]);
});

test("an overlay is on a tab whose plugin lists its category and, with apps, whose program state names a listed app", () => {
  const declared = declaredTabOverlays(units);
  const on = (categories, state, open = [], shown = null) => overlaysOnTab(declared, categories, state, new Set(open), shown);
  assert.deepEqual(on(["terminal"], program("claude-code")),
    [{ overlay: "guiprobe.gui", label: "GUI", shown: false }, { overlay: "zetaprobe.view", label: "VIEW", shown: false }]);
  assert.deepEqual(on(["terminal"], program("codex")).map(({ overlay }) => overlay), ["guiprobe.gui", "zetaprobe.view"]);
  assert.deepEqual(on(["terminal"], program("bash")).map(({ overlay }) => overlay), ["zetaprobe.view"], "another app");
  assert.deepEqual(on(["terminal"], program(null)).map(({ overlay }) => overlay), ["zetaprobe.view"], "app null");
  assert.deepEqual(on(["terminal"], null).map(({ overlay }) => overlay), ["zetaprobe.view"], "no program state");
  assert.deepEqual(on(["edit", "terminal"], null).map(({ overlay }) => overlay), ["guiprobe.edit", "zetaprobe.view"]);
  assert.deepEqual(on([], program("claude-code")), [], "a plugin without the category");
});

test("an open overlay stays on its tab after the program changes, and the shown overlay reports shown", () => {
  const declared = declaredTabOverlays(units);
  assert.deepEqual(overlaysOnTab(declared, ["terminal"], null, new Set(["guiprobe.gui"]), "guiprobe.gui"),
    [{ overlay: "guiprobe.gui", label: "GUI", shown: true }, { overlay: "zetaprobe.view", label: "VIEW", shown: false }]);
  assert.deepEqual(overlaysOnTab(declared, ["terminal"], program("bash"), new Set(), "guiprobe.gui").map(({ overlay }) => overlay),
    ["guiprobe.gui", "zetaprobe.view"], "the stored shown overlay is an overlay of the tab");
  assert.deepEqual(overlaysOnTab(declared, ["terminal"], null, new Set(), "otherprobe.gui").map(({ shown }) => shown), [false],
    "a stored overlay that no loaded plugin declares is shown in no entry");
});

test("the surface of an overlay is overlay/<tab id>/<overlay>", () => {
  assert.equal(overlaySurfaceId("tab-aaaaa1", "guiprobe.gui"), "overlay/tab-aaaaa1/guiprobe.gui");
});
