#!/usr/bin/env node
// The histogram of `node scripts/spec-from-page.mjs --all` (F1987-27): the count of each group and of each reason that the parts of group
// C wait for, most first, so that each change of the converter and the generator is measured.
//
//   node scripts/spec-from-page-histogram.mjs          the histogram of the hand parts of this checkout
//   node scripts/spec-from-page-histogram.mjs <file>   the histogram of a saved --all output
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** {groups: {A, B, C}, reasons: [[reason, count]]} of a sorted list of {group, missing?}. */
export function histogram(sorted) {
  const groups = { A: 0, B: 0, C: 0 };
  const reasons = new Map();
  for (const part of sorted) {
    groups[part.group] += 1;
    for (const reason of part.missing ?? []) reasons.set(reason, (reasons.get(reason) ?? 0) + 1);
  }
  return { groups, reasons: [...reasons].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])) };
}

/** The histogram as text: the groups on the first line, then each reason after its count. */
export function formatHistogram({ groups, reasons }) {
  return [`A ${groups.A} / B ${groups.B} / C ${groups.C}`, ...reasons.map(([reason, count]) => `${count} ${reason}`)].join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file] = process.argv.slice(2);
  const sorted = file === undefined ? (await import("./spec-from-page.mjs")).sortHandParts() : JSON.parse(readFileSync(file, "utf8"));
  console.log(formatHistogram(histogram(sorted)));
}
