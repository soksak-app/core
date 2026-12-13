// Installed filters its rows by the search query over the name, the id, the description and the categories of a plugin
// (docs/spec/settings.md#plugins, F1271): a typed query shows only the rows that match it, through the real search input.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

// The install and the plugin page commands of the declared BrowseRow item of workbench.json, by position.
const ROW_COMMANDS = ["core.plugins.install", "core.settings-tab.plugin"];

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, maker: "soksak fixtures", mark: name[0], icon: "<path/>", surface: SURFACE, categories, settings: [] });

const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-list",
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
const search = () => document.querySelector('input[data-expose="core.settings-tab.search"]');
const shownIds = () => [...document.querySelectorAll(".set-plugin-row[data-plugin]")].map((el) => el.dataset.plugin).sort();
/** Types a query into the search input as a person does: the value changes and an input event follows. */
function type(query) {
  search().value = query;
  search().dispatchEvent(new window.Event("input", { bubbles: true }));
}

// contract: settings.installed.category-of-a-local-plugin
test("the row of a plugin that the registry does not list shows the category of its manifest", () => {
  const row = document.querySelector('.set-plugin-row[data-plugin="alpha"]');
  assert.ok(row.textContent.includes("터미널 · alpha"), row.textContent);
});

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

test("the install button of a browse row that is not installed draws the plus icon", async () => {
  const { browseRow } = await import("../settings-plugins.js");
  const { designIcon } = await import("../icons.js");
  const item = { id: "db", name: "DB", description: "DB 설명.", package: "plugin-db", state: "available", installed: null, latest: "2.0.0", incompatible: false, sidecars: [] };
  const install = browseRow(item, ROW_COMMANDS).querySelector('[data-expose="core.settings-tab.plugins.action"]');
  assert.equal(install.textContent, "설치");
  const template = document.createElement("template");
  template.innerHTML = designIcon("settings-plus");
  assert.equal(install.firstElementChild?.outerHTML, template.content.firstElementChild.outerHTML, "the button draws the plus icon before its label");
});

test("a browse row shows the category label, the maker and the update date as its meta line", async () => {
  const { browseRow } = await import("../settings-plugins.js");
  const item = { id: "db", name: "DB", description: "DB 설명.", package: "plugin-db", state: "available", installed: null, latest: "2.0.0", incompatible: false, sidecars: [], maker: "soksak", categories: ["terminal"], updated: "2026-03-01" };
  const el = browseRow(item, ROW_COMMANDS);
  const meta = el.querySelector(".set-caption:not(:first-of-type)") ?? [...el.querySelectorAll(".set-caption")].at(-1);
  assert.equal(meta.textContent, "터미널 · soksak · 업데이트 3월 1일", "the meta line is the category label, the maker and the update date");
});

test("the Use meta line of an installed plugin reads its package, not its id", async () => {
  const { useMetaOf } = await import("../settings-plugins.js");
  const meta = useMetaOf({ id: "aa", package: "@x/aa", installed: { version: "1.0.0", enabled: true }, latest: "1.0.0", sidecars: [] });
  assert.equal(meta, "@x/aa · 설치 1.0.0 · 최신", `the Use meta line is ${JSON.stringify(meta)}`);
});
