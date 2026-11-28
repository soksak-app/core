// Every when text of a workbench row of shortcuts.json has an entry in the web condition map, and the map holds no key that
// no workbench row states (docs/spec/exposure.md#keyboard-shortcuts). A row that a component runs has the entry never.
import assert from "node:assert/strict";
import test from "node:test";
import shortcutFile from "../shortcuts.json" with { type: "json" };
import { shortcutConditions } from "../shortcut-conditions.js";

const whens = new Set(shortcutFile.shortcuts.filter((row) => row.owner === "workbench").map((row) => row.when));

test("every when text of a workbench row has an entry in the web condition map", () => {
  const missing = [...whens].filter((when) => !Object.hasOwn(shortcutConditions, when));
  assert.deepEqual(missing, [], `the web condition map has no entry for: ${missing.join(" | ")}`);
});

test("the web condition map has no key that no workbench row states", () => {
  const extra = Object.keys(shortcutConditions).filter((key) => !whens.has(key));
  assert.deepEqual(extra, [], `the web condition map holds keys no workbench row states: ${extra.join(" | ")}`);
});
