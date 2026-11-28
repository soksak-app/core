// The published contract cases of the plugin API are the cases of the core specification: each published folder holds the same files
// with the same bytes as its folder in docs/spec/cases, and no other file (docs/spec/cases/sidecars, docs/spec/cases/layout).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

// Each pair is [published folder of this package, case folder of the specification], both relative to the repository root.
const PUBLISHED = [
  ["packages/plugin-api/contract/sidecars", "docs/spec/cases/sidecars"],
  ["packages/plugin-api/contract/layout", "docs/spec/cases/layout"],
];

function filesOf(folder) {
  return readdirSync(new URL(`../../../${folder}/`, import.meta.url), { withFileTypes: true })
    .map((entry) => {
      assert.ok(entry.isFile(), `${folder}/${entry.name} must be a regular file`);
      return entry.name;
    })
    .sort();
}

for (const [published, source] of PUBLISHED) {
  test(`the published ${published} holds the files of ${source} with the same bytes`, () => {
    const sourceFiles = filesOf(source);
    assert.deepEqual(filesOf(published), sourceFiles, "the published files differ from the case files of the specification");
    for (const name of sourceFiles) {
      const expected = readFileSync(new URL(`../../../${source}/${name}`, import.meta.url));
      const actual = readFileSync(new URL(`../../../${published}/${name}`, import.meta.url));
      assert.ok(expected.equals(actual), `${published}/${name} differs from ${source}/${name}`);
    }
  });
}
