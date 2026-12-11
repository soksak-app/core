// The height of a section of a sidebar set comes from the spec (F1987-60.04): a section of a number holds its body at that height, fill
// sections share the rest at least at the minimum and the caption, and a horizontal list gives each section an equal share.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readSpec, TARGETS } from "../generate-components.mjs";

const DECLARATION = JSON.parse(readFileSync(new URL("../../packages/workbench/workbench.json", import.meta.url), "utf8"));
const SIDEBAR = JSON.parse(readFileSync(new URL("../../docs/spec/components/sidebar.json", import.meta.url), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const section = (height) => {
  const raw = structuredClone(SIDEBAR.components.find((each) => each.name === "sidebarSection"));
  if (height === undefined) delete raw.look.sectionHeight;
  else raw.look.sectionHeight = height;
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];
const SPEC = SIDEBAR.components.find((each) => each.name === "sidebarSection").look.sectionHeight;

test("the page writes the heights of a section of a number, of fill and of a horizontal list", () => {
  const css = write("page", "css")(read(section(SPEC))).split("\n");
  for (const rule of [
    ".set__section:not([data-height=fill]):not([hidden]){flex:0 1 auto;min-height:0;display:flex;flex-direction:column}",
    ".set__section:not([data-height=fill]) > .set__body{flex:0 1 var(--section-height);height:var(--section-height)}",
    ".set__section[data-height=fill]:not([hidden]){flex:1 1 0;min-height:var(--section-min-h);display:flex;flex-direction:column}",
    ".set__section[data-height=fill][data-caption]:not([hidden]){min-height:calc(var(--sidebar-section-header-height) + var(--section-min-h))}",
    ".set__section[data-height=fill] > .set__body{flex:1 1 auto}",
    ".set--horizontal-list > .set__section{flex:1 1 0;min-width:0;min-height:0;display:flex;flex-direction:column}",
    ".set--horizontal-list > .set__section > .set__body{flex:1 1 auto;min-height:0}",
  ]) assert.ok(css.includes(rule), rule);
});

test("mygo and gpuikit write the same section with or without the height of the page", () => {
  for (const [target, comment] of [["mygo", "go"], ["gpuikit", "rust"]]) {
    assert.equal(write(target, comment)(read(section(SPEC))), write(target, comment)(read(section(undefined))), target);
  }
});

test("the reader refuses a section height of no metric", () => {
  assert.throws(() => read(section({ ...SPEC, min: "nothing" })), /the look sectionHeight min nothing is no chrome metric/);
});
