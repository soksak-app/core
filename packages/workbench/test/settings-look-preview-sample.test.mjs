// The shared cases of the look preview (docs/spec/cases/settings-look-preview.json, docs/spec/settings.md#look) run against the look page:
// each card of a case is drawn with its name and its lines, and each span of a line is a text node in the body color or a span of
// settingsPreviewSpan of its tone, bold in fg at weight-strong (600) or accent in the rail accent, as the design's miniPreview draws its b
// and em (docs/design/settings-projects-plugins.html, F1987-61.05).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const file = JSON.parse(readFileSync(fileURLToPath(new URL("../../../docs/spec/cases/settings-look-preview.json", import.meta.url)), "utf8"));
/** The tone of a span of the case for a node of the body: a span of settingsPreviewSpan holds its tone, and a text node is plain. */
const toneOf = (node) => (node.nodeName === "#text" ? "plain" : node.dataset?.tone ?? node.nodeName);

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

// contract: settings.look.preview-draws-the-sample-cards
test("the look preview draws the sample cards of the design", { timeout: 10000 }, async (t) => {
  const css = readFileSync(fileURLToPath(new URL("../settings.css", import.meta.url)), "utf8");
  const ctx = await startSettingsTab(t, {
    wireCase: "settings-look-preview-sample",
    project: "fixture",
    setup: async () => ({ common: {}, projects: [{ id: "fixture", root: "/fixture", title: "fixture", spaces: [], settings: {} }] }),
  });
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await settled();
  await settled();
  // A body holds its lines in one text whose line ends are the line breaks, so a span that ends a line ends with a line break.
  const cards = [...ctx.document.querySelectorAll(".set-preview__card")].map((card) => {
    const lines = [[]];
    for (const node of card.querySelector(".set-preview__body")?.childNodes ?? []) {
      const parts = node.textContent.split("\n");
      parts.forEach((part, index) => {
        if (index > 0) lines.push([]);
        if (part !== "") lines.at(-1).push([part, toneOf(node)]);
      });
    }
    return { head: card.querySelector(".set-preview__head")?.textContent, lines };
  });
  for (const { name, cards: want } of file.cases) assert.deepEqual(cards, want, name);
  assert.match(css, /^\.set-preview__span\[data-tone="bold"\]\{color:var\(--fg\);font-weight:var\(--weight-strong\)\}$/m, "the name span is fg at weight-strong");
  assert.match(css, /^\.set-preview__span\[data-tone="accent"\]\{color:var\(--rail\)\}$/m, "the dot span is the accent");
  // weight-strong is the weight 600 of the design's b.
  const scale = JSON.parse(readFileSync(fileURLToPath(new URL("../workbench.json", import.meta.url)), "utf8")).scale;
  assert.equal(scale.weight.strong, 600);
});
