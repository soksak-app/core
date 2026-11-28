// A settings tab start names its page-wire case by its test: a test that starts its own window has the case of its name, and a window
// that a module starts for its file has the case of the file, so no case serves two files (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { settingsStartCase } from "./support/settings-tab-window.mjs";

test("a settings start of a test names its case by the test name", () => {
  assert.equal(settingsStartCase({ name: "Two Starts, One Case" }), "settings-start-two-starts-one-case");
});

test("a settings start with no test context names its case by the file that starts it", () => {
  assert.equal(settingsStartCase(null), "settings-start-settings-start-case");
});
