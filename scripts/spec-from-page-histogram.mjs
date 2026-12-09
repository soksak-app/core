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

/** The count of the parts of group C by the exact set of their reasons, most first: [[reasons, count]]. */
export function combinations(sorted) {
  const sets = new Map();
  for (const part of sorted) {
    if (part.group !== "C") continue;
    const key = JSON.stringify([...new Set(part.missing ?? [])].sort());
    sets.set(key, (sets.get(key) ?? 0) + 1);
  }
  return [...sets].map(([key, count]) => [JSON.parse(key), count]).sort((a, b) => b[1] - a[1] || a[0].length - b[0].length || a[0].join().localeCompare(b[0].join()));
}

/**
 * The greedy order of the reasons to fix: each step takes the reason whose fix turns the most parts of group C into A together with the
 * reasons fixed before it (a part turns A when every reason of it is fixed); ties go to the reason more parts wait for. Steps that turn no
 * part stop the ranking. Returns [[reason, parts turned, parts turned so far]].
 */
export function ranking(sorted) {
  const parts = sorted.filter((part) => part.group === "C").map((part) => new Set(part.missing ?? []));
  const fixed = new Set();
  const done = new Set();
  const steps = [];
  for (;;) {
    let best = null;
    for (const reason of new Set(parts.flatMap((reasons) => [...reasons]))) {
      if (fixed.has(reason)) continue;
      const turned = parts.filter((reasons, at) => !done.has(at) && [...reasons].every((each) => each === reason || fixed.has(each))).length;
      const waiting = parts.filter((reasons) => reasons.has(reason)).length;
      if (best === null || turned > best.turned || (turned === best.turned && waiting > best.waiting)) best = { reason, turned, waiting };
    }
    if (best === null || best.turned === 0) break;
    fixed.add(best.reason);
    parts.forEach((reasons, at) => { if ([...reasons].every((each) => fixed.has(each))) done.add(at); });
    steps.push([best.reason, best.turned, done.size]);
  }
  return steps;
}

/** The histogram as text: the groups on the first line, then each reason after its count. */
export function formatHistogram({ groups, reasons }) {
  return [`A ${groups.A} / B ${groups.B} / C ${groups.C}`, ...reasons.map(([reason, count]) => `${count} ${reason}`)].join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [file] = process.argv.slice(2);
  const sorted = file === undefined ? (await import("./spec-from-page.mjs")).sortHandParts() : JSON.parse(readFileSync(file, "utf8"));
  console.log(formatHistogram(histogram(sorted)));
  console.log("\n# reason sets of group C (parts blocked by exactly that set)");
  for (const [reasons, count] of combinations(sorted)) console.log(`${count} ${reasons.join(" + ")}`);
  console.log("\n# greedy ranking: fix reason -> parts that turn A (total)");
  for (const [reason, turned, total] of ranking(sorted)) console.log(`${reason} -> ${turned} (${total})`);
}
