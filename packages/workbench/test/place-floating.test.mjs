// The recorded answers of Floating UI 1.8.0 for the place of a menu (docs/spec/cases/placement/place-floating.json, F2190): they come from
// their seed again, and they hold the situations that the rule decides. packages/placement/tests/place_test.rs holds the crate to them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { RECORD, record, recordText } from "../../placement/floating/compare.mjs";

const text = readFileSync(RECORD, "utf8");
const held = JSON.parse(text);

test("the record is what Floating UI gives the boxes of its seed", async () => {
  assert.equal(recordText(await record(held.seed, held.count)), text);
});

test("the record holds menus below, above, cut and moved beside their anchor", () => {
  const rows = held.rows.map((row) => Object.fromEntries(held.columns.map((name, index) => [name, row[index]])));
  const count = (is) => rows.filter(is).length;
  const aligned = (row) => (row.align === "end" ? row["anchor.x"] + row["anchor.w"] - row.w : row["anchor.x"]);
  for (const [name, is] of [["below", (row) => row.y > row["anchor.y"]], ["above", (row) => row.y < row["anchor.y"]], ["cut in height", (row) => row.h < row["size.h"]],
    ["cut in width", (row) => row.w < row["size.w"]], ["moved", (row) => row.x !== aligned(row)]]) assert.ok(count(is) >= 100, `${count(is)} rows are ${name}`);
});
