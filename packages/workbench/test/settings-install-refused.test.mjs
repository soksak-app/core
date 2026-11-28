// A host call of the settings start that the host refuses is shown on the error display under its place, not left as an unhandled
// rejection (docs/spec/exposure.md#error-presentation). The refusal is the named page-wire case of the start.
import assert from "node:assert/strict";
import { test } from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

// The refused answer reaches the page after the start returns, so the test waits for the page's pending turns to finish.
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("a refused theme call of the start is shown on the error display under settings theme", { timeout: 20000 }, async (t) => {
  // The error display is imported after the start selects the host: host.js reads the host when it is imported.
  await startSettingsTab(t, { start: "settings-theme-refused-start" });
  const { errorToasts } = await import("../shown-errors.js");
  await settled();
  assert.equal(errorToasts(document).text("settings theme"), "host setTheme failed: Error: theme setter refused");
});
