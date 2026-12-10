// A part whose page target names a heading tag (h1 to h6) is a heading of that level on every host: the page draws the tag, mygo gives the
// row the heading role and its level, and gpuikit makes the row accessible as a heading of that level, as the title of a folding section
// (.set-group__name--fold, an h3) is on each host (docs/spec/host-parity.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

const title = (tag) => ({
  name: "sampleTitle",
  family: "settings",
  summary: "a sample title of a section",
  element: null,
  role: null,
  params: [{ name: "head", kind: "children" }],
  parts: { kind: "row", children: "head" },
  look: { direction: "column", width: "fill" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-title", tag } },
});

const written = (target, tag) => {
  const [component] = readSpec({ components: [title(tag)] }, DECLARATION);
  return writerOf(target)(component);
};

for (const level of [1, 2, 3, 4, 5, 6]) {
  test(`a row of the page tag h${level} is a heading of level ${level} on every host`, () => {
    assert.match(written("page", `h${level}`), new RegExp(`createElement\\("h${level}"\\)`));
    assert.match(written("mygo", `h${level}`), new RegExp(`\\.Role\\(ui\\.RoleHeading\\)\\.Level\\(${level}\\)`));
    const rust = written("gpuikit", `h${level}`);
    assert.match(rust, /crate::components::accessible\([\s\S]*"heading",/);
    assert.match(rust, new RegExp(`\\.aria_level\\(${level}\\)`));
  });
}

test("a row of another tag is no heading on any host", () => {
  assert.doesNotMatch(written("mygo", "div"), /RoleHeading/);
  assert.doesNotMatch(written("gpuikit", "div"), /"heading"/);
});
