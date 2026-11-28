// The debug switch of the diagnostics page shows the status core.diagnostics, which is true when the trace of the performance and every
// log class are on. The switch runs core.settings.debug and is declared with that status as its source (docs/spec/settings.md#diagnostic-switch).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const exposure = JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8"));
const core = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

const ctx = await startSettingsTab(null, {
  wireCase: "settings-diagnostics-status",
  project: "fixture",
  setup: async () => ({ common: {}, projects: [{ id: "fixture", root: "/fixture", title: "fixture", spaces: [], settings: {} }] }),
});

test("the status core.diagnostics is declared as a boolean", () => {
  const status = exposure.exposes.status.find((item) => item.name === "core.diagnostics");
  assert.ok(status, "core.diagnostics is not declared in exposure.json");
  assert.equal(status.schema?.type, "boolean");
});

test("the debug switch of the diagnostics page is declared with the command and the status as its source", () => {
  const page = core.settingsPages.find((item) => item.id === "diag");
  const item = page.sections[0].items[0];
  assert.equal(item.component, "Toggle");
  assert.equal(item.command, "core.settings.debug");
  assert.equal(item.source, "core.diagnostics");
});

test("the debug switch shows the value of core.diagnostics after the command turns the trace on and off", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "diag" });
  const switchOf = () => document.querySelector('[data-expose="core.settings-tab.debug"]');
  await ctx.run("core.settings.debug", { on: true });
  assert.equal(await ctx.status("core.diagnostics"), true, "the status does not follow the trace being on");
  assert.equal(switchOf().getAttribute("aria-checked"), "true", "the switch does not show the status");
  await ctx.run("core.settings.debug", { on: false });
  assert.equal(await ctx.status("core.diagnostics"), false, "the status does not follow the trace being off");
  assert.equal(switchOf().getAttribute("aria-checked"), "false", "the switch does not show the status");
});
