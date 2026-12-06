// The preview container of the look page is the whole group of the preview (docs/spec/settings.md#look).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

// The preview container is the whole group: it stands in its section without the box of the rows, and the group gap of the section is the
// one gap under it, as the native tab draws it. The group draws no title, and its label is the accessible name of the preview box, as the
// design's miniPreview gives it (docs/spec/settings.md#look).
test("the look preview stands in its group without the box of the rows or a title, is named by its label and keeps one group gap below", { timeout: 10000 }, async (t) => {
  const css = readFileSync(fileURLToPath(new URL("../settings.css", import.meta.url)), "utf8");
  const ctx = await startSettingsTab(t, {
    wireCase: "settings-look-preview-sample-group",
    project: "fixture",
    setup: async () => ({ common: {}, projects: [{ id: "fixture", root: "/fixture", title: "fixture", spaces: [], settings: {} }] }),
  });
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await settled();
  await settled();
  const preview = ctx.document.querySelector(".set-preview");
  assert.ok(preview, "the look page draws the preview");
  assert.equal(preview.parentElement.classList.contains("set-group"), true, `the preview stands in ${preview.parentElement.className}`);
  assert.equal(preview.parentElement.querySelector(".set-group__name"), null, "the group of the preview draws no title");
  assert.equal(preview.getAttribute("aria-label"), "미리보기", "the preview box takes the label of its group as its accessible name");
  const rule = css.match(/\.set-preview \{([^}]*)\}/)?.[1] ?? "";
  assert.doesNotMatch(rule, /margin/, "the preview takes no margin of its own beside the group gap");
});
