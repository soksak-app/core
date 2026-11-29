// The look page reports its mode control in the status of the settings tab as a Select with its options and its command, so a reader
// sets the mode by running the command with a value (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-mode-select-status" });

test("the look page reports the mode Select with its options and its command", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const { controls } = await ctx.status("core.settings-tab");
  const mode = controls.filter((control) => control.key === "mode");
  const select = mode.find((control) => control.name === "core.settings-tab.choice");
  assert.deepEqual({ options: select?.options, command: select?.command }, { options: ["dark", "light", "system"],
    command: { name: "core.settings.change", params: { key: "mode", scope: "common" } } }, JSON.stringify(mode));
});
