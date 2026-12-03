// The look preview draws the two sample cards with the text of the design: each card has its name and its sample lines, as the design's
// miniPreview draws them (docs/design/settings-projects-plugins.html, docs/spec/settings.md#pages).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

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
  const cards = [...ctx.document.querySelectorAll(".set-preview__card")].map((card) => ({
    head: card.querySelector(".set-preview__head")?.textContent,
    body: card.querySelector(".set-preview__body")?.textContent,
  }));
  assert.deepEqual(cards, [
    { head: "터미널", body: "~/project1 $ sok status\n● 3 cards · 2 agents" },
    { head: "브라우저", body: "localhost:5173\n200 GET /settings" },
  ]);

  const bodies = [...ctx.document.querySelectorAll(".set-preview__body")];
  assert.equal(bodies.length, 2, "the preview has two sample bodies");
  const spans = bodies.map((body) => [...body.querySelectorAll("b, em")].map((span) => [span.localName, span.textContent]));
  assert.deepEqual(spans, [
    [["b", "~/project1"], ["em", "●"]],
    [["b", "200"]],
  ], "the name of the terminal line, its dot and the status of the browser line are the design's spans");
  assert.match(css, /\.set-preview__body b \{[^}]*color: var\(--fg\)[^}]*font-weight: 600/, "the name span is fg at weight 600");
  assert.match(css, /\.set-preview__body em \{[^}]*color: var\(--rail\)[^}]*font-style: normal/, "the dot span is the accent with a normal style");
});
