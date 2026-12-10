// The converter of a part drawn by hand on the page into a spec draft (F1987-11): scripts/spec-from-page.mjs reads the CSS and the page
// code of a part of docs/spec/component-inventory.json and writes the component of docs/spec/components/<family>.json that the generator
// reads. Its truth is the spec of five parts converted by hand (fixtures/spec-from-page/truth.json): the draft of each matches its
// structure, its spacing, its color tokens, its sizes and its role, and names in its todo list what it did not convert.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertPart, cssRules, matchRate, missingOf } from "../spec-from-page.mjs";

// The page as it drew the five parts by hand, before the generator wrote them (integrate/batch-2-F1987 at 8f202e6289): the converter reads
// hand code, and the truth is the spec that was written from it.
const HAND = "8f202e6289";
const readHand = (path) => execFileSync("git", ["show", `${HAND}:${path}`], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
/** The reader of the page at the commit commit, for a part that the generator draws since that commit. */
const readAt = (commit) => (path) => execFileSync("git", ["show", `${commit}:${path}`], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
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
    const { component, todo } = convertPart(truth.name, readHand);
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

// The inner elements of a part are named parts of its spec, nested in its parts in the child format that the generator reads (a text
// child {kind, text, look}); a todo of an inner element names that part (F1987-11.04).
const childOf = (component, text) => (Array.isArray(component.parts.children) ? component.parts.children : []).find((child) => child.text === text);
const innerTodo = (todo) => todo.filter((item) => item.what === "inner part");

test("the title and the path of a status row are nested text parts of its draft", () => {
  // The row is drawn from its spec since 31.01, so the draft reads the page as it drew the row by hand just before.
  const { component, todo } = convertPart("settingsStatusRow", readAt("4a977a0ee0^"));
  assert.deepEqual(childOf(component, "title"), { kind: "text", text: "title", look: { font: "ui-font", size: "set-text", weight: "weight-strong" } });
  assert.deepEqual(childOf(component, "path"), { kind: "text", text: "path", look: { color: "muted", font: "ui-mono-font", size: "set-text-xs", wrap: "ellipsis" } });
  for (const name of ["title", "path"]) assert.ok(component.params.some((param) => param.name === name && param.kind === "text"), name);
  assert.deepEqual(innerTodo(todo), []);
});

test("the title of a browse card is a nested text part, and a todo of an inner element names its part", () => {
  // The card is drawn from its spec now, so the draft reads the page as it drew the card by hand.
  const { component, todo } = convertPart("settingsBrowseCard", readHand);
  assert.deepEqual(childOf(component, "title"), { kind: "text", text: "title", look: { size: "set-text", weight: "weight-strong" } });
  assert.deepEqual(innerTodo(todo), []);
  // The box of the text is a nested row that grows and shrinks, which the generator draws now (F1987-27.07), so it keeps no todo.
  const text = todo.filter((item) => item.part === ".set-browse-card__text");
  assert.deepEqual(text, []);
});

// A row names the color of its texts as a theme token, and a part that shrinks below its content takes shrink width, height or both;
// a row of grow shrinks already, so its min-width:0 and min-height:0 add nothing (F1987-13.04).
const generatorTodo = (todo, why) => todo.filter((item) => item.kind === "generator" && item.why.includes(why));

test("the draft of a row holds the color of its texts", () => {
  const { component, todo } = convertPart("noticeEmpty");
  assert.equal(component.parts.kind, "row");
  assert.equal(component.look.color, "muted");
  assert.deepEqual(generatorTodo(todo, "no color field"), []);
});

test("the draft of a part of min-width 0 shrinks in width, and a row of grow takes no shrink", () => {
  const text = convertPart("noticeCardText");
  assert.equal(text.component.look.shrink, "width");
  assert.deepEqual(generatorTodo(text.todo, "shrink below its content"), []);
  const main = convertPart("settingsMain");
  assert.equal(main.component.look.grow, true);
  assert.equal(main.component.look.shrink, undefined);
  assert.deepEqual(generatorTodo(main.todo, "shrink below its content"), []);
});

// The converter reads the placement of a part into the look keys of the generator: place and stage from position and its offsets,
// level from z-index by the level of that number, and the tracks of a grid (F1987-14.07).
test("the draft places a part over its parent, stacks it by its named layer and lays its grid tracks", () => {
  const look = (name) => convertPart(name).component.look;
  // The todo of the part itself; an inner part keeps its own todo, as the edges of a sidebar placed by the side they stand on.
  const missing = (name) => missingOf(convertPart(name).todo.filter((item) => item.part === undefined));
  const placement = /look field for (position|z-index|inset|top|right|bottom|left|grid-template-columns)$|a grid of named tracks/;
  assert.deepEqual([look("closedHint").place, look("closedHint").level], [{ anchor: "bottom-right", x: "u-8", y: "u-8" }, "rail"]);
  assert.deepEqual([look("sidebarEdge").place, look("sidebarEdge").level], [{ anchor: "fill" }, "grip"]);
  // A cover of the window at a chrome z-index is the dialog layer of the integration, no place and no level (F1987-8.64).
  assert.deepEqual([look("debugScrim").place, look("debugScrim").level, look("debugScrim").layer], [undefined, undefined, "dialog-layer-z"]);
  assert.equal(look("cardBody").stage, true);
  assert.deepEqual(look("settingsSetEditor").columns, ["set-label-w", "fr"]);
  assert.deepEqual(look("debugFileActions").columns, ["dbg-act-w", "dbg-act-w", "dbg-act-w"]);
  assert.deepEqual(look("settingsThemeGrid").columns, [{ fill: "theme-swatch-min-w" }]);
  for (const name of ["closedHint", "sidebarEdge", "debugScrim", "cardBody", "settingsSetEditor", "debugFileActions", "settingsThemeGrid"]) {
    assert.deepEqual(missing(name).filter((item) => placement.test(item)), [], name);
  }
  // A placement the model does not hold stays in the todo: a sticky part. (The picker layer, which its caller places by inline offsets,
  // is drawn from its spec in the integration, so its page rule holds no position to convert.)
  assert.ok(missing("debugBar").includes("look field for position"));
});

// A nested row is a row child named by its key, the last word of its class, that holds the parts the page code appends to it through a
// slot of a children parameter of that key; the generator nests parts in a row, so neither is a todo (F1987-18.02).
test("a nested row of an account is a row child of its key that holds the parts of its caller", () => {
  const { component, todo } = convertPart("settingsAccountRow");
  const head = component.parts.children.find((child) => child.kind === "row" && child.key === "head");
  assert.deepEqual(head, { kind: "row", key: "head", look: { wrap: true, align: "center", gap: "u-2" }, children: [{ kind: "slot", children: "head" }] });
  assert.ok(component.params.some((param) => param.name === "head" && param.kind === "children"));
  assert.deepEqual(todo.filter((item) => ["nested parts", "nested row"].includes(item.what)), []);
  // The generator reads the nested parts; the role that a row of an element needs is the one refusal left.
  assert.deepEqual(todo.filter((item) => item.what === "readSpec" && /row holds|child|nested|slot/.test(item.why)), []);
  // settingsSetList is drawn from its spec now; the converter reads no generated block as hand code (F1987-27), so its draft is no
  // longer compared here.
});

test("cssRules splits a selector list outside its parentheses and keeps the body of a rule as written (F1987-27.96)", () => {
  // A comma inside :is() separates the alternatives of the pseudo class, not two selectors; scripts/style-oracle.mjs ranks each selector.
  assert.deepEqual(cssRules(":is(.a, .b) > .c, button.d{color:red;padding:0 1px !important}"), [
    { selectors: [":is(.a, .b) > .c", "button.d"], decls: [["color", "red"], ["padding", "0 1px !important"]], media: null, body: "color:red;padding:0 1px !important" },
  ]);
});
