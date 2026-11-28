// Each side group of a plugin page draws its title once: the group title alone, with no other text of the same words above its rows
// (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-side-group-title",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({ runtime: "runtime", workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "알파" }] } } }, sidebars: { sets: [], links: [] } },
      { plugins: [{ id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "alpha", name: "알파", description: "알파 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface: SURFACE } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
    return { common: { mode: "dark", sets: [] }, projects: [] };
  },
});

test("each side group of a plugin page draws its title once, as the group title h3 alone", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  const pane = document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]');
  for (const title of ["창 사이드바", "카드 사이드바"]) {
    const texts = [...pane.querySelectorAll("*")].filter((el) => el.children.length === 0 && el.textContent.trim() === title);
    assert.deepEqual(texts.map((el) => el.tagName.toLowerCase()), ["h3"], `${title} is drawn as ${texts.length} texts`);
  }
});
