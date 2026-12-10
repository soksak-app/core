// The card below the plugin rows of Installed has a bold title and the text of the design, which names the category and maker filters
// (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

test("the title of the browse card is bold and takes the declared 12.5-point text size", () => {
  const rule = css.match(/(?:^|\})\s*\.set-browse-card__title\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-browse-card__title");
  assert.match(rule, /font-size:\s*var\(--set-text\)\s*;/, "the title is not set-text");
  assert.match(rule, /font-weight:\s*var\(--set-browse-title-weight\)\s*;/, "the title is not set-browse-title-weight");
  assert.equal(JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome["set-browse-title-weight"], "700", "the title is not bold");
});

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const manifest = (id, name, description, categories) => ({ id, name, description, maker: "soksak fixtures", mark: name[0], icon: "<path/>", surface: SURFACE, categories });

const ctx = await startSettingsTab(null, {
  wireCase: "settings-browse-card-title",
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

test("the browse card names its title and says the text of the design with the category and maker filters", () => {
  const card = document.querySelector(".set-browse-card");
  assert.ok(card, "the installed page shows no browse card");
  const title = card.querySelector(".set-browse-card__title");
  assert.equal(title?.textContent, "플러그인 찾아보기", "the card has no title 플러그인 찾아보기");
  const text = card.querySelector(".set-caption")?.textContent ?? "";
  assert.match(text, /^카탈로그 \d+개 중 \d+개를 더 설치할 수 있다\. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다\.$/, `the card text is ${text}`);
});

test("the button of the browse card is the primary button 찾아보기 with the search icon", () => {
  const open = document.querySelector('.set-browse-card [data-expose="core.settings-tab.nav"]');
  assert.ok(open, "the browse card has no button that opens Browse");
  assert.equal(open.textContent.trim(), "찾아보기", "the button is not 찾아보기");
  assert.ok(open.querySelector("svg"), "the button draws no search icon");
});
