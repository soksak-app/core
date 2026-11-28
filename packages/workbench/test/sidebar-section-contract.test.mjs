// Checks that the core contract of a sidebar section has no fold, size or action command: a section is a caption and its
// items, and a sidebar has no divider (docs/spec/plugins.md#sections).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";

const core = JSON.parse(readFileSync(fileURLToPath(import.meta.resolve("@soksak/plugin-api/core-exposure.json")), "utf8"));
const names = Object.values(core).flat();

test("the core exposure declares no section fold, size or action", () => {
  for (const name of ["core.sidebar.section.fold", "core.sidebar.section.size", "core.sidebar.section.action"]) {
    assert.equal(names.includes(name), false, name);
  }
});
