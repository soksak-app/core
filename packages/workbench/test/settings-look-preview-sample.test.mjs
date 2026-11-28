// The look preview draws the two sample cards with the text of the design: each card has its name and its sample lines, as the design's
// miniPreview draws them (settings-36 11.html, docs/spec/settings.md#pages).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("the look preview draws the sample cards of the design", { timeout: 10000 }, async (t) => {
  const ctx = await startSettingsTab(t, {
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
});
