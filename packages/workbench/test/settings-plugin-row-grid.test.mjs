// A plugin row of the settings tab is a grid of two columns: the lead on the left and the actions on the right, with the gap and the
// padding of the declared metrics (docs/spec/settings.md#plugins). The lead holds the letter icon and the head; the actions hold the buttons.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, maker: "soksak fixtures", mark: name[0], icon: "<path/>", surface: SURFACE, categories });

const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-row-grid",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "Alpha" }] } } },
      sidebars: { sets: [], links: [] },
    }, {
      plugins: [
        { id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/alpha", manifest: manifest("alpha", "Alpha", "Runs a shell.", ["terminal"]) },
      ],
    });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "installed" });

test("a plugin row holds its lead and then its actions, the two columns of the grid", () => {
  const row = document.querySelector(".set-plugin-row[data-plugin='alpha']");
  assert.ok(row, "the installed page shows no row of alpha");
  assert.deepEqual([...row.children].map((el) => el.className), ["set-plugin-row__lead", "set-plugin-row__actions"], "the row is not the lead and the actions");
});

test("a plugin row takes its grid, gap and padding from the declared plugin row metrics", () => {
  const rule = css.match(/(?:^|\})\s*\.set-plugin-row\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-plugin-row");
  assert.match(rule, /display:\s*grid\s*;/, "the plugin row is not a grid");
  assert.match(rule, /grid-template-columns:\s*minmax\(0,\s*1fr\)\s+var\(--set-control-w\)\s*;/, "the columns are not the lead and the 260-point action column");
  assert.match(rule, /gap:\s*var\(--set-plugin-row-gap\)\s*;/, "the gap is not set-plugin-row-gap");
  assert.match(rule, /padding:\s*var\(--set-plugin-row-pad-y\)\s+var\(--set-plugin-row-pad-x\)\s*;/, "the padding is not set-plugin-row-pad-y and set-plugin-row-pad-x");
});

test("the declared plugin row metrics hold the design values of 16, 10 and 14 points", () => {
  assert.equal(declared.chrome["set-plugin-row-gap"], "16px", "set-plugin-row-gap is not 16px");
  assert.equal(declared.chrome["set-plugin-row-pad-y"], "10px", "set-plugin-row-pad-y is not 10px");
  assert.equal(declared.chrome["set-plugin-row-pad-x"], "14px", "set-plugin-row-pad-x is not 14px");
});
