import assert from "node:assert/strict";
import test from "node:test";
import { checkSidebarReferences, normalizeSidebarDefaults, validateManifest, validateSidebars } from "../index.js";

const manifests = () => [
  { id: "pane", maker: "soksak", name: "Pane", description: "Content fixture.", mark: "p", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
    exposes: { status: [{ name: "pane.info", description: "Fixture status.", schema: { type: "object" } }] },
    sections: [{ id: "pane.info", name: "Info", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }],
    sidebars: { sets: [{ id: "info", title: "Info", sections: ["pane.info", "tree.list"], layout: "list" }],
      card: { top: "info", bottom: "info", left: "info", right: "info" }, window: { left: "info", right: "info" } } },
  { id: "tree", maker: "soksak", name: "Tree", description: "Section-only fixture.",
    exposes: { status: [{ name: "tree.list", description: "Fixture status.", schema: { type: "object" } }] },
    sections: [{ id: "tree.list", name: "Tree", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }],
    sidebars: { sets: [{ id: "tree", title: "Tree", sections: ["tree.list"], layout: "tabs" }], window: { left: "tree" } } },
];

const sidebars = (links) => ({ sets: [{ id: "set-1", title: "Info", sections: [], layout: "list" }], links });

test("window defaults coexist with every internal card side and section-only plugins", () => {
  for (const manifest of manifests()) assert.equal(validateManifest(manifest), manifest);
});

test("window normalization retains every plugin on a shared side without mutating declarations", () => {
  const all = manifests();
  const before = structuredClone(all);
  assert.deepEqual(normalizeSidebarDefaults({}, all), {
    sets: [
      { ...all[0].sidebars.sets[0], id: "pane.info" },
      { ...all[1].sidebars.sets[0], id: "tree.tree" },
    ],
    links: [
      ...["top", "bottom", "left", "right"].map((side) => ({ place: `card-${side}`, plugin: "pane", set: "pane.info" })),
      { place: "window-left", plugin: "pane", set: "pane.info" },
      { place: "window-right", plugin: "pane", set: "pane.info" },
      { place: "window-left", plugin: "tree", set: "tree.tree" },
    ],
  });
  assert.deepEqual(all, before);
});

// The sidebars of the environment stand beside the plugin defaults (docs/spec/plugins.md#default-sidebar-sets).
test("explicit environment lists replace only the window defaults of the same place and plugin", () => {
  const defaults = normalizeSidebarDefaults({}, manifests());
  const declared = sidebars([{ place: "window-left", plugin: "tree", set: "set-1" }]);
  assert.deepEqual(normalizeSidebarDefaults({ sidebars: declared }, manifests()), {
    sets: [...declared.sets, ...defaults.sets],
    links: [...declared.links, ...defaults.links.filter((link) => !(link.place === "window-left" && link.plugin === "tree"))],
  });
  assert.deepEqual(normalizeSidebarDefaults({ sidebars: { sets: [], links: [] } }, manifests()), defaults);
});

test("window default mappings reject invalid shapes, unknown sides, and missing local sets", () => {
  for (const [value, message] of [
    [null, /window defaults must be an object/],
    [[], /window defaults must be an object/],
    ["left", /window defaults must be an object/],
    [{ middle: "info" }, /sidebar window: unknown field middle/],
    [{ left: "missing" }, /window left names unknown set missing/],
    [{ right: null }, /window right names unknown set null/],
    [{ left: "pane.info" }, /window left names unknown set pane.info/],
  ]) {
    const manifest = manifests()[0];
    manifest.sidebars.window = value;
    assert.throws(() => validateManifest(manifest), message);
  }
});

test("replaced window declarations still reject invalid local sets and undeclared sections", () => {
  const all = manifests();
  all[0].sidebars.window.left = "missing";
  assert.throws(() => normalizeSidebarDefaults({ sidebars: { sets: [], links: [] } }, all), /window left names unknown set missing/);
  all[0].sidebars.window.left = "info";
  all[1].sidebars.sets[0].sections.push("tree.missing");
  assert.throws(() => normalizeSidebarDefaults({ sidebars: { sets: [], links: [] } }, all), /unknown section tree.missing/);
});

test("new window links require a plugin and a known set and reject duplicate choices", () => {
  const link = { place: "window-left", plugin: "tree", set: "set-1" };
  assert.doesNotThrow(() => validateSidebars(sidebars([link]), "settings"));
  for (const [links, message] of [
    [[{ ...link, plugin: null }], /window-left link names a plugin/],
    [[{ ...link, set: null }], /window-left link requires a known set/],
    [[{ ...link, set: "missing" }], /known set/],
    [[link, { ...link }], /link window-left tree appears twice/],
    [[{ ...link, place: "window-middle" }], /requires a place \(left, right, top, bottom, window-left, window-right, window-top, window-bottom, card-left, card-right, card-top, card-bottom\)/],
  ]) assert.throws(() => validateSidebars(sidebars(links), "settings"), message);
});

test("every side of a window takes a general link and a plugin window link (docs/spec/external-sidebars.md)", () => {
  for (const side of ["left", "right", "top", "bottom"]) {
    assert.doesNotThrow(() => validateSidebars(sidebars([{ place: side, plugin: null, set: "set-1" },
      { place: `window-${side}`, plugin: "tree", set: "set-1" }]), "settings"), side);
    assert.throws(() => validateSidebars(sidebars([{ place: side, plugin: "tree", set: "set-1" }]), "settings"),
      /a general window link requires plugin null/, side);
  }
});

test("a window mapping declares the top and bottom sides", () => {
  const all = manifests();
  all[1].sidebars.window = { top: "tree", bottom: "tree" };
  assert.equal(validateManifest(all[1]), all[1]);
  assert.deepEqual(normalizeSidebarDefaults({}, all).links.filter((link) => link.plugin === "tree"), [
    { place: "window-top", plugin: "tree", set: "tree.tree" },
    { place: "window-bottom", plugin: "tree", set: "tree.tree" },
  ]);
});

test("window references accept section-only plugins but card references still require surfaces", () => {
  const all = manifests();
  const links = sidebars([{ place: "window-right", plugin: "tree", set: "set-1" }]);
  assert.doesNotThrow(() => checkSidebarReferences(links, all, "settings"));
  assert.throws(() => checkSidebarReferences(sidebars([{ place: "card-left", plugin: "tree", set: "set-1" }]), all, "settings"), /plugin tree without a surface/);
  // The link of a plugin that is not loaded is kept (docs/spec/plugins.md).
  assert.doesNotThrow(() => checkSidebarReferences(sidebars([{ place: "window-left", plugin: "absent", set: "set-1" }]), all, "settings"));
});
