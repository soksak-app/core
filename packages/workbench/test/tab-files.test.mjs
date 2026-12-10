// The tab files of the surfaces (docs/spec/native-surfaces.md#data-files, docs/spec/projects.md#persistence, F2043): the page removes the
// folder tab-files/<surface>/ of a surface on the paths that remove its tab state, after the layout write that drops its tab and by the
// reconciliation at load.
import assert from "node:assert/strict";
import test from "node:test";
import { createTabFiles, tabFilesCore } from "../tab-files.js";

const LISTED = ["overlay/tab-a/guiprobe.gui", "overlay/tab-b/guiprobe.gui", "spc-abcdef/left/notes.tree", "tab-a", "tab-b"];

test("a dropped tab removes the folder of the tab and of its tab overlays, and no other", () => {
  assert.deepEqual(tabFilesCore().dropped(LISTED, ["tab-a", "tab-gone"]), [
    { type: "remove", surface: "overlay/tab-a/guiprobe.gui" },
    { type: "remove", surface: "tab-a" },
  ]);
});

test("the reconciliation removes each listed surface that the layouts do not keep, after its orphan event", () => {
  const kept = (id) => id === "tab-b" || id === "overlay/tab-b/guiprobe.gui";
  assert.deepEqual(tabFilesCore().reconcile(LISTED, kept), [
    { type: "event", level: "info", event: "workbench.tab.files.orphan", fields: { surface: "overlay/tab-a/guiprobe.gui" } },
    { type: "remove", surface: "overlay/tab-a/guiprobe.gui" },
    { type: "event", level: "info", event: "workbench.tab.files.orphan", fields: { surface: "spc-abcdef/left/notes.tree" } },
    { type: "remove", surface: "spc-abcdef/left/notes.tree" },
    { type: "event", level: "info", event: "workbench.tab.files.orphan", fields: { surface: "tab-a" } },
    { type: "remove", surface: "tab-a" },
  ]);
});

test("closing a tab removes its folders only after the layout write is confirmed", async () => {
  const removed = [];
  const store = { tabFiles: async () => [...LISTED], tabFilesRemove: async (surface) => { removed.push(surface); return null; } };
  const files = createTabFiles({ store });
  await assert.rejects(files.removeAfter(Promise.reject(new Error("layout refused")), ["tab-a"]), /layout refused/);
  assert.deepEqual(removed, [], "a refused layout write removed a folder");
  await files.removeAfter(Promise.resolve(), ["tab-a"]);
  assert.deepEqual(removed, ["overlay/tab-a/guiprobe.gui", "tab-a"]);
});

test("the end of a modal removes its folder, and a placed modal moves its folder to its new tab", async () => {
  const calls = [];
  const store = {
    tabFiles: async () => [],
    tabFilesRemove: async (surface) => { calls.push(["remove", surface]); return null; },
    tabFilesMove: async (surface, to) => { calls.push(["move", surface, to]); return null; },
  };
  const files = createTabFiles({ store });
  await files.ended("dialog/main/notes/@modal-1");
  await files.move("dialog/main/notes/@modal-2", "tab-new");
  assert.deepEqual(calls, [["remove", "dialog/main/notes/@modal-1"], ["move", "dialog/main/notes/@modal-2", "tab-new"]]);
});
