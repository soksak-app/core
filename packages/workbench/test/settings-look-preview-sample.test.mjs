// The shared cases of the look preview (docs/spec/cases/settings-look-preview.json, docs/spec/settings.md#look) run against the look page:
// each card of a case is drawn with its name and its lines, and each span of a line is a text node in the body color, a b in fg at weight
// 600 or an em in the rail accent, as the design's miniPreview draws them (docs/design/settings-projects-plugins.html).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const file = JSON.parse(readFileSync(fileURLToPath(new URL("../../../docs/spec/cases/settings-look-preview.json", import.meta.url)), "utf8"));
/** The tone of a span of the case for the element of a span of the body: b is bold, em is accent and a text node is plain. */
const TONES = { b: "bold", em: "accent", "#text": "plain" };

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
        if (part !== "") lines.at(-1).push([part, TONES[node.nodeName.toLowerCase()] ?? node.nodeName]);
      });
    }
    return { head: card.querySelector(".set-preview__head")?.textContent, lines };
  });
  for (const { name, cards: want } of file.cases) assert.deepEqual(cards, want, name);
  assert.match(css, /\.set-preview__body b \{[^}]*color: var\(--fg\)[^}]*font-weight: 600/, "the name span is fg at weight 600");
  assert.match(css, /\.set-preview__body em \{[^}]*color: var\(--rail\)[^}]*font-style: normal/, "the dot span is the accent with a normal style");
});
