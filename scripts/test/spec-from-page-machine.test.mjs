// The converter machine (F1987-27): generic fixes of the converter, measured on the parts of this checkout.
import assert from "node:assert/strict";
import test from "node:test";
import { convertPart } from "../spec-from-page.mjs";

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
