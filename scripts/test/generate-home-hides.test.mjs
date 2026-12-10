// The project home hides the work area and the project tabs by the holders of workArea and projectTabs of the spec (F1987-60.07): the
// generated rules read the screen flag of the body, and no hand rule of home.css hides them by their ids.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("the home screen hides the work area and the project tabs by the spec", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json")).components;
  for (const name of ["workArea", "projectTabs"]) {
    const holders = menu.find((each) => each.name === name)?.holders ?? [];
    assert.deepEqual(holders, [{ context: "body", flag: "screen", value: "home", look: { hidden: true } }], name);
  }
  const css = read("packages/workbench/app.css");
  assert.match(css, /^body\[data-screen="home"\] \.workarea\{display:none\}$/m);
  assert.match(css, /^body\[data-screen="home"\] \.tabs\{display:none\}$/m);
  assert.doesNotMatch(read("packages/workbench/home.css"), /#workarea|#projectBar/);
});
