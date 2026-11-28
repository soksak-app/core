// The smallest width of a content card follows the declared chrome metrics and the widest declared theme border
// (docs/spec/groups.md#minimum-size). Each row changes one metric and expects the minimum that the rule gives for it.
import assert from "node:assert/strict";
import test from "node:test";
import { CHROME, THEME_BORDER_WIDTHS } from "../chrome-metrics.js";
import { minimumCardWidth } from "../head-fit.js";

test("the minimum card width follows each declared metric in a table", () => {
  const borders = [1, 2];
  const rows = [
    { name: "the declared metrics", change: {}, want: 127 },
    { name: "a wider head padding", change: { "card-head-pad": "12px" }, want: 131 },
    { name: "a wider head gap", change: { "card-head-gap": "10px" }, want: 133 },
    { name: "a wider button", change: { "card-button": "24px" }, want: 135 },
    { name: "a wider grab width", change: { "tab-grab-w": "40px" }, want: 135 },
    { name: "a wider accent dot", change: { "card-head-dot": "9px" }, want: 129 },
  ];
  const mismatches = [];
  for (const row of rows) {
    const got = minimumCardWidth({ ...CHROME, ...row.change }, borders);
    if (got !== row.want) mismatches.push(`${row.name}: ${got}, want ${row.want}`);
  }
  assert.deepEqual(mismatches, []);
});

test("the minimum card width takes the widest declared theme border", () => {
  assert.equal(minimumCardWidth(CHROME, [1]), 125);
  assert.equal(minimumCardWidth(CHROME, THEME_BORDER_WIDTHS), 127);
});

test("a declared metric that is not a length is refused by name", () => {
  assert.throws(() => minimumCardWidth({ ...CHROME, "tab-grab-w": "auto" }, [1]), /chrome metric tab-grab-w is not a length/);
  assert.throws(() => minimumCardWidth(CHROME, []), /theme border widths must be lengths/);
});
