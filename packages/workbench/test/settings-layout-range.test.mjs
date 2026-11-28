// A stored value outside the declared range of its own slider is refused at load; a relation between valid values is not
// (docs/spec/settings.md#layout-values).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

test("a stored width outside the range of its own slider is refused at load", async () => {
  await assert.rejects(
    startSettingsTab(null, {
  wireCase: "settings-layout-range",
      project: "prj-a",
      setup: async () => ({ common: { sidebarWidth: 70 }, projects: [{ id: "prj-a", root: "/work/a", title: "a", spaces: [], settings: {} }] }),
    }),
    /settings\.json: Invalid setting sidebarWidth: 70 is not an integer from 80 to 800/,
  );
});
