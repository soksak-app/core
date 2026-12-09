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
  "home-search-h": "46px", "home-search-pad-start": "40px", "home-search-pad-end": "70px", "home-search-r": "10px", "home-search-text": "15px",
  "home-search-icon-x": "14px", "home-search-icon-y": "14px", "home-search-key-top": "14px", "home-search-key-end": "12px",
  "home-acts-gap": "6px", "home-acts-h": "32px", "home-list-r": "10px",
  "home-group-pad-top": "8px", "home-group-pad-x": "12px", "home-group-pad-bottom": "4px", "home-group-weight": "650",
  "home-row-pad-y": "7px", "home-name-text": "13px", "home-name-gap": "6px",
  "home-ra-gap": "2px",
  "home-foot-gap": "14px", "home-foot-pad-y": "2px", "home-foot-pad-x": "4px",
  "home-kbd-r": "4px", "home-kbd-pad-x": "4px", "home-kbd-gap": "4px",
  "home-empty-pad-y": "18px", "home-empty-pad-x": "14px", "home-empty-gap": "10px",
};
// Existing metrics that carry a design value: the design value of each is checked, and home.css uses the existing name.
const REUSED = { "set-text": "12.5px", "set-text-help": "11.5px", "set-text-kbd": "10.5px", "set-text-xs": "11px", "mark": "28px", "pixel": "1px" };
// The space steps of the scale that carry a design value (docs/spec/host-parity.md#the-scale).
const STEPS = { "u-4": 8, "u-6": 12, "u-8": 16 };

test("each design value of the project home is a metric of workbench.json", () => {
  for (const [name, value] of Object.entries(DESIGN)) assert.equal(chrome[name], value, `${name} carries the design value ${value}`);
  for (const [name, value] of Object.entries(REUSED)) assert.equal(chrome[name], value, `${name} is the existing metric of the design value ${value}`);
  const steps = scaleOf({ size: 13, radius: 10 });
  for (const [name, value] of Object.entries(STEPS)) assert.equal(steps[name], value, `${name} is the space step of the design value ${value}`);
});

test("home.css draws the sizes of the launcher through the metrics, and no pixel literal", () => {
  for (const name of [...Object.keys(DESIGN), ...Object.keys(REUSED), ...Object.keys(STEPS)]) assert.ok(css.includes(`var(--${name})`), `home.css uses --${name}`);
  assert.equal(css.match(/\d(?:\.\d+)?px\b/g), null, "home.css holds no pixel literal");
});
