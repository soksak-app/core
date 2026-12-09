// A machine without agent folders has no setup part: the agent page reads the empty list of parts and draws no part row and shows no
// error (docs/spec/settings.md#agents, docs/spec/cli.md#setup-parts). The host reply is the page-wire case setup-parts-empty-machine.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
let startSettingsTab, openSettingsTab;

/** Settles the reads and the draws that a command or the showing started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));

// One window for the file: the exposure registry is shared, so a second window in the same file would declare its entries twice.
const wire = selectPageWire("setup-parts-empty-machine");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs"));
wire.declareReply("setupState", { result: { parts: [] } });
const ctx = await startSettingsTab(null, { connect: false });
const { installSetupExposure } = await import("../setup-exposure.js");
const shown = [];
installSetupExposure({ showError: (text) => shown.push(text), changed: () => ctx.core.redrawSettings() });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "agents" });
await settled();
await settled();

test("the agent page reads the empty list of setup parts and keeps core.setup empty", async () => {
  assert.deepEqual(await ctx.status("core.setup"), { parts: [], running: null }, "the empty reply leaves no setup part");
});

test("the agent page draws no setup row and shows no error for an empty list of parts", async () => {
  const rows = ctx.document.querySelectorAll('[data-expose="core.settings-tab.status-row"]');
  assert.equal(rows.length, 0, "no setup row is drawn for a machine without agent folders");
  assert.deepEqual(shown, [], "an empty list of parts shows no error");
  await wire.finish();
});
