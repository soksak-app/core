// The add button of the space tab row keeps the padding of the add button, the step u-4, which mygo and gpuikit draw too (chromeBarAdd);
// the padding of a space tab is for the tabs only. The add button is the generated chromeBarAdd of the class bar-tab-add, which no rule
// of a tab (.bar-tab) selects.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the add button of the space tab row keeps the padding of the add button", () => {
  const add = /\nbutton\.bar-tab-add\{([^}]*)\}/.exec(css);
  assert.ok(add, "app.css has no rule button.bar-tab-add");
  assert.match(add[1], /padding:0 var\(--u-4\)/, "the add button has no u-4 padding");
  assert.ok(!/\.tabs--space [^{]*bar-tab-add/.test(css), "a rule of the space tab row sets the padding of the add button");
  assert.ok(!css.includes(".bar-tab--add"), "app.css keeps a rule of the add button as a tab");
});
