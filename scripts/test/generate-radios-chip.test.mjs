// Radios of chips (F1987-17.00, docs/spec/host-parity.md#components-from-one-spec): the category chips of Browse are radios whose box
// wraps its chips with no border of its own, and whose item is a pill with its own border, height and background that shows the count
// of its choice after its text, and a choice may be disabled on its own (.bl-cats, .bl-cat and .bl-cat span of
// docs/design/settings-projects-plugins.html lines 92-97). The test reads the spec and runs the page, mygo and gpuikit writers only;
// it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** Radios of chips with a count, as the category chips of Browse. */
const chips = (item = {}, look = {}) => ({
  name: "sampleChips",
  family: "settings",
  summary: "sample chips with counts",
  element: "name",
  role: "radiogroup",
  params: [{ name: "name", kind: "element" }, { name: "choice", kind: "element" }, { name: "label", kind: "text", optional: true },
    { name: "options", kind: "options" }, { name: "now", kind: "value", optional: true }],
  parts: {
    kind: "radios",
    options: "options",
    now: "now",
    item: {
      element: "choice",
      look: { font: "ui-font", size: "set-text-sm", wrap: "none", color: "fg2", padding: ["u-0", "set-cat-pad-x"], gap: "set-cat-gap",
        radius: "set-cat-r", height: "set-cat-h", border: "edge", background: "bg" },
      count: { look: { font: "ui-mono-font", size: "set-cat-count-size", color: "muted" }, states: [{ state: "checked", look: { color: "fg2" } }] },
      states: [
        { state: "hover", look: { color: "fg", border: { mix: "set-hover-edge-mix", of: "fg", with: "edge" } } },
        { state: "checked", look: { color: "fg", weight: "weight-strong", background: "acc-soft", border: { alpha: "set-cat-on-border-mix", of: "rail" } } },
        { state: "disabled", look: { opacity: "set-cat-disabled-opacity" } },
      ],
      ...item,
    },
  },
  look: { gap: "set-browse-cats-gap", wrap: true, ...look },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-chips" } },
});

test("the reader takes radios of chips: a count, an item border, height and background, and a box that wraps with no border", () => {
  const component = read(chips());
  assert.equal(component.parts.item.count.look.color, "muted");
  assert.equal(component.look.wrap, true);
  assert.throws(() => read(chips({ count: { look: { size: "set-cat-count-size", color: "nope" } } })), /the item count color nope/);
  assert.throws(() => read(chips({ count: { look: { size: "set-cat-count-size" }, states: [{ state: "hover", look: { color: "fg" } }] } })),
    /the item count has the state hover/);
});

test("the page draws the count, a disabled choice, the item pill and a box that wraps with no border", () => {
  const component = read(chips());
  const factory = writerOf("page", 0)(component);
  assert.match(factory, /\(\{ value, text, icon, count, disabled \}\)/);
  assert.match(factory, /el\.disabled = off \|\| disabled === true;/);
  assert.match(factory, /"sample-chips__n"/);
  const rules = writerOf("page", 1)(component);
  const box = rules.split("\n")[0];
  assert.match(box, /flex-wrap:wrap/);
  assert.doesNotMatch(box, /border:|height:|background:/);
  assert.match(rules, /\.sample-chips__b\{[^}]*height:var\(--set-cat-h\)[^}]*border:var\(--bw\) solid var\(--edge\)[^}]*background:var\(--bg\)/);
  assert.match(rules, /\.sample-chips__b:hover:not\(:disabled\)\{[^}]*border-color:color-mix\(in srgb, var\(--fg\) var\(--set-hover-edge-mix\), var\(--edge\)\)/);
  assert.match(rules, /\.sample-chips__b\[aria-checked="true"\]\{[^}]*border-color:color-mix\(in srgb, var\(--rail\) var\(--set-cat-on-border-mix\), transparent\)/);
  assert.match(rules, /\.sample-chips__n\{[^}]*font-family:var\(--ui-mono-font\)[^}]*font-size:var\(--set-cat-count-size\)[^}]*color:var\(--muted\)/);
  assert.match(rules, /\.sample-chips__b\[aria-checked="true"\] \.sample-chips__n\{color:var\(--fg2\)\}/);
});

test("mygo draws the count, a disabled choice, the item pill and a box that wraps with no border", () => {
  const go = writerOf("mygo")(read(chips()));
  assert.match(go, /off := failed\n/);
  assert.match(go, /option\.Disabled/);
  assert.match(go, /strconv\.Itoa\(option\.Count\)/);
  assert.match(go, /\.Height\(s\.metrics\.setCatH\)/);
  assert.match(go, /\.Border\(s\.palette\.BorderWidth, border\)/);
  assert.match(go, /\}\)\.Row\(\)\.Wrap\(\)\.Gap\(s\.metrics\.setBrowseCatsGap\)\n/);
});

test("gpuikit draws the count, a disabled choice, the item pill and a box that wraps with no border", () => {
  const rust = writerOf("gpuikit")(read(chips()));
  assert.match(rust, /option\.disabled/);
  assert.match(rust, /option\.count/);
  assert.match(rust, /\.h\(d\.length\("set-cat-h"\)\)/);
  assert.match(rust, /\.border_color\(line\)/);
  assert.match(rust, /\.flex_wrap\(\)/);
  assert.doesNotMatch(rust.slice(rust.indexOf("RadioGroup::new"), rust.indexOf(".on_key_down")), /\.border\(p\.bw\)/);
});
