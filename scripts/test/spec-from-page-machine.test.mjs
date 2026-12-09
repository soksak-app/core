// The converter machine (F1987-27): generic fixes of the converter, measured on the parts of this checkout.
import assert from "node:assert/strict";
import test from "node:test";
import { execFileSync } from "node:child_process";
import { convertPart as convertNow } from "../spec-from-page.mjs";

// The page before the bulk writes of F1987-27.19, whose hand parts these tests convert.
const BEFORE = "0eede07058";
const readBefore = (path) => execFileSync("git", ["show", `${BEFORE}:${path}`], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "ignore"] });
const convertPart = (name) => convertNow(name, readBefore);

test("a helper that takes the class, exposes and binds makes a pressable button of an element", () => {
  const { component, todo } = convertPart("noticeCardAction");
  assert.equal(component.role, "button");
  assert.equal(component.element, "name");
  assert.deepEqual(component.behaviors, ["press"]);
  assert.deepEqual(todo, []);
});

test("an inventory place that names the class of the part in a context is no inner rule of its own", () => {
  const { todo } = convertPart("activityIcon");
  assert.ok(!todo.some((item) => item.what === "inner rule" && /\.activity(?![\w-])/.test(item.where)));
});

test("a margin, a justify between and a shrink of zero of a row become its look", () => {
  const entry = convertPart("noticeEntryActions");
  assert.ok(entry.component.look.margin !== undefined);
  assert.deepEqual(entry.todo, []);
  const head = convertPart("settingsPageHead");
  assert.equal(head.component.look.justify, "between");
  assert.equal(head.component.look.fixed, true);
  assert.deepEqual(head.todo, []);
});

test("the font of a row is the text look of its items", () => {
  const { component } = convertPart("homeRowName");
  assert.equal(component.look.size, undefined);
  assert.equal(component.look.text.weight, "weight-strong");
});

test("an exposed box that names no role is a group", () => {
  const { component, todo } = convertPart("settingsAccountRow");
  assert.equal(component.role, "group");
  assert.deepEqual(todo.filter((item) => item.what === "readSpec"), []);
});

test("a rule over the class of another part is no todo of the holder; that part reads it", () => {
  const { todo } = convertPart("cardFrame");
  assert.ok(!todo.some((item) => item.what === "inner part" && /\.chrome(?![\w-])/.test(item.where)));
});

test("a nested part whose page class is not the one the generator writes stays a todo", () => {
  const { todo } = convertPart("settingsStatusRow");
  assert.ok(todo.some((item) => item.what === "nested class"));
});

test("an inner class that the code of the part does not make is no nested part", () => {
  const { component, todo } = convertPart("setupRow");
  assert.ok(!(Array.isArray(component.parts.children) && component.parts.children.some((child) => child.text === "state")));
  assert.ok(todo.some((item) => item.what === "inner part" && /set-setup__state/.test(item.where)));
});

test("an element of an id is a todo, and a keyed element takes an item", () => {
  assert.ok(convertPart("planeGutter").todo.some((item) => item.what === "id"));
  assert.ok(convertPart("sidebarTabStrip").component.params.some((param) => param.kind === "item"));
});
