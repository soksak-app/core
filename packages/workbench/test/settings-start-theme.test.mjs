// A settings tab that starts with connected settings sends the host theme and the menu language at start, so the host holds the theme of
// the page before a view exists (docs/spec/native-surfaces.md#view-surfaces). The start case settings-start expects both calls; the test
// fails when the page does not play them, because the page-wire reader reports the steps that the start did not play.
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

test("a start with the default settings sends the host theme and the menu language", async (t) => {
  await startSettingsTab(t);
});
