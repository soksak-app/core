// The folder caption of the project scope shows the whole path inside the width of the pane: a line breaks after a space, a hyphen and a
// path separator, and a name wider than the line breaks at the end of the line (docs/spec/settings.md#page-head). The caption is never
// shortened, and the other captions keep their line breaking.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ROOT = "/Users/someone/work-tree/a b/name\\with/" + "abcdefgh".repeat(14);
const ctx = await startSettingsTab(null, {
  wireCase: "settings-folder-caption",
  project: "fixture",
  setup: async () => ({ common: {}, projects: [{ id: "fixture", root: ROOT, title: "fixture", spaces: [], settings: {} }] }),
});

test("the folder caption shows the whole path with a break after each space, hyphen and separator", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  const folder = document.querySelector('[data-expose="core.settings-tab.folder"]');
  assert.ok(folder, "the project scope has no element core.settings-tab.folder");
  assert.equal(folder.textContent, ROOT, "the caption does not show the whole path");
  const breaks = [...folder.childNodes].map((node, index) => (node.nodeName === "WBR" ? folder.childNodes[index - 1]?.textContent.at(-1) : null))
    .filter((text) => text !== null);
  const wanted = [...ROOT].filter((char) => char === "/" || char === "\\" || char === "-" || char === " ");
  assert.deepEqual(breaks, wanted, `the caption breaks after ${JSON.stringify(breaks)}`);
});

test("the caption breaks a name wider than the line and is never shortened or cut off", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const rule = (selector) => css.match(new RegExp(`(?:^|\\})\\s*${selector.replace(".", "\\.")}\\s*\\{([^}]*)\\}`, "m"))?.[1];
  const own = rule(".set-folder");
  assert.ok(own, "settings.css has no rule .set-folder");
  assert.match(own, /overflow-wrap:\s*anywhere/, "a name wider than the line does not break at the end of the line");
  assert.doesNotMatch(own, /white-space|text-overflow|overflow:/, "the caption is shortened, kept on one line or cut off");
});

// A path of the settings tab is the path of the design (.ln-path, .integ-p): the class set-path, whose rule gives the UI mono font at
// set-text-xs in the muted color and stands after .set-caption, so the folder caption takes it (docs/spec/settings.md#page-head).
test("the folder caption and the path of the folder control are the path of the design", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.scope", { scope: "project" });
  const caption = document.querySelector('[data-expose="core.settings-tab.folder"]');
  // The caption is the generated settingsHeadFolder, whose own rule .set-folder is the path look: the UI mono font at set-text-xs, muted.
  assert.ok(caption.classList.contains("set-folder"), `the folder caption is ${caption.className}`);
  const css0 = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const caption0 = css0.match(/(?:^|\})\s*\.set-folder\s*\{([^}]*)\}/m)?.[1];
  assert.match(caption0, /font-family:\s*var\(--ui-mono-font\)/);
  assert.match(caption0, /font-size:\s*var\(--set-text-xs\)/);
  assert.match(caption0, /color:\s*var\(--muted\)/);
  await ctx.run("core.settings-tab.scope", { scope: "common" });
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const row = document.querySelector('.set-row[data-row="projectsFolder"]');
  assert.ok(row, "the workspace page has no folder row");
  const path = row.querySelector(".set-folder-control > span");
  assert.ok(path?.classList.contains("set-path"), `the path of the folder control is ${path?.className}`);
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const at = (selector) => css.search(new RegExp(`(?:^|\\})\\s*${selector.replace(".", "\\.")}\\s*\\{`, "m"));
  const own = css.match(/(?:^|\})\s*\.set-path\s*\{([^}]*)\}/m)?.[1];
  assert.ok(own, "settings.css has no rule .set-path");
  assert.match(own, /font-family:\s*var\(--ui-mono-font\)/);
  assert.match(own, /font-size:\s*var\(--set-text-xs\)/);
  assert.match(own, /color:\s*var\(--muted\)/);
  assert.ok(at(".set-path") > at(".set-caption"), "the rule .set-path stands before .set-caption, which then sets the size of the caption");
});
