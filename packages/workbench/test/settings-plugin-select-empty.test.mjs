// A category select of a plugin page whose setting has no value, because two plugins serve the category, shows the empty choice
// before the plugins of the category (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const terminal = (id, name) => ({ id, package: `@fixture/${id}`, version: "1.0.0", folder: "/installed/plugin", manifest: {
  id, name, description: "터미널 표면.", maker: "soksak fixtures", mark: "t", icon: "<path/>", surface: SURFACE, categories: ["terminal"],
} });
const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-select-empty",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "cli", title: "씨엘아이" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "cli", package: "@fixture/cli", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "cli", name: "씨엘아이", description: "명령 도구.", maker: "soksak fixtures", mark: "c", icon: "<path/>", surface: SURFACE, requires: ["terminal"],
        settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [{ component: "Select", label: "셸", key: "shell", category: "terminal" }] }] }],
      } },
      terminal("terma", "터미널 가"),
      terminal("termb", "터미널 나"),
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

test("a category select without a value shows the empty choice 선택 before the plugins of its category", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "cli" });
  const select = document.querySelector('.set-select[data-set="cli.shell"]');
  assert.ok(select, "the category select is not drawn");
  assert.deepEqual(JSON.parse(select.dataset.options), ["", "terma", "termb"]);
  assert.equal(select.value, "");
  assert.equal(select.querySelector(".set-select__v").textContent, "선택");
});
