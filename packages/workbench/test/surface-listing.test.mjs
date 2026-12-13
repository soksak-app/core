import assert from "node:assert/strict";
import test from "node:test";
import { retainedSurfaceEntries, specSurfaceEntries, storedSpaceTabs, surfaceKindOf } from "../surface-listing.js";

test("a mounted view outside the seated record is listed with its exposes and no placement", () => {
  const mounts = [
    { surface: "tab-a", plugin: "probeview", exposes: ["status core.surface.document", "status probeview.location"], composition: "view",
      status: { phase: "ready", error: null }, state: "loaded", kind: "tab", sidebar: null },
    { surface: "tab-b", plugin: "probeview", exposes: ["status probeview.location"], composition: "view",
      status: { phase: "ready", error: null }, state: "loaded", kind: "tab", sidebar: null },
  ];
  assert.deepEqual(retainedSurfaceEntries(mounts, new Set(["tab-b"])), [{
    surface: "tab-a", plugin: "probeview", visible: false, dim: null, declared: null, applied: null,
    exposes: ["status core.surface.document", "status probeview.location"], status: { phase: "ready", error: null },
    placeholder: null, composition: "view", state: "loaded", kind: "tab", sidebar: null, dialog: null,
  }]);
});

test("a mount of another composition outside the seated record is not listed", () => {
  const mounts = [
    { surface: "tab-dom", plugin: "notes", exposes: ["status notes.text"], composition: "dom",
      status: { phase: "ready", error: null }, state: "loaded" },
    { surface: "tab-none", plugin: "notes", exposes: [], composition: null,
      status: { phase: "ready", error: null }, state: "loaded" },
  ];
  assert.deepEqual(retainedSurfaceEntries(mounts, new Set()), []);
});

// The page draws a spec surface in its slot, so no record holds it; a section that follows a room tab finds the tab in this list.
// contract: surfaces.spec-row
test("core.surfaces lists each mounted spec surface with its slot, and a spec surface without a slot as not visible", () => {
  const mount = (surface, composition, kind, sidebar) => ({ surface, plugin: "probe", exposes: ["status probe.rows"], composition,
    status: { phase: "ready", error: null }, state: "loaded", kind, sidebar });
  const mounts = [mount("tab-room", "spec", "tab", null), mount("tab-view", "view", "tab", null), mount("spc-aaaaaa/right/probe.rows", "spec", "section", "right"),
    mount("tab-kept", "spec", "tab", null)];
  const frame = { x: 10, y: 20, w: 200, h: 100 };
  const seats = new Map([["tab-room", { visible: true, dim: true, frame }], ["spc-aaaaaa/right/probe.rows", { visible: false, dim: false, frame }]]);
  const row = { plugin: "probe", applied: null, exposes: ["status probe.rows"], status: { phase: "ready", error: null }, placeholder: null,
    composition: "spec", state: "loaded", dialog: null };
  assert.deepEqual(specSurfaceEntries(mounts, seats), [
    { ...row, surface: "tab-room", visible: true, dim: true, declared: frame, kind: "tab", sidebar: null },
    { ...row, surface: "spc-aaaaaa/right/probe.rows", visible: false, dim: false, declared: frame, kind: "section", sidebar: "right" },
    { ...row, surface: "tab-kept", visible: false, dim: null, declared: null, kind: "tab", sidebar: null },
  ]);
});

test("the retained entries reject a mount list or a seated set of another type", () => {
  assert.throws(() => retainedSurfaceEntries(null, new Set()), TypeError);
  assert.throws(() => retainedSurfaceEntries([], ["tab-a"]), TypeError);
});

