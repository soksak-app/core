// Installed filters its rows by the search query over the name, the id, the description and the categories of a plugin
// (docs/spec/settings.md#plugins, F1271): a typed query shows only the rows that match it, through the real search input.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, mark: name[0], icon: "<path/>", surface: SURFACE, categories, settings: {} });

const ctx = await startSettingsTab(null, {
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "Alpha" }] } } },
      sidebars: { sets: [], links: [] },
    }, {
      plugins: [
        { id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/alpha", manifest: manifest("alpha", "Alpha", "Runs a shell.", ["terminal"]) },
        { id: "beta", package: "@fixture/beta", version: "1.0.0", folder: "/installed/beta", manifest: manifest("beta", "Beta", "Edits text.", []) },
      ],
    });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "installed" });

/** The search input of Installed, and the ids of the plugin rows that the page shows. */
const search = () => document.querySelector('input[type="search"][data-expose="core.settings-tab.search"]');
const shownIds = () => [...document.querySelectorAll(".set-plugin-row[data-plugin]")].map((el) => el.dataset.plugin).sort();
/** Types a query into the search input as a person does: the value changes and an input event follows. */
function type(query) {
  search().value = query;
  search().dispatchEvent(new window.Event("input", { bubbles: true }));
}

test("Installed shows the rows whose category matches the query", () => {
  type("terminal");
  assert.deepEqual(shownIds(), ["alpha"]);
});

test("Installed shows the rows whose name, id or description matches the query", () => {
  type("text");
  assert.deepEqual(shownIds(), ["beta"], "the description of beta matches");
  type("BETA");
  assert.deepEqual(shownIds(), ["beta"], "the name and id match without regard to case");
});

test("Installed shows an empty line when no row matches the query", () => {
  type("nothing-matches");
  assert.deepEqual(shownIds(), []);
  assert.ok(document.body.textContent.includes("맞는 플러그인이 없다."));
});
