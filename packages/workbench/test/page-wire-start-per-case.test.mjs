// Two tests that start with the same content record their start cases apart: the start case of a test belongs to that test alone, so the
// name of a start case takes the name of the case that starts the page (docs/spec/cases/page-wire/README.md, Reader semantics).
import assert from "node:assert/strict";
import test from "node:test";
import { startCaseName } from "./runtime/page-wire.js";

const STEPS = [{ call: { name: "workspace", payload: { kind: "snapshot" } } }, { reply: { result: { common: {}, projects: [] } } }];

test("two cases with equal start content name their start cases apart", () => {
  const first = startCaseName("projects-switch-one", STEPS, {});
  const second = startCaseName("projects-switch-two", STEPS, {});
  assert.match(first, /^start-[0-9a-f]{8}$/);
  assert.match(second, /^start-[0-9a-f]{8}$/);
  assert.notEqual(first, second, "two tests with equal start content share a start case");
});

test("a start case name is the same for the same case and content", () => {
  assert.equal(startCaseName("projects-switch-one", STEPS, {}), startCaseName("projects-switch-one", STEPS, {}));
});
