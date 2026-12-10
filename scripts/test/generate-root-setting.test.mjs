import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// A modifier of a root setting is written on the document root of the page and nowhere in the hosts (F1987-52.02).
test("the boundary line that crosses a card follows fullRule on the page from the spec", () => {
  const css = readFileSync(new URL("../../packages/workbench/app.css", import.meta.url), "utf8");
  const block = css.slice(css.indexOf("/* generated:begin planeRule"), css.indexOf("/* generated:end planeRule */"));
  assert.match(block, /:root\[data-full-rule=over\] \.sp-rule\[data-virtual=true\]\{z-index:70\}/);
  assert.match(block, /:root\[data-full-rule=none\] \.sp-rule\[data-virtual=true\]\{display:none\}/);
  const outside = css.replace(block, "");
  assert.doesNotMatch(outside, /:root\[data-full-rule=(over|none)\] \.sp-rule/, "no hand rule draws the line");
});
