// The scope of a declared row or page has one term: `global`, the value that docs/spec/settings.md defines for a common-only setting
// (the declaration reader refuses another scope). The scope command value `common` is a different concept and is not checked here.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const declaration = JSON.parse(readFileSync(fileURLToPath(new URL("../workbench.json", import.meta.url)), "utf8"));

// Every row of the rows section and every item of the settingsPages section that declares a scope.
function scopedEntries(value, path = "") {
  const found = [];
  if (Array.isArray(value)) {
    value.forEach((item, index) => found.push(...scopedEntries(item, `${path}[${index}]`)));
  } else if (value !== null && typeof value === "object") {
    if ("scope" in value) found.push({ path, scope: value.scope });
    for (const [key, child] of Object.entries(value)) found.push(...scopedEntries(child, `${path}/${key}`));
  }
  return found;
}

test("every declared row and page names a common-only setting with the scope global", () => {
  const entries = scopedEntries(declaration);
  assert.ok(entries.length > 0, "the declaration has scoped rows");
  const wrong = entries.filter((entry) => entry.scope !== "global").map((entry) => `${entry.path}: ${entry.scope}`);
  assert.deepEqual(wrong, [], "rows and pages must declare the scope global");
});
