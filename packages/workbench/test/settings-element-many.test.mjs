// An element name without `many` names exactly one element (docs/spec/exposure.md#declarations). On each page of the settings tab, and
// in the editor of a set, every element name that the tab draws more than once is declared with `many`, so a request addresses each
// element by its index.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const declared = new Map();
(function walk(node) {
  if (Array.isArray(node)) return node.forEach(walk);
  if (node === null || typeof node !== "object") return;
  if (typeof node.name === "string" && typeof node.description === "string") declared.set(node.name, node.many === true);
  Object.values(node).forEach(walk);
})(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

// The window has a project, an installed plugin and a set; the set page adds a second set, so each page draws its lists with more than
// one row. The page-wire case settings-element-many records its calls.
const ctx = await startSettingsTab(null, {
  wireCase: "settings-element-many",
  project: "prj-a",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const surface = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "알파" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/plugin", manifest: { id: "alpha", name: "알파", description: "알파 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
    return {
      common: { top: false, mode: "dark", sets: [{ id: "set-1", title: "탐색기", sections: [], layout: "list" }] },
      projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: { top: true, mode: "light", links: [{ place: "left", plugin: null, set: "set-1" }] } }],
    };
  },
});
await openSettingsTab(ctx);

/** The element names that the settings tab draws more than once and that are declared without many. */
function repeated() {
  const counts = new Map();
  for (const element of document.getElementById("settingsTab").querySelectorAll("[data-expose]")) {
    counts.set(element.dataset.expose, (counts.get(element.dataset.expose) ?? 0) + 1);
  }
  return [...counts].filter(([name, count]) => count > 1 && declared.get(name) !== true).map(([name, count]) => `${name} ×${count}`).sort();
}

test("every element name that a page of the settings tab draws more than once is declared with many", async () => {
  const found = {};
  for (const page of ["look", "workspace", "sets", "behavior", "agents", "diag", "installed", "browse"]) {
    await ctx.run("core.settings-tab.nav", { page });
    const names = repeated();
    if (names.length > 0) found[page] = names;
  }
  await ctx.run("core.settings-tab.nav", { page: "sets" });
  await ctx.run("core.settings.sets.create", { scope: "common" });
  await ctx.run("core.settings-tab.nav", { page: "sets" });
  assert.equal(document.querySelectorAll('[data-expose="core.settings-tab.set-card"]').length, 2, "the sets page does not draw the two sets");
  await ctx.run("core.settings-tab.edit", { set: "set-1" });
  const names = repeated();
  if (names.length > 0) found["sets editor"] = names;
  assert.deepEqual(found, {});
});
