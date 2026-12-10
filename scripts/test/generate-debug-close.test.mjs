// The close button of the debug card is debugClose of the spec on every host (F1987-60.05): the page draws it in the head after the
// title, and mygo and gpuikit call the generated part in place of the hand switch and the text CardButton.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("the debug card draws its close button from the spec on every host", () => {
  const debug = JSON.parse(read("docs/spec/components/debug.json")).components.find((each) => each.name === "debugClose");
  assert.equal(debug?.parts.kind, "button");
  assert.match(read("packages/workbench/components-debug.js"), /debugCloseElement\(document, \{ name: "core\.debug\.close"/);
  assert.match(read("packages/workbench-mygo/src/debug_screen.go"), /s\.debugClose\(c, "core\.debug\.close"/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /DebugClose::new\(\s*binder,\s*"core\.debug\.close"/);
});

test("no hand rule or hand switch draws the debug close button", () => {
  const css = read("packages/workbench/app.css");
  const block = css.slice(css.indexOf("/* generated:begin debugClose"), css.indexOf("/* generated:end debugClose */"));
  assert.doesNotMatch(css.replace(block, ""), /^\.act(\{|:hover|\s+svg)|\.set-card__head \.act/m);
  assert.doesNotMatch(read("packages/workbench/components-debug.js"), /<button class="act"/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_chrome.go"), /func \(s \*Shell\) drawAct\(/);
});
