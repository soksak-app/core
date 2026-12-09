// The converter of a part drawn by hand on the page into a spec draft (F1987-11): scripts/spec-from-page.mjs reads the CSS and the page
// code of a part of docs/spec/component-inventory.json and writes the component of docs/spec/components/<family>.json that the generator
// reads. Its truth is the spec of five parts converted by hand (fixtures/spec-from-page/truth.json): the draft of each matches its
// structure, its spacing, its color tokens, its sizes and its role, and names in its todo list what it did not convert.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertPart, matchRate, missingOf } from "../spec-from-page.mjs";

const TRUTH = JSON.parse(readFileSync(new URL("./fixtures/spec-from-page/truth.json", import.meta.url), "utf8"));

/**
 * The fields of a component that the test holds the draft to: the structure, the look, the role and the page class. The parameters and
 * the element name come from how callers use a part, which the page code shows only in part; the match rate counts them.
 */
const held = (component) => ({
  role: component.role,
  kind: component.parts.kind,
  parts: component.parts,
  look: component.look,
  modifiers: component.modifiers ?? [],
  page: component.targets.page,
});

for (const { component: truth } of TRUTH.parts) {
  test(`the draft of ${truth.name} matches its committed spec`, () => {
    const { component, todo } = convertPart(truth.name);
    assert.equal(component.name, truth.name);
    assert.equal(component.family, truth.family);
    assert.deepEqual(held(component), held(truth));
    assert.ok(Array.isArray(todo), "a draft carries its todo list");
    for (const item of todo) assert.match(item.kind, /^(gesture|state|conditional|generator|source)$/, JSON.stringify(item));
  });
}

test("the match rate counts the equal fields of the two components", () => {
  const truth = TRUTH.parts[1].component;
  assert.equal(matchRate(truth, truth).rate, 1);
  const other = { ...truth, look: { ...truth.look, gap: "u-9" } };
  const { rate, differ } = matchRate(other, truth);
  assert.ok(rate < 1);
  assert.deepEqual(differ, ["look.gap"]);
});

test("a part that the inventory does not list is refused", () => {
  assert.throws(() => convertPart("noSuchPart"), /noSuchPart/);
});

// The converter reads the placement of a part into the look keys of the generator: place and stage from position and its offsets,
// layer from z-index by the level of that number, and the tracks of a grid (F1987-14.07).
test("the draft places a part over its parent, stacks it by its named layer and lays its grid tracks", () => {
  const look = (name) => convertPart(name).component.look;
  const missing = (name) => missingOf(convertPart(name).todo);
  const placement = /look field for (position|z-index|inset|top|right|bottom|left|grid-template-columns)$|a grid of named tracks/;
  assert.deepEqual([look("closedHint").place, look("closedHint").layer], [{ anchor: "bottom-right", x: "u-8", y: "u-8" }, "rail"]);
  assert.deepEqual([look("sidebarEdge").place, look("sidebarEdge").layer], [{ anchor: "fill" }, "grip"]);
  assert.deepEqual([look("debugScrim").place, look("debugScrim").layer], [{ anchor: "fill", over: "window" }, "modal"]);
  assert.equal(look("cardBody").stage, true);
  assert.deepEqual(look("settingsSetEditor").columns, ["set-label-w", "fr"]);
  assert.deepEqual(look("debugFileActions").columns, ["dbg-act-w", "dbg-act-w", "dbg-act-w"]);
  assert.deepEqual(look("settingsThemeGrid").columns, [{ fill: "theme-swatch-min-w" }]);
  // minmax(0, metric) is a track of the metric that shrinks to nothing (F1987-14.13).
  assert.deepEqual(look("cardFrame").rows, [{ shrink: "head-h" }, "fr", { shrink: "foot-h" }]);
  for (const name of ["closedHint", "sidebarEdge", "debugScrim", "cardBody", "settingsSetEditor", "debugFileActions", "settingsThemeGrid"]) {
    assert.deepEqual(missing(name).filter((item) => placement.test(item)), [], name);
  }
  // A placement the model does not hold stays in the todo: a part that the caller places by inline offsets, and a sticky part.
  assert.ok(missing("pickerLayer").includes("look field for position"));
  assert.ok(missing("debugBar").includes("look field for position"));
});
