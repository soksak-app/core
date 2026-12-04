// The installed page of the settings tab draws a plugin that the window refused for a missing category through the host plugin state:
// the row of cue shows the badge No plugin required (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";

// The case is selected before the settings modules are imported, because the plugin state reads the host when it is imported.
const wire = selectPageWire("settings-unserved-plugins");
// The plugin state of the window lists the installed cue, which no loaded plugin serves; the state is read at the start and again after it.
const pluginState = { result: { core: "1.0.0", registry: "file:///registry/index.json", index: { plugins: [], revoked: { plugins: [] } }, installed: { format: 3, plugins: { cue: { version: "1.0.0", path: "plugins/cue/1.0.0", enabled: true, sidecars: {} } }, sidecars: {} }, firstRun: false, starter: null, held: [], folders: 1 } };
wire.declareReply("pluginsState", [pluginState, pluginState]);
wire.declareReply("appUpdateState", { result: { version: "1.0.0", available: null } });
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const ctx = await startSettingsTab(null, {
  connect: false,
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "cue", package: "@fixture/cue", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "cue", name: "큐", description: "소리 큐.", maker: "soksak", mark: "q", icon: "<path/>", surface: SURFACE, requires: ["terminal"],
      } },
    ] });
    // The one refusal is the plugin that requires the category terminal, which no installed plugin serves; any other refusal is a fault.
    if (refused.length !== 1 || !refused[0].text.includes("requires a terminal plugin")) throw new Error(`fixture refused: ${refused.map(({ text }) => text).join(", ")}`);
  },
});
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
await pluginOperations.refresh();
await pluginOperations.refreshOutdated();
await appUpdate.refresh();
await pluginOperations.refresh();

test("the installed page draws the refused plugin as a row with the badge 필요한 플러그인 없음", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "installed" });
  const row = document.querySelector('[data-expose="core.settings-tab.plugin-row"][data-plugin="cue"]');
  assert.ok(row, "the installed page draws no row of the refused plugin cue");
  const badges = [...row.querySelectorAll(".set-badge")].map((badge) => badge.textContent);
  assert.ok(badges.includes("필요한 플러그인 없음"), `the badges of cue are ${JSON.stringify(badges)}`);
  assert.ok(!badges.includes("창을 다시 불러오면 적용"), "cue shows the reload badge with the requires state");
  await wire.finish();
});
