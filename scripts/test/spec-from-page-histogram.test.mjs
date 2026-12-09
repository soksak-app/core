// The histogram of the converter sort (F1987-27): the count of each group and of each reason that a part of group C waits for, so that
// every change of the converter and the generator is measured by `node scripts/spec-from-page-histogram.mjs`.
import assert from "node:assert/strict";
import test from "node:test";
import { combinations, formatHistogram, histogram, ranking } from "../spec-from-page-histogram.mjs";

const sorted = [
  { name: "a", group: "A", todo: [] },
  { name: "b", group: "B", todo: [{ kind: "state" }] },
  { name: "c", group: "C", missing: ["x", "y"], todo: [] },
  { name: "d", group: "C", missing: ["x"], todo: [] },
];

test("histogram counts the groups and the reasons of group C, most first", () => {
  assert.deepEqual(histogram(sorted), { groups: { A: 1, B: 1, C: 2 }, reasons: [["x", 2], ["y", 1]] });
});

test("formatHistogram prints the groups, then one reason per line with its count", () => {
  assert.equal(formatHistogram(histogram(sorted)), "A 1 / B 1 / C 2\n2 x\n1 y");
});

test("combinations counts the parts of C by their exact set of reasons", () => {
  assert.deepEqual(combinations(sorted), [[["x"], 1], [["x", "y"], 1]]);
});

test("ranking fixes first the reason that turns the most parts A, then the next with the fixed ones", () => {
  assert.deepEqual(ranking(sorted), [["x", 1, 1], ["y", 1, 2]]);
});
