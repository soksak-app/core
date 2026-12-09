// The summary of the agent group shows the warning icon beside its count (docs/spec/settings.md#agents).
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
let startSettingsTab, openSettingsTab;

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("the summary of the agent group is a warn badge with the warning icon", { timeout: 10000 }, async (t) => {
  const wire = selectPageWire("settings-agents-summary");
  // The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
  ({ startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs"));
  // The four parts of the agent setup are missing or differ, so the summary counts all four.
  wire.declareReply("setupState", { result: { parts: [
    { part: "path", file: "/Users/person/.local/bin/sok", enabled: true, state: "missing", step: "", reason: "absent" },
    { part: "skill", file: "/Users/person/.claude/skills/soksak/SKILL.md", state: "missing", step: "/Applications/soksak.app/Contents/MacOS/sok skill install", reason: "differs" },
    { part: "mcp", file: "/Users/person/.claude.json", state: "missing", step: "/Applications/soksak.app/Contents/MacOS/sok mcp install", reason: "absent" },
    { part: "hook", file: "/Users/person/.claude/settings.json", state: "missing", step: "/Applications/soksak.app/Contents/MacOS/sok setup install hook", reason: "absent" },
  ] } });
  const ctx = await startSettingsTab(t, { connect: false });
  const { installSetupExposure } = await import("../setup-exposure.js");
  installSetupExposure({ showError: () => {}, changed: () => ctx.core.redrawSettings() });
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "agents" });
  await settled();
  await settled();
  const summary = ctx.document.querySelector(".set-actions .set-badge[data-tone=\"warn\"]");
  assert.equal(summary?.textContent, "4개 중 4개가 다름", "the summary shows the count of the parts that differ or are missing");
  const icon = summary.querySelector("svg");
  assert.ok(icon, "the summary badge has the warning icon");
  assert.deepEqual([icon.getAttribute("width"), icon.getAttribute("height"), icon.getAttribute("viewBox")], ["16", "16", "0 0 16 16"], "the icon is the 16-point badge icon");
});
