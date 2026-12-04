// The look of the field `.text-field`, the field of the project home, is declared once, by app.css, which draws it as the native workbench
// draws it (drawnTextField of packages/workbench-mygo/src/components_home.go): the page background and the edge that the hover and the
// focus color. settings.css, which the page loads after app.css, declares no rule of it, so no second look covers it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const rulesOf = (file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8").split("}").filter((rule) => /\.text-field\b/.test(rule.split("{")[0]));

test("only app.css declares the look of the field text-field", () => {
  assert.ok(rulesOf("app.css").length > 0, "app.css declares no rule of .text-field");
  for (const file of ["settings.css", "home.css"]) {
    assert.deepEqual(rulesOf(file).map((rule) => rule.split("{")[0].trim()), [], `${file} declares a rule of .text-field`);
  }
});