test("a section surface is listed with kind section and its sidebar, and a tab surface with kind tab", () => {
  assert.deepEqual(surfaceKindOf({ surfaceId: "spc-aaaaaa/c3:right/probe.dom", section: { id: "probe.dom", sidebar: "c3:right", card: "c3" } }),
    { kind: "section", sidebar: "c3:right", dialog: null });
  assert.deepEqual(surfaceKindOf({ surfaceId: "tab-a", section: null }), { kind: "tab", sidebar: null, dialog: null });
  assert.deepEqual(surfaceKindOf({ surfaceId: "tab-b" }), { kind: "tab", sidebar: null, dialog: null });
});

test("a dialog surface is listed with kind dialog, sidebar null and its dialog {name, opener}", () => {
  assert.deepEqual(surfaceKindOf({ surfaceId: "dialog/main/probe/edit", section: null, dialog: { name: "edit", opener: "tab-a" } }),
    { kind: "dialog", sidebar: null, dialog: { name: "edit", opener: "tab-a" } });
});

// The kind and the dialog of a row of core.surfaces come from the start values of the surface, its descriptor, and not from the form of its
// id: a dialog surface is kind dialog and a shown modal kind modal, each with sidebar null and its dialog {name, opener}, and a tab whose
// id has the form of a dialog id is a tab (docs/spec/plugins.md#dialogs, docs/spec/plugins.md#presentations).
// contract: surfaces.dialog-row
test("core.surfaces lists a dialog surface with kind dialog and a modal with kind modal, each with its dialog from the start values", () => {
  assert.deepEqual(surfaceKindOf({ surfaceId: "dialog/main/probe/edit", pluginId: "probe", section: null, dialog: { name: "edit", opener: "tab-a" } }),
    { kind: "dialog", sidebar: null, dialog: { name: "edit", opener: "tab-a" } });
  assert.deepEqual(surfaceKindOf({ surfaceId: "dialog/main/probe/@modal-1", pluginId: "probe", section: null,
    dialog: { name: "@modal", opener: "core" }, modal: true }), { kind: "modal", sidebar: null, dialog: { name: "@modal", opener: "core" } });
  assert.deepEqual(surfaceKindOf({ surfaceId: "dialog/main/probe/edit", pluginId: "probe" }), { kind: "tab", sidebar: null, dialog: null });
});

test("a retained section view keeps its kind and sidebar", () => {
  const mounts = [{ surface: "spc-aaaaaa/left/probe.tree", plugin: "probe", exposes: [], composition: "view",
    status: { phase: "ready", error: null }, state: "loaded", kind: "section", sidebar: "left" }];
  const [entry] = retainedSurfaceEntries(mounts, new Set());
  assert.equal(entry.kind, "section");
  assert.equal(entry.sidebar, "left");
});

// The stored layout of a space holds its cards as a tree (docs/spec/workspace.md), so the tabs of a group card nested in a cut are listed.
test("the tabs of the stored layouts of other spaces are read from the layout tree", () => {
  const tab = (id) => ({ id, plugin: "probeview", title: id });
  const content = (card, tabs) => ({ card, data: { tabs, activeId: tabs[0].id } });
  const layout = (root) => ({ focusedId: "c1", named: 0, windowSidebars: {}, sidebars: {}, leader: "c1", lastCard: 2, state: { root } });
  const projects = [
    { id: "prj-a", spaces: [
      { id: "spc-a", layout: layout(content("c1", [tab("tab-current")])) },
      { id: "spc-b", layout: layout({ cut: "x", kids: [{ share: 1, node: content("c1", [tab("tab-1"), tab("tab-2")]) },
        { share: 1, node: content("c2", [tab("tab-3")]) }] }) },
    ] },
  ];
  const listed = storedSpaceTabs(projects, (project, space) => space.id === "spc-a");
  assert.deepEqual(listed.map(({ tab, card, holder }) => [tab.id, card.id, holder]), [
    ["tab-1", "c1", "the stored layout of space spc-b, project prj-a"],
    ["tab-2", "c1", "the stored layout of space spc-b, project prj-a"],
    ["tab-3", "c2", "the stored layout of space spc-b, project prj-a"],
  ]);
});
