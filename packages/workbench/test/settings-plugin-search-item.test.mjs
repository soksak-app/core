// A Search item of a plugin page is its own field, the element core.settings-tab.item-search with the item command as its key, and runs
// that command with the typed text as {query}; it is not the menu search field core.settings-tab.find (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const EXPOSES = { status: [], element: [], commands: [{ name: "probe.find", description: "Finds.", params: { type: "object", properties: { query: { type: "string" } } }, result: { type: "object" } }] };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-search-item",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "probe", title: "시험" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "probe", package: "@fixture/probe", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "probe", name: "시험", description: "검색 시험.", maker: "soksak fixtures", mark: "p", icon: "<path/>", surface: SURFACE, exposes: EXPOSES,
        settings: [{ id: "main", label: "기본", description: "시험 페이지.", sections: [{ id: "s", label: "찾기", items: [
          { component: "Search", label: "항목 찾기", placeholder: "항목 찾기", command: "probe.find" },
        ] }] }],
      } },
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

test("the Search item of a plugin page is the item search field, keyed by its command, and runs it with the typed query", async () => {
  const runs = [];
  let ran;
  const done = new Promise((resolve) => { ran = resolve; });
  ctx.registry.plugin("probe").command("probe.find", (params) => {
    runs.push(params);
    ran();
    return {};
  });
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  const field = document.querySelector('.set-row[data-component="Search"] input');
  assert.ok(field, "the plugin page has no Search field");
  assert.equal(field.dataset.expose, "core.settings-tab.item-search", "the Search item is exposed as the menu search field");
  assert.equal(field.dataset.key, "probe.find");
  field.value = "mcp";
  field.dispatchEvent(new window.Event("input", { bubbles: true }));
  await done;
  assert.deepEqual(runs.map(({ query }) => query), ["mcp"]);
});
