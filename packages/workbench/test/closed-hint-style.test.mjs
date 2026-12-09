// The hint of a closed settings tab is the design's .closed-hint (docs/design/settings-projects-plugins.html). Its box is the generated
// rule of the spec (docs/spec/components/menu.json, closedHint): the padding the steps u-4, u-6 and u-8, the border line2, the radius r-1,
// the surface bg2, its text at set-text-sm in fg2 and its shadow closed-hint-shadow. The placement stays in app.css: u-8 from the right and
// from the bottom of the work screen (docs/spec/settings.md#opening-and-closing).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const rules = [...app.matchAll(/(?:^|\})\.closed-hint\{([^}]*)\}/gm)].map((match) => match[1]);
const placement = rules.find((rule) => rule.includes("position:absolute"));
const box = rules.find((rule) => rule.includes("display:flex"));

test("the closed hint is placed at the bottom right of the work screen above the status bar", () => {
  assert.ok(placement, "app.css has no placement rule of .closed-hint");
  for (const part of ["position:absolute", "right:var(--u-8)", "bottom:var(--u-8)", "z-index:3"]) {
    assert.ok(placement.includes(part), `.closed-hint has no ${part}: ${placement}`);
  }
});

test("the closed hint draws the box of the design's .closed-hint from the spec", () => {
  assert.ok(box, "app.css has no generated rule of .closed-hint");
  for (const part of [
    "gap:var(--u-4)",
    "padding:var(--u-4) var(--u-6) var(--u-4) var(--u-8)",
    "border:var(--bw) solid var(--line2)",
    "border-radius:var(--r-1)",
    "background:var(--bg2)",
    "color:var(--fg2)",
    "box-shadow:0 var(--closed-hint-shadow-y) var(--closed-hint-shadow-blur) rgb(0 0 0 / var(--closed-hint-shadow-opacity))",
  ]) {
    assert.ok(box.includes(part), `.closed-hint has no ${part}: ${box}`);
  }
});

test("the closed hint text is at set-text-sm", () => {
  assert.ok(box, "app.css has no generated rule of .closed-hint");
  assert.match(box, /font-size:var\(--set-text-sm\)/);
});
