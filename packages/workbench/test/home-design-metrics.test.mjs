// The project home sizes come from the design launcher (docs/design/settings-projects-plugins.html, renderLauncher and its .ln rules) through metrics of workbench.json.
// Each design value is one metric; a value that equals an existing metric reuses it. home.css uses the metrics and no pixel literal.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { scaleOf } from "../scale.js";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

// Metric name and the design value it carries. The reused metrics are the existing ones that carry the same value.
const DESIGN = {
  "home-pad-top": "48px", "home-pad-x": "24px", "home-pad-bottom": "28px",
  "home-brand-gap": "10px", "home-brand-below": "6px", "home-brand-mark": "22px",
  // The search box holds the design's places, which no space step gives: the icon 13 inside its edge (.ln-search>.ico left 14 over the
  // border of 1), the text 10 after the icon of 16, so 39 inside as the input's padding of 40, and the key text 17 from the outer end
  // (.c-kbd right 12 with its border of 1 and padding of 4), so the box pads 11 at the end (F1987-7.88, F1987-7.89).
  "home-search-h": "46px", "home-search-r": "10px", "home-search-text": "15px", "home-search-icon": "16px",
  "home-search-pad-start": "13px", "home-search-pad-end": "11px", "home-search-gap": "10px",
  "home-acts-gap": "6px", "home-acts-h": "32px", "home-list-r": "10px",
  "home-group-pad-top": "8px", "home-group-pad-x": "12px", "home-group-pad-bottom": "4px", "home-group-weight": "650",
  "home-row-pad-y": "7px", "home-name-text": "13px",
  "home-ra-gap": "2px",
  "home-foot-gap": "14px", "home-foot-pad-y": "2px", "home-foot-pad-x": "4px",
  "home-kbd-r": "4px", "home-kbd-pad-x": "4px", "home-kbd-gap": "4px",
  "home-empty-pad-y": "18px", "home-empty-pad-x": "14px", "home-empty-gap": "10px",
};
// Existing metrics that carry a design value: the design value of each is checked, and home.css uses the existing name.
const REUSED = { "set-text": "12.5px", "set-text-help": "11.5px", "set-text-kbd": "10.5px", "set-text-xs": "11px", "mark": "28px", "pixel": "1px" };
// The space steps of the scale that carry a design value (docs/spec/host-parity.md#the-scale). The search icon, 16 in the design, is the
// metric home-search-icon of its place (homeSearchIcon), not the step u-8.
const STEPS = { "u-4": 8, "u-6": 12 };
// The look of the search box names the metrics of the design's places, not the space steps beside them.
const box = JSON.parse(readFileSync(new URL("../../../docs/spec/components/home.json", import.meta.url), "utf8")).components
  .find((component) => component.name === "homeSearchBox").look;

test("each design value of the project home is a metric of workbench.json", () => {
  for (const [name, value] of Object.entries(DESIGN)) assert.equal(chrome[name], value, `${name} carries the design value ${value}`);
  for (const [name, value] of Object.entries(REUSED)) assert.equal(chrome[name], value, `${name} is the existing metric of the design value ${value}`);
  const steps = scaleOf({ size: 13, radius: 10 });
  for (const [name, value] of Object.entries(STEPS)) assert.equal(steps[name], value, `${name} is the space step of the design value ${value}`);
});

// The edge of a key of the home is the border look of homeHintKey of docs/spec/components/home.json, which each host draws in bw, the
// border width of the chrome of 1 point (F1987-6.71); so home.css draws no length of its own in pixel.
const DRAWN_ELSEWHERE = new Set(["pixel"]);

test("home.css draws the sizes of the launcher through the metrics, and no pixel literal", () => {
  for (const name of [...Object.keys(DESIGN), ...Object.keys(REUSED), ...Object.keys(STEPS)].filter((name) => !DRAWN_ELSEWHERE.has(name))) {
    assert.ok(css.includes(`var(--${name})`), `home.css uses --${name}`);
  }
  assert.match(css, /\.home__hint-key\{[^}]*border:var\(--bw\) solid var\(--edge\)/, "the key of the home is not drawn in the border width bw");
  assert.equal(css.match(/\d(?:\.\d+)?px\b/g), null, "home.css holds no pixel literal");
});

test("the search box pads and spaces by the design's places", () => {
  assert.deepEqual(box.padding, ["u-0", "home-search-pad-end", "u-0", "home-search-pad-start"]);
  assert.equal(box.gap, "home-search-gap");
});
