// The radios of a scale (F1987-42.10, docs/spec/notifications.md#notice-center): the filters of the notice center draw their labels at
// the caption step of the size setting, a scale of the item look, and the checked radio carries its weight on its own node, so the size
// and the weight read the same on the page, mygo and gpuikit. The test reads the spec and runs the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const NOTICE = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/notice.json"), "utf8"));
const MENU = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/menu.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const radios = {
  name: "sampleRadios",
  family: "notice",
  summary: "sample radios",
  element: "name",
  role: "radiogroup",
  params: [{ name: "name", kind: "element" }, { name: "choice", kind: "element" }, { name: "options", kind: "options" }, { name: "now", kind: "value", optional: true }],
  parts: { kind: "radios", options: "options", now: "now", item: { element: "choice", look: { scale: "text-caption-at-base", wrap: "none", color: "muted" },
    states: [{ state: "checked", look: { color: "fg", weight: "weight-strong" } }] } },
  look: { align: "center", gap: "toast-gap" },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-radios" } },
};

test("radios of a scale draw their labels at the step and weigh the checked radio itself on every host", () => {
  const [component] = readSpec({ components: [radios] }, DECLARATION);
  assert.match(writerOf("page", 1)(component), /\.sample-radios__b\{[^}]*font-size:var\(--text-caption\)/);
  const go = writerOf("mygo")(component);
  assert.match(go, /size := s\.textCaption\(\)/);
  assert.match(go, /if on \{\n\t\t\t\tbutton\.FontWeight\(/);
  assert.match(writerOf("gpuikit")(component), /\.text_size\(self\.look\.text\("text-caption-at-base"\)\)/);
});

test("the notice filters, the clear-all and the head gear take their look from the spec of the title bar and the caption", () => {
  const find = (spec, name) => spec.components.find((each) => each.name === name);
  assert.equal(find(NOTICE, "noticeFilter").parts.item.look.scale, "text-caption-at-base");
  assert.equal(find(NOTICE, "noticeClearAllButton").look.weight, "weight-regular");
  // The gear of the center is drawn on the metrics of the title bar gear, so neither can drift from the other.
  const gear = find(NOTICE, "noticeHeadGear").look;
  const bar = find(MENU, "chromeAct").look;
  assert.deepEqual(gear.icon, bar.icon);
  assert.equal(gear.radius, bar.radius);
  // The rule under the filter row lies under its bottom padding, so the row takes the height of its segment and its padding.
  assert.equal(find(NOTICE, "noticeFilters").look.height, undefined);
});
