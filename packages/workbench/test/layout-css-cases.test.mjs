// The layout engine against Chrome and its own contract (packages/layout/css/README.md, F2183): the module of the page in Node and the
// native crate give each case the rects of Chrome within a step of its grid, and give one another the same bytes. Random trees of a stored
// seed hold the properties of every input. A random tree that fails is reduced, and the failure prints the case for cases/found.json. This
// test spawns cargo and Chrome.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";
import { caseFiles, readCases } from "../../layout/css/cases.mjs";
import { measureFine } from "../../layout/css/chrome.mjs";
import { differences, inputText, nativeAnswers, wasmSolver } from "../../layout/css/engines.mjs";
import { randomCases, reduced } from "../../layout/css/random.mjs";

const SEED = 2183;
const COUNT = 1000;

const solve = await wasmSolver(readFileSync(layoutWasm()));
const { refused } = JSON.parse(readFileSync(new URL("../../layout/css/refused.json", import.meta.url), "utf8"));
const random = randomCases(SEED, COUNT);

/** The failures as one text: how many of how many, and the first of them. */
const summary = (failures, all) => `${failures.length} of ${all} fail\n${failures.slice(0, 40).join("\n")}`;
/** Fails with the failures of the random trees for which holds gives a text, the first one reduced to its least case. */
async function holdRandom(holds) {
  const failures = random.map((each) => [each, holds(each)]).filter(([, text]) => text !== null);
  if (failures.length === 0) return;
  const least = await reduced(failures[0][0], (smaller) => smaller.map((each) => holds(each) !== null));
  assert.fail(`${summary(failures.map(([each, text]) => `${each.name}: ${text}`), random.length)}\nthe least case of ${least.name}, ${holds(least)}:\n${inputText(least)}`);
}

/** The texts of answers that are the same bytes; an answer that refuses its input is no answer to compare. */
const sameAnswer = (a, b) => a === b && JSON.parse(a).error === undefined;

for (const name of caseFiles()) {
  const { cases } = readCases(name);
  test(`${name}: the module gives the rects of Chrome`, () => {
    const failures = cases.map((each) => [each.name, differences(each, solve(inputText(each)))]).filter(([, found]) => found.length > 0);
    assert.equal(failures.length, 0, summary(failures.map(([each, found]) => `${each}: ${found.slice(0, 3).join("; ")}`), cases.length));
  });

  test(`${name}: the native crate gives the bytes of the module`, () => {
    const texts = cases.map(inputText);
    const answers = nativeAnswers(texts);
    const failures = cases.filter((_, index) => !sameAnswer(answers[index], solve(texts[index]))).map((each) => each.name);
    assert.equal(failures.length, 0, summary(failures, cases.length));
  });
}

test("each refused input is refused by the module and the native crate with the name of its fault", () => {
  const texts = refused.map((each) => each.input);
  const native = nativeAnswers(texts);
  const failures = refused.flatMap(({ name, input, says }, index) => {
    const answer = solve(input);
    if (answer !== native[index]) return [`${name}: the module says ${answer}, the native crate ${native[index]}`];
    const { error } = JSON.parse(answer);
    if (error === undefined) return [`${name}: accepted`];
    const missing = says.filter((word) => !error.includes(word));
    return missing.length > 0 ? [`${name}: "${error}" does not name ${missing.join(", ")}`] : [];
  });
  assert.equal(failures.length, 0, summary(failures, refused.length));
});

test("the random trees are accepted", () => holdRandom((each) => JSON.parse(solve(inputText(each))).error ?? null));

test("a random tree gives the same bytes again, after other trees", () => {
  const first = random.map((each) => solve(inputText(each)));
  const again = random.toReversed().map((each) => solve(inputText(each))).toReversed();
  const failures = random.filter((_, index) => !sameAnswer(first[index], again[index])).map((each) => each.name);
  assert.equal(failures.length, 0, summary(failures, random.length));
});

test("the native crate gives the bytes of the module for each random tree", () => {
  const texts = random.map(inputText);
  const answers = nativeAnswers(texts);
  const failures = random.filter((_, index) => !sameAnswer(answers[index], solve(texts[index]))).map((each) => each.name);
  assert.equal(failures.length, 0, summary(failures, random.length));
});

/** value with the keys of each object in the reverse order. */
const reversed = (value) => (Array.isArray(value) ? value.map(reversed)
  : value !== null && typeof value === "object" ? Object.fromEntries(Object.entries(value).reverse().map(([key, held]) => [key, reversed(held)])) : value);

test("the order of the keys of a random tree changes no byte", () => holdRandom((each) => {
  const { tree, seat, measure } = each;
  return sameAnswer(solve(JSON.stringify(reversed({ tree, seat, measure }))), solve(inputText(each))) ? null : "another answer, or none";
}));

/** The tree of a case with each node at its rect of an answer: an absolute box of that place and size in the box of its holder. */
function placed(node, rects, holder) {
  const rect = rects[node.id];
  const border = (held, side) => held?.style[`border-${side}-width`] ?? 0;
  const at = holder === null ? { x: 0, y: 0 } : rects[holder.id];
  const borders = Object.fromEntries(Object.entries(node.style).filter(([property]) => property.startsWith("border-")));
  const style = { display: "flex", "box-sizing": "border-box", position: holder === null ? "relative" : "absolute", ...borders, width: rect.w, height: rect.h,
    ...(holder === null ? {} : { left: rect.x - at.x - border(holder, "left"), top: rect.y - at.y - border(holder, "top") }) };
  const children = (node.children ?? []).filter((child) => rects[child.id] !== undefined).map((child) => placed(child, rects, node));
  return { id: node.id, style, ...(children.length > 0 ? { children } : {}) };
}

test("the answer of a random tree fed back changes no rect", () => holdRandom((each) => {
  const answer = JSON.parse(solve(inputText(each)));
  if (answer.error !== undefined) return answer.error;
  const { rects } = answer;
  if (rects[each.tree.id] === undefined) return null;
  const again = JSON.parse(solve(JSON.stringify({ tree: placed(each.tree, rects, null), seat: each.seat, measure: {} })));
  if (again.error !== undefined) return again.error;
  for (const [id, rect] of Object.entries(rects)) {
    for (const key of ["x", "y", "w", "h"]) {
      // A place is the sum of the places of its holders, whose difference is rounded to 32 bits once more on its way back.
      const most = key === "w" || key === "h" ? 0 : Math.max(...Object.values(rects).map((held) => Math.abs(held[key]))) * 2 ** -22;
      if (!(Math.abs(again.rects[id]?.[key] - rect[key]) <= most)) return `${id} ${key} ${rect[key]}, fed back ${again.rects[id]?.[key]}`;
    }
  }
  return null;
}));

test("the module gives each random tree the rects of Chrome", async () => {
  const apart = async (cases) => {
    const answers = await measureFine(cases);
    return cases.map((each, index) => differences(answers[index], solve(inputText(each))));
  };
  const found = await apart(random);
  const failures = random.map((each, index) => [each, found[index]]).filter(([, texts]) => texts.length > 0);
  if (failures.length === 0) return;
  const least = await reduced(failures[0][0], async (smaller) => (await apart(smaller)).map((texts) => texts.length > 0));
  const [texts] = await apart([least]);
  assert.fail(`${summary(failures.map(([each, all]) => `${each.name}: ${all.slice(0, 2).join("; ")}`), random.length)}\nthe least case of ${least.name}, ${texts.join("; ")}:\n${inputText(least)}`);
});
