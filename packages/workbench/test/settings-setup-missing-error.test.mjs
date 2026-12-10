// A setup part that is missing shows the absent badge with the error tone and goes through the one error display path, which writes its
// record to the application log (docs/spec/settings.md#agents, docs/spec/exposure.md#error-presentation). A differing part is not an error.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
let startSettingsTab, openSettingsTab;

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

// One window for the file: the exposure registry is shared, so a second window in the same file would declare its entries twice.
const wire = selectPageWire("setup-parts-missing-error");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs"));
// The four setup parts: the command path and the MCP and hook registrations are missing, and the skill differs.
wire.declareReply("setupState", { result: { parts: [
  { part: "path", file: "/Users/person/.local/bin/sok", enabled: true, state: "missing", step: "", reason: "absent" },
  { part: "skill", file: "/Users/person/.claude/skills/soksak/SKILL.md", state: "missing", step: "/Applications/soksak.app/Contents/MacOS/sok skill install", reason: "differs" },
  { part: "mcp", file: "/Users/person/.claude.json", state: "missing", step: "/Applications/soksak.app/Contents/MacOS/sok mcp install", reason: "absent" },
  { part: "hook", file: "/Users/person/.claude/settings.json", state: "missing", step: "/Applications/soksak.app/Contents/MacOS/sok setup install hook", reason: "absent" },
] } });
const ctx = await startSettingsTab(null, { connect: false });
const { installSetupExposure } = await import("../setup-exposure.js");
installSetupExposure({ showError: () => {}, changed: () => ctx.core.redrawSettings() });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "agents" });
await settled();
await settled();

test("a missing setup part is drawn with the error badge 없음, and a differing part keeps its warning badge", async () => {
  const badges = [...ctx.document.querySelectorAll('[data-expose="core.settings-tab.status-row"] .set-badge')].map((badge) => [badge.textContent, badge.dataset.tone]);
  assert.deepEqual(badges, [["없음", "err"], ["다름", "warn"], ["없음", "err"], ["없음", "err"]], "the missing parts have the error tone and the differing skill keeps the warning tone");
});

test("a missing setup part shows no toast: its error is drawn in the inline form only", async () => {
  const { errorToasts } = await import("../shown-errors.js");
  assert.equal(errorToasts(ctx.document).newest(), null, "the inline form of a missing part shows no toast");
});

test("each missing setup part writes one error record `error: <where>: <text>` to the application log", async () => {
  const records = wire.calls.filter(({ name, payload }) => name === "log" && payload.action === "batch")
    .flatMap(({ payload }) => payload.events ?? [])
    .filter(({ event }) => event === "workbench.record.error")
    .map(({ fields }) => [fields.where, fields.text]);
  assert.deepEqual(records, [
    ["setup:path:/Users/person/.local/bin/sok", "명령 경로 없음"],
    ["setup:mcp:/Users/person/.claude.json", "MCP 등록 없음"],
    ["setup:hook:/Users/person/.claude/settings.json", "훅 없음"],
  ], "each missing part writes one error record and the differing skill writes none");
  await wire.finish();
});
