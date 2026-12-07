// The head of a plugin row holds the name with its badges on the first line and the meta line under it, in the mono font of the design
// (docs/spec/settings.md#plugins). The meta line is `category · package or key · v<version>`, with the category keys the plugin declares.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

test("the meta line of a plugin row is one line in the mono font, the muted token of the design fg3 and the ellipsis of the design", () => {
  const rule = css.match(/(?:^|\})\s*\.set-plugin-meta\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-plugin-meta");
  assert.match(rule, /font-family:\s*var\(--ui-mono-font\)\s*;/, "the meta line is not in the mono font");
  assert.match(rule, /font-size:\s*var\(--set-text-xs\)\s*;/, "the meta line is not 11 points");
  assert.match(rule, /color:\s*var\(--muted\)\s*;/, "the meta line is not in the muted token");
  assert.match(rule, /white-space:\s*nowrap\s*;/, "the meta line can wrap");
  assert.match(rule, /text-overflow:\s*ellipsis\s*;/, "the meta line has no ellipsis");
});

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, maker: "soksak fixtures", mark: name[0], icon: "<path/>", surface: SURFACE, categories });

const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-meta-line",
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

test("the head of a plugin row holds the name line, then the meta line `category · package · v<version>`", () => {
  const head = document.querySelector(".set-plugin-row[data-plugin='alpha'] .set-plugin-row__head");
  assert.ok(head, "the row of alpha has no head");
  const [lab, meta] = [...head.children];
  assert.equal(lab?.className, "set-plugin-row__lab", "the first line of the head is not the name line");
  assert.equal(lab.querySelector(".set-plugin-row__name")?.textContent, "Alpha", "the name line does not hold the name");
  assert.equal(meta?.className, "set-plugin-meta", "the meta line is not the line under the name");
  // default: the fixture has no installed.json record, so no version is known and the version part is left out (docs/spec/settings.md#plugins).
  assert.equal(meta.textContent, "터미널 · alpha", "the meta line is not the category and the package or key");
});
