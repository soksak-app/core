// The box of the closed settings hint is a component of docs/spec/components/menu.json (F1987-8.51): each workbench draws it from the spec,
// so the page CSS, the mygo draw method and the gpuikit component hold a generated block of it, and its shadow is the declared shadow
// closed-hint-shadow of the chrome metrics.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the generated page CSS draws the closed hint box with the declared shadow", () => {
  const css = read("packages/workbench/app.css");
  const rule = [...css.matchAll(/\.closed-hint\{[^}]*\}/g)].map((match) => match[0]).find((text) => text.includes("box-shadow"));
  assert.ok(rule, "app.css has no rule of .closed-hint");
  assert.match(rule, /box-shadow:0 var\(--closed-hint-shadow-y\) var\(--closed-hint-shadow-blur\) rgb\(0 0 0 \/ var\(--closed-hint-shadow-opacity\)\)/);
});

test("the generated mygo components draw the closed hint in a closedHint method", () => {
  assert.match(read("packages/workbench-mygo/src/components_chrome.go"), /func \(s \*Shell\) closedHint\(/);
});

test("the generated gpuikit components draw the closed hint in a ClosedHint struct", () => {
  assert.match(read("packages/workbench-gpuikit/src/components_chrome.rs"), /pub struct ClosedHint \{/);
});
