// Checks the record of the section surfaces of the shown space and the rule that keeps stored entries at a load
// (docs/spec/plugins.md#sections, docs/spec/projects.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { spaceSectionSurfaces, shownSectionSurfaces, showSectionSurface, hideSectionSurface, storedSurfaceKept } from "../section-surfaces.js";

test("the shown section surfaces are the ones that a drawn sidebar holds", () => {
  showSectionSurface("spc-aaaaaa/left/probe.tree");
  showSectionSurface("spc-aaaaaa/card-1:right/probe.dom");
  showSectionSurface("spc-aaaaaa/left/probe.tree");
  hideSectionSurface("spc-aaaaaa/card-1:right/probe.dom");
  assert.deepEqual(shownSectionSurfaces(), ["spc-aaaaaa/left/probe.tree"]);
  hideSectionSurface("spc-aaaaaa/left/probe.tree");
  assert.deepEqual(shownSectionSurfaces(), []);
});

test("a load keeps the stored entries of the cases of stored-surface-kept.json (docs/spec/projects.md#persistence)", () => {
  // A section surface id is <space>/<sidebar>/<section> (docs/spec/plugins.md#sections): window sidebars repeat in every window and
  // card ids restart in each space, so the space makes the id name one surface. The gpuikit workbench runs the same cases.
  const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/stored-surface-kept.json", import.meta.url), "utf8"));
  const spaces = new Map(Object.entries(file.spaces).map(([space, cards]) => [space, new Set(cards)]));
  const kept = storedSurfaceKept(new Set(file.tabs), spaces);
  assert.ok(file.cases.some((item) => /\/(top|bottom)\//.test(item.id) && item.kept), "a case keeps a section of the top or bottom window sidebar");
  for (const item of file.cases) assert.equal(kept(item.id), item.kept, `${item.id}: ${item.reason}`);
});

test("a space holds the sections of the top and bottom window sidebars (docs/spec/external-sidebars.md)", () => {
  const sets = [{ id: "wide", sections: ["alpha.tree"] }, { id: "plugin", sections: ["beta.list"] }];
  const links = [{ place: "top", plugin: null, set: "wide" }, { place: "window-bottom", plugin: "beta", set: "plugin" }];
  assert.deepEqual(spaceSectionSurfaces("spc", [], sets, links), ["spc/top/alpha.tree", "spc/bottom/beta.list"]);
});

test("a space holds the sections of the sets of its window sidebars and of the sides of its cards", () => {
  const sets = [
    { id: "wide", sections: ["alpha.tree", "alpha.bookmarks"] },
    { id: "plugin", sections: ["beta.list"] },
    { id: "card", sections: ["gamma.tabs"] },
    { id: "chosen", sections: ["gamma.history"] },
  ];
  const links = [
    { place: "left", plugin: null, set: "wide" },
    { place: "window-left", plugin: "beta", set: "plugin" },
    { place: "window-right", plugin: "beta", set: "wide" },
    { place: "card-top", plugin: "gamma", set: "card" },
    { place: "card-left", plugin: "gamma", set: "gone" },
  ];
  const cards = [
    { id: "seat" },
    { id: "one", data: { tabs: [{ id: "a", plugin: "beta", role: null }, { id: "b", plugin: "gamma", role: null }], activeId: "a" } },
    { id: "two", data: { tabs: [{ id: "c", plugin: "gamma", role: null }], activeId: "c", sidebars: { top: { set: "off" }, bottom: { set: "chosen" } } } },
  ];
  assert.deepEqual(spaceSectionSurfaces("spc", cards, sets, links), [
    "spc/left/alpha.tree", "spc/left/alpha.bookmarks", "spc/left/beta.list",
    "spc/right/alpha.tree", "spc/right/alpha.bookmarks",
    "spc/one:top/gamma.tabs",
    "spc/two:bottom/gamma.history",
  ], "a set that is gone and a side that is off hold nothing, and a tab that is not active keeps its link");
});
