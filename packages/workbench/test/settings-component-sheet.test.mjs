// The web settings tab draws the page of the component sheet fixture from its declaration: one row of each form component, in the order
// of the design sheet, the row of a wide component (Theme, Order, Status, Chip) across the whole row, and no error
// (docs/spec/settings.md#rows).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const manifest = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/component-sheet/plugin.json", import.meta.url), "utf8"));
const sheet = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/form-components-sheet.json", import.meta.url), "utf8"));
const ctx = await startSettingsTab(null, {
  wireCase: "settings-component-sheet",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "componentsheet", title: "시트" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "componentsheet", package: "@sok-check/component-sheet", version: "0.0.1", folder: "/installed/plugin", manifest }] });
    if (refused.length > 0) throw new Error(`the component sheet is refused: ${refused.join(", ")}`);
  },
});

test("the page of the component sheet draws one row of each form component, in the order of the design sheet, and no error", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "componentsheet" });
  const section = manifest.settings[0].sections[0];
  const group = document.querySelector(`.set-group[data-group="${section.id}"]`);
  assert.ok(group, `the plugin page draws no section ${section.id}`);
  const rows = [...group.querySelectorAll(":is(.set-row, .set-row-wide)")];
  // The sheet names a component that the spec draws by its spec part, controlsToggle, whose declared component is Toggle (F1987-24.08).
  assert.deepEqual(rows.map((row) => row.dataset.component), sheet.components.map((component) => component.name.replace(/^controls/, "")));
  const wide = new Set(["Theme", "Order", "Status", "Chip"]);
  assert.deepEqual(rows.map((row) => [row.dataset.component, row.querySelector(".set-row__name")?.textContent, row.classList.contains("set-row-wide")]),
    section.items.map((item) => [item.component, item.label, wide.has(item.component)]));
  assert.deepEqual((await ctx.status("core.settings-tab")).errors, []);
});
