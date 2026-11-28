// The plugin pages Installed and Browse draw with the rules of the stylesheets that index.html links: every class that their rows, heads
// and lists emit has a rule (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, maker: "soksak fixtures", mark: name[0], icon: "<path/>", surface: SURFACE, categories, settings: [] });

const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-list-css",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "Alpha" }] } } },
      sidebars: { sets: [], links: [] },
    }, {
      plugins: [{ id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/alpha", manifest: manifest("alpha", "Alpha", "Runs a shell.", ["terminal"]) }],
    });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});
await openSettingsTab(ctx);

const page = new URL("../index.html", import.meta.url);
const hrefs = [...readFileSync(page, "utf8").matchAll(/<link rel="stylesheet" href="\.\/([^"]+)"/g)].map((m) => m[1]);
// The selectors of the linked stylesheets, without comments: a class name in a selector is a rule of that class.
const selectors = hrefs.map((href) => readFileSync(new URL(`../${href}`, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, ""))
  .map((css) => [...css.matchAll(/([^{}]+)\{/g)].map((m) => m[1]).join("\n"))
  .join("\n");
const hasRule = (name) => new RegExp(`\\.${name}(?![\\w-])`).test(selectors);

for (const name of ["installed", "browse"]) {
  test(`every class that the ${name} page emits has a rule in the linked stylesheets`, async () => {
    await ctx.run("core.settings-tab.nav", { page: name });
    const pane = document.querySelector(".set-pane") ?? document.body;
    const emitted = new Set();
    for (const el of pane.querySelectorAll("*")) for (const cls of el.classList) emitted.add(cls);
    assert.ok(emitted.size > 0, `the ${name} page emits classes`);
    const missing = [...emitted].filter((cls) => !hasRule(cls)).sort();
    assert.deepEqual(missing, [], `classes without a rule on ${name}: ${missing.join(", ")}`);
  });
}
