// A modifier of a choice parameter draws its look on the page through the data attribute that the factory sets with dataset, and dataset
// writes a camelCase name as its kebab-case attribute (`el.dataset.textSize` writes `data-text-size`). The rule of the modifier names
// that attribute, so genericText draws the caption size and the strong weight of a spec surface on the page as mygo and gpuikit do
// (#F2181). The test runs the page writers on the spec of genericText; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writers = (target) => generator.TARGETS.filter((entry) => entry.target === target).map((entry) => entry.write);
const genericText = () => {
  const spec = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/generic.json"), "utf8"));
  return generator.readSpec(spec, DECLARATION).find((component) => component.name === "genericText");
};

test("the page rule of a camelCase choice modifier names the kebab-case attribute that dataset sets", () => {
  const [factory, rules] = writers("page").map((write) => write(genericText()));
  assert.match(factory, /el\.dataset\.textSize = textSize;/);
  assert.match(factory, /el\.dataset\.textWeight = textWeight;/);
  assert.match(rules, /\.spec-text\[data-text-size="caption"\]\{font-size:var\(--size-caption\)\}/);
  assert.match(rules, /\.spec-text\[data-text-weight="strong"\]\{font-weight:var\(--weight-strong\)\}/);
  assert.doesNotMatch(rules, /data-textSize|data-textWeight/);
});
