// The converter of a part drawn by hand on the page into a spec draft (F1987-11): scripts/spec-from-page.mjs reads the CSS and the page
// code of a part of docs/spec/component-inventory.json and writes the component of docs/spec/components/<family>.json that the generator
// reads. Its truth is the spec of five parts converted by hand (fixtures/spec-from-page/truth.json): the draft of each matches its
// structure, its spacing, its color tokens, its sizes and its role, and names in its todo list what it did not convert.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertPart, matchRate } from "../spec-from-page.mjs";

// The page as it drew the five parts by hand, before the generator wrote them (integrate/batch-2-F1987 at 8f202e6289): the converter reads
// hand code, and the truth is the spec that was written from it.
const HAND = "8f202e6289";
const readHand = (path) => execFileSync("git", ["show", `${HAND}:${path}`], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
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
  const { component, todo } = convertPart("settingsStatusRow");
  assert.deepEqual(childOf(component, "title"), { kind: "text", text: "title", look: { font: "ui-font", size: "set-text", weight: "weight-strong" } });
  assert.deepEqual(childOf(component, "path"), { kind: "text", text: "path", look: { color: "muted", font: "ui-mono-font", size: "set-text-xs", wrap: "ellipsis" } });
  for (const name of ["title", "path"]) assert.ok(component.params.some((param) => param.name === name && param.kind === "text"), name);
  assert.deepEqual(innerTodo(todo), []);
});

test("the title of a browse card is a nested text part, and a todo of an inner element names its part", () => {
  const { component, todo } = convertPart("settingsBrowseCard");
  assert.deepEqual(childOf(component, "title"), { kind: "text", text: "title", look: { size: "set-text", weight: "weight-strong" } });
  assert.deepEqual(innerTodo(todo), []);
  const text = todo.filter((item) => item.part === ".set-browse-card__text");
  assert.ok(text.length > 0, "the box of the text keeps its todo on its part");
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
  // The list of the sets is a row of one nested row, the line of its new button, and its draft has nothing left to do.
  const sets = convertPart("settingsSetList");
  assert.deepEqual(sets.component.parts.children, [{ kind: "row", key: "new", look: {}, children: [{ kind: "slot", children: "new" }] }, { kind: "slot", children: "children" }]);
  assert.deepEqual(sets.todo, []);
});
