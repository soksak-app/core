import assert from "node:assert/strict";
import test from "node:test";
import * as api from "../index.js";

const manifests = () => [
  { id: "card", maker: "soksak", name: "Card", description: "Fixture card.", mark: "c", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
    exposes: { status: [{ name: "card.info", description: "Fixture status.", schema: { type: "object" } }] },
    sections: [{ id: "card.info", name: "Info", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }],
    sidebars: { sets: [{ id: "main", title: "Main", sections: ["card.info", "other.tree"], layout: "list" }],
      card: { top: "main", bottom: "main", left: "main", right: "main" } } },
  { id: "other", maker: "soksak", name: "Other", description: "Fixture sections.",
    exposes: { status: [{ name: "other.tree", description: "Fixture status.", schema: { type: "object" } }] },
    sections: [{ id: "other.tree", name: "Tree", composition: { kind: "view", page: "ui/page.html" }, height: "fill" }],
    sidebars: { sets: [{ id: "main", title: "Tree", sections: ["other.tree"], layout: "tabs" }] } },
];

test("plugins declare local sidebar sets and four card defaults", () => {
  for (const manifest of manifests()) assert.equal(api.validateManifest(manifest), manifest);
});

test("sidebar defaults normalize plugin namespaces and preserve section order", () => {
  const all = manifests();
  const before = structuredClone(all);
  assert.deepEqual(api.normalizeSidebarDefaults({}, all), {
    sets: [
      { id: "card.main", title: "Main", sections: ["card.info", "other.tree"], layout: "list" },
      { id: "other.main", title: "Tree", sections: ["other.tree"], layout: "tabs" },
    ],
    links: ["top", "bottom", "left", "right"].map((side) => ({ place: `card-${side}`, plugin: "card", set: "card.main" })),
  });
  assert.deepEqual(all, before, "normalization mutated plugin declarations");
});

// The sidebars of the environment stand beside the plugin defaults (docs/spec/plugins.md#default-sidebar-sets).
test("an explicit environment with empty lists keeps every plugin default", () => {
  assert.deepEqual(api.normalizeSidebarDefaults({ sidebars: { sets: [], links: [] } }, manifests()), api.normalizeSidebarDefaults({}, manifests()));
});

test("invalid plugin defaults fail even when an environment override removes them", () => {
  const all = manifests();
  all[0].sidebars.sets[0].sections.push("other.missing");
  assert.throws(() => api.normalizeSidebarDefaults({ sidebars: { sets: [], links: [] } }, all), /unknown section other.missing/);
});

test("plugin defaults keep sections of plugins that are not loaded", () => {
  const all = manifests();
  all[0].sidebars.sets[0].sections.push("absent.tree");
  const normalized = api.normalizeSidebarDefaults({}, all);
  assert.ok(normalized.sets.find((set) => set.id === "card.main").sections.includes("absent.tree"));
});

test("plugin defaults reject malformed IDs, fields, layouts, and side references", () => {
  for (const [edit, message] of [
    [(m) => { m.sidebars = null; }, /sidebars must be an object/],
    [(m) => { m.sidebars.sets = {}; }, /requires sets and links/],
    [(m) => { m.sidebars.card = []; }, /card defaults must be an object/],
    [(m) => { m.sidebars.card.middle = "main"; }, /middle/],
    [(m) => { m.sidebars.card.top = "missing"; }, /unknown set missing/],
    [(m) => { m.sidebars.card.top = null; }, /unknown set null/],
    [(m) => { m.sidebars.sets[0].id = "card.main"; }, /local set id/],
    [(m) => { m.sidebars.sets[0].id = "off"; }, /reserved/],
    [(m) => { m.sidebars.sets.push(structuredClone(m.sidebars.sets[0])); }, /duplicate set/],
    [(m) => { m.sidebars.sets[0].layout = "grid"; }, /list or tabs/],
    [(m) => { delete m.surface; delete m.mark; delete m.icon; }, /card defaults require a surface/],
  ]) {
    const manifest = manifests()[0];
    edit(manifest);
    assert.throws(() => api.validateManifest(manifest), message);
  }
});

test("a link of a plugin that is not loaded keeps its set and a link of a loaded plugin needs a known set", async () => {
  const { validateSidebars } = await import("../index.js");
  const sets = [{ id: "probe.default", title: "Probe", layout: "list", sections: [] }];
  const link = (plugin, set) => ({ place: "card-left", plugin, set });
  assert.throws(() => validateSidebars({ sets, links: [link("gone", "gone.default")] }, "settings"), /a card-left link requires a known set/, "without the loaded plugins every set must be known");
  assert.throws(() => validateSidebars({ sets, links: [link("probe", "gone.default")] }, "settings", new Set(["probe"])), /a card-left link requires a known set/);
  const kept = { sets, links: [link("probe", "probe.default"), link("gone", "gone.default")] };
  assert.equal(validateSidebars(kept, "settings", new Set(["probe"])), kept);
  assert.throws(() => validateSidebars({ sets, links: [link("gone", "a"), link("gone", "b")] }, "settings", new Set(["probe"])), /link card-left gone appears twice/);
});
