// The head of a folding section is settingsFold of docs/spec/components/settings.json: a button of the field height whose chevron turns
// down while the box shows, whose title ends in … on one line, and whose end holds the summary while the box is folded and the end parts.
// The Section of the form shapes draws the same classes, so the core settings and the view component kit draw the generated rules
// (docs/spec/settings.md#controls, F1987-8.84).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../../packages/workbench/settings.css", import.meta.url), "utf8").split("\n");
const settings = readFileSync(new URL("../../packages/workbench/settings-components.js", import.meta.url), "utf8");
const form = readFileSync(new URL("../../packages/workbench/components-form.js", import.meta.url), "utf8");
const kit = readFileSync(new URL("../../packages/plugin-api/ui.js", import.meta.url), "utf8");

test("the rules of the fold head are the generated block settingsFold, and no hand rule draws them", () => {
  const start = css.findIndex((line) => line.includes("generated:begin settingsFold "));
  const end = css.findIndex((line) => line.includes("generated:end settingsFold "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsFold");
  const outside = css.filter((line, index) => (index < start || index > end) && /\.set-fold(\b|__)/.test(line.split("{")[0])
    && !/^\.set-fold-(title|box)\b/.test(line));
  assert.deepEqual(outside, [], "a hand rule draws the fold head");
  assert.equal(css.some((line) => line.includes(".set-group:not([data-folded=\"true\"]) .set-fold__summary")), false);
});

test("the chevron of a fold is the design icon chevron-right at the stroke icon in the settings and in the view kit", () => {
  assert.match(settings, /chevron: designIcon\("chevron-right", "icon"\)/);
  assert.match(kit, /chevron: designIcon\("chevron-right", "icon"\)/);
});

test("the chevron of a fold is the markup of its icon, the signature the section passes (F1987-8.100)", () => {
  const start = form.indexOf("generated:begin settingsFold ");
  const end = form.indexOf("generated:end settingsFold\n");
  assert.ok(start >= 0 && end > start, "components-form.js holds the generated block settingsFold");
  const block = form.slice(start, end);
  assert.match(block, /settingsFoldElement\(doc, \{ name, label, chevron, expanded = false, summary, end = \[\] \} = \{\}\)/);
  assert.match(block, /insertAdjacentHTML\("beforeend", chevron\)/);
  assert.doesNotMatch(block, /designIcon\(chevron/);
});
