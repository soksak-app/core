// The language of the application menu is one common setting, and its row in docs/spec/settings.md states the control, the choices and the scope
// that workbench.json declares (docs/spec/settings.md#values, F1217-17-17 and F1217-17-18).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

/** The declaration file, read by each test so that a missing file fails the tests that need it. */
const declared = () => JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

/** The row of the setting key on its settings page. */
const languageItem = () => declared().settingsPages
  .flatMap((page) => page.sections)
  .flatMap((section) => section.items)
  .find((item) => item.key === "language");

test("the language of the application menu is a global setting, which no project overrides", () => {
  assert.equal(languageItem().scope, "global");
});

test("the 언어 row of the 동작 table states the declared control, its choices and the common scope", () => {
  const spec = readFileSync(new URL("../../../docs/spec/settings.md", import.meta.url), "utf8");
  const row = spec.split("\n").find((line) => line.startsWith("| `언어` |"));
  assert.ok(row, "docs/spec/settings.md has no 언어 row in the 동작 table");
  const [, , control, choices, , scope] = row.split("|").map((cell) => cell.trim());
  const item = languageItem();
  assert.equal(control, "Select");
  assert.deepEqual([...choices.matchAll(/\(`([^`]+)`\)/g)].map((match) => match[1]), item.values.map((value) => value.value));
  assert.equal(scope, "global setting");
});
