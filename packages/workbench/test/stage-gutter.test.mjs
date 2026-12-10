// The plane stands the gutter inside the stage on each side, as .cards of the design pads the cards by --gut, and the space tab row is
// as high as its padding, a tab and its bottom rule, as .ptabs is (docs/design/settings-projects-plugins.html, docs/spec/settings.md#values).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the stage pads the plane by the gap less its border", () => {
  // The generated planeStage draws the edge of .stage in a rule of its own, and the generated planeGutter pads it; the seam sets the pad
  // to 0 in a rule of the root.
  const rule = /^\.stage\{([^}]*--stage-pad:calc[^}]*)\}/m.exec(css)?.[1];
  assert.ok(rule, "app.css has no .stage rule of its padding");
  assert.match(rule, /--stage-pad:calc\(var\(--half-gap\) \+ var\(--half-gap\) - var\(--bw\)\)/, "the stage pad is not the gap less the border");
});

test("the space tab row takes no height of the project tab row", () => {
  const rule = /\.tabs--space\{([^}]*)\}/.exec(css)?.[1];
  assert.ok(rule, "app.css has no .tabs--space rule");
  // The generated spaceRow holds its height, a space tab and its padding and rule, in the root property space-row-height (F1987-32.04).
  assert.match(rule, /height:var\(--space-row-height\)/, "the space tab row takes the height of .tabs");
  assert.match(css, /:root\{--space-row-height:calc\(var\(--space-tab-h\) /, "the space row height is not the height of a space tab");
});
