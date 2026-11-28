// The count line of Browse shows the catalog rows that the filter keeps, as the design draws it: `<matched>개 / <N>` while a filter applies,
// and `<N>개` without one (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { browseCountLine } from "../settings-plugins.js";

test("the count line shows the matched rows over the catalog while a filter applies", () => {
  assert.equal(browseCountLine(35, 35, true), "35개 / 35", "the filtered count line is not the matched rows over the catalog");
});

test("the count line shows the catalog count without a filter", () => {
  assert.equal(browseCountLine(35, 35, false), "35개", "the unfiltered count line is not the catalog count");
});
