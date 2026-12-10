// The look of the field of the project home is declared once. The field is homeSearchField of docs/spec/components/home.json, whose
// generated block in home.css is its only look, and no other stylesheet of the page declares a rule of it, so no second look covers it.
// The former hand class .text-field left every stylesheet as a rule that no element matched (F1987-27.103).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const FILES = ["app.css", "settings.css", "home.css"];
const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const rulesOf = (text, pattern) => text.split("}").filter((rule) => pattern.test(rule.split("{")[0]));
const FIELD = /\.home__search-input\b/;

test("only the generated block of homeSearchField declares the look of the field of the project home", () => {
  const home = read("home.css");
  const begin = home.indexOf("/* generated:begin homeSearchField ");
  const end = home.indexOf("/* generated:end homeSearchField */");
  assert.ok(begin >= 0 && end > begin, "home.css holds no generated block homeSearchField");
  assert.ok(rulesOf(home.slice(begin, end), FIELD).length > 0, "the block homeSearchField declares no rule of .home__search-input");
  assert.deepEqual(rulesOf(home.slice(0, begin) + home.slice(end), FIELD).map((rule) => rule.split("{")[0].trim()), [], "home.css declares a rule of .home__search-input outside its block");
  for (const file of ["app.css", "settings.css"]) {
    assert.deepEqual(rulesOf(read(file), FIELD).map((rule) => rule.split("{")[0].trim()), [], `${file} declares a rule of .home__search-input`);
  }
  for (const file of FILES) assert.deepEqual(rulesOf(read(file), /\.text-field\b/), [], `${file} declares a rule of the hand class .text-field`);
});
