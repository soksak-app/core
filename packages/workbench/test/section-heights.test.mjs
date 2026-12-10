// The heights of the sections of a vertical list set are one model in every host: the page runs the shared cases of
// docs/spec/cases/layout/section-heights.json, as mygo and gpuikit run them (docs/spec/plugins.md#sections).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { sectionHeights } from "../section-heights.js";

const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layout/section-heights.json", import.meta.url), "utf8"));

for (const each of cases) {
  test(`section heights: ${each.name}`, () => {
    const heights = sectionHeights(each.sections, { least: each.least, caption: each.caption }, each.room);
    assert.equal(heights.length, each.heights.length);
    heights.forEach((height, at) => assert.ok(Math.abs(height - each.heights[at]) < 1e-3, `section ${at} is ${height}, not ${each.heights[at]}`));
  });
}
