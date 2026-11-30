// The preview container of the look page is the whole group of the preview (docs/spec/settings.md#look).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

// The preview container is the whole group: it stands in its section without the box of the rows, and the group gap of the section is the
// one gap under it, as the native tab draws it (docs/spec/settings.md#look).
test("the look preview stands in its group without the box of the rows and keeps one group gap below", { timeout: 10000 }, async (t) => {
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
  const rule = css.match(/\.set-preview \{([^}]*)\}/)?.[1] ?? "";
  assert.doesNotMatch(rule, /margin/, "the preview takes no margin of its own beside the group gap");
});
