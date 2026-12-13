// The place of a menu by Floating UI 1.8.0, beside the rule of the crate (packages/placement/src/place.rs, F2190). Floating UI is a pinned
// development dependency and no part of a host: its answers for random boxes of a seed stand in docs/spec/cases/placement/place-floating.json,
// which tests/place_test.rs holds the rule to.
//
//   node packages/placement/floating/compare.mjs [--write] [--seed <n>] [--count <n>]
//
// Without --write the recorded rows are computed again from their seed, and a row that differs is printed.
import { readFileSync, writeFileSync } from "node:fs";
import { computePosition, flip, offset, shift, size } from "@floating-ui/core";
import { isProgram } from "../../../scripts/program.mjs";

export const RECORD = new URL("../../../docs/spec/cases/placement/place-floating.json", import.meta.url);

/** The box that Floating UI gives the input {anchor, size, window, align, gap, inside} of the rule. */
export async function floating({ anchor, size: natural, window, align, gap, inside }) {
  const box = { w: natural.w, h: natural.h };
  const platform = {
    getElementRects: () => ({ reference: { x: anchor.x, y: anchor.y, width: anchor.w, height: anchor.h }, floating: { x: 0, y: 0, width: box.w, height: box.h } }),
    getClippingRect: () => ({ x: 0, y: 0, width: window.w, height: window.h }),
    getDimensions: () => ({ width: box.w, height: box.h }),
  };
  const apply = ({ availableWidth, availableHeight }) => {
    box.w = Math.min(box.w, Math.max(0, availableWidth));
    box.h = Math.min(box.h, Math.max(0, availableHeight));
  };
  const { x, y } = await computePosition({}, {}, { platform, placement: `bottom-${align}`,
    middleware: [offset(gap), flip({ padding: inside, crossAxis: false, flipAlignment: false }), shift({ padding: inside }), size({ padding: inside, apply })] });
  return { x, y, w: box.w, h: box.h };
}

/** Random inputs of a seed: an anchor inside its window, and a menu that often has no room below, above or beside it. */
export function inputs(seed, count) {
  let state = seed;
  const below = (n) => {
    state = (state * 1103515245 + 12345) % 2147483648;
    return Math.floor((state / 2147483648) * n);
  };
  return Array.from({ length: count }, () => {
    const window = { w: 100 + below(1400), h: 100 + below(900) };
    const [w, h] = [below(80), below(40)];
    return { anchor: { x: below(window.w - w), y: below(window.h - h), w, h }, size: { w: 168 + below(213), h: 35 + below(446) }, window,
      align: below(2) === 1 ? "end" : "start", gap: 6, inside: below(2) === 1 ? 12 : 2 };
  });
}

/** One row of the record: the numbers of the input and of the box, in the order of columns. */
const COLUMNS = ["anchor.x", "anchor.y", "anchor.w", "anchor.h", "size.w", "size.h", "window.w", "window.h", "align", "gap", "inside", "x", "y", "w", "h"];
const row = ({ anchor, size: natural, window, align, gap, inside }, box) => [anchor.x, anchor.y, anchor.w, anchor.h, natural.w, natural.h, window.w, window.h, align, gap, inside, box.x, box.y, box.w, box.h];

/** The record of a seed. */
export async function record(seed, count) {
  const rows = [];
  for (const input of inputs(seed, count)) rows.push(row(input, await floating(input)));
  return { description: "The boxes that Floating UI 1.8.0 gives random menus of the seed (packages/placement/floating/compare.mjs), as rows of the columns.", seed, count, columns: COLUMNS, rows };
}

/** The record as the text of its file, one row a line. */
export const recordText = ({ rows, ...head }) => `${JSON.stringify(head).slice(0, -1)},"rows":[\n${rows.map((each) => JSON.stringify(each)).join(",\n")}\n]}\n`;

if (isProgram(import.meta.url)) {
  const argv = process.argv.slice(2);
  const number = (name, otherwise) => (argv.includes(name) ? Number(argv[argv.indexOf(name) + 1]) : otherwise);
  if (argv.includes("--write")) {
    // default: the seed and the count of the tracked record.
    const made = await record(number("--seed", 1), number("--count", 2000));
    writeFileSync(RECORD, recordText(made));
    console.log(`wrote ${made.count} rows of seed ${made.seed}`);
  } else {
    const held = JSON.parse(readFileSync(RECORD, "utf8"));
    const made = await record(held.seed, held.count);
    const different = held.rows.filter((each, index) => JSON.stringify(each) !== JSON.stringify(made.rows[index]));
    for (const each of different.slice(0, 10)) console.log(`differs: ${JSON.stringify(each)}`);
    console.log(`${held.count - different.length} of ${held.count} rows are those of Floating UI`);
    if (different.length > 0) process.exitCode = 1;
  }
}
