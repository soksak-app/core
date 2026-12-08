// The add button of the space tab row keeps the padding of the add button, the step u-4, which mygo draws too (drawBarAdd); the
// padding of a space tab is for the tabs only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the add button of the space tab row keeps the padding of the add button", () => {
  const tab = /\.tabs--space \.bar-tab\{([^}]*)\}/.exec(css);
  assert.ok(tab, "app.css has no .tabs--space .bar-tab rule");
  const add = /\.tabs--space \.bar-tab--add\{([^}]*)\}/.exec(css);
  assert.ok(add, "the space tab padding applies to the add button: app.css has no .tabs--space .bar-tab--add rule");
  assert.ok(add.index > tab.index, "the .tabs--space .bar-tab--add rule stands before the space tab rule, which then overrides it");
  assert.match(add[1], /padding:0 var\(--u-4\)/, "the add button of the space tab row has no u-4 padding");
});
