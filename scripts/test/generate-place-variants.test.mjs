// A row placed by its modifiers (F1987-42.06, docs/spec/notifications.md#notice-center): the notice center is a popover at toast-right
// below the title bar, at most notice-center-max-h and the room below its top high, or a drawer at the right edge of the room below the
// title bar. Its place names a right side and a bound of its height of chrome metrics and length parameters, and a modifier changes the
// place, the radius and the shadow, which may stand off on x. The test runs the page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

const panel = (change = {}) => ({
  name: "samplePanel",
  family: "notice",
  summary: "a sample panel",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "children", kind: "children" },
    { name: "style", kind: "choice", values: ["popover", "drawer"], default: "popover" }, { name: "top", kind: "length" }, { name: "room", kind: "length" }],
  parts: { kind: "row", children: "children", label: "label", placed: true },
  look: { direction: "column", radius: "notice-radius", shadow: { y: "notice-shadow-y", blur: "notice-shadow-blur", opacity: "notice-shadow-alpha" } },
  place: { position: "fixed", top: "top", right: "toast-right", maxHeight: { min: ["notice-center-max-h", "room"] } },
  states: [],
  modifiers: [{ modifier: "style", value: "drawer", look: { radius: "u-0", shadow: { x: "notice-drawer-shadow-x", y: "notice-drawer-shadow-y", blur: "notice-drawer-shadow-blur", opacity: "notice-drawer-shadow-alpha" } },
    place: { right: "u-0", height: "room", maxHeight: null } }],
  behaviors: [],
  targets: { page: { class: "sample-panel" } },
  ...change,
});

test("the page places a row by its place and its modifiers", () => {
  const component = read(panel());
  const js = writerOf("page")(component);
  assert.match(js, /export function samplePanelPlace\(el, \{ top, room, style = "popover" \} = \{\}\) \{/);
  // A length param is a number of pixels or a CSS length that the page keeps current, such as var(--chrome-row) (F1987-42.11).
  assert.match(js, /el\.style\.top = `\$\{typeof top === "number" \? `\$\{top\}px` : top\}`;/);
  assert.match(js, /el\.style\.right = style === "drawer" \? "0px" : "var\(--toast-right\)";/);
  assert.match(js, /el\.style\.height = style === "drawer" \? `\$\{typeof room === "number" \? `\$\{room\}px` : room\}` : "";/);
  assert.match(js, /el\.style\.maxHeight = style === "drawer" \? "" : `min\(var\(--notice-center-max-h\), \$\{typeof room === "number" \? `\$\{room\}px` : room\}\)`;/);
  const css = writerOf("page", 1)(component);
  assert.match(css, /\.sample-panel\{[^}]*box-shadow:0 var\(--notice-shadow-y\) var\(--notice-shadow-blur\) rgb\(0 0 0 \/ var\(--notice-shadow-alpha\)\)/);
  assert.match(css, /\.sample-panel\[data-style="drawer"\]\{border-radius:0;box-shadow:var\(--notice-drawer-shadow-x\) var\(--notice-drawer-shadow-y\) var\(--notice-drawer-shadow-blur\) rgb\(0 0 0 \/ var\(--notice-drawer-shadow-alpha\)\)\}/);
});

test("mygo places a row by its place and its modifiers", () => {
  const go = writerOf("mygo")(read(panel()));
  assert.match(go, /\.Absolute\(\)\.Top\(top\)/);
  assert.match(go, /if style == "drawer" \{\n\t\trow\.Height\(room\)\.Right\(0\)\n\t\} else \{\n\t\trow\.Right\(s\.metrics\.toastRight\)\.MaxHeight\(min\(s\.metrics\.noticeCenterMaxH, room\)\)\n\t\}/);
  assert.match(go, /if style == "drawer" \{\n\t\trow\.Radius\(0\)\.Shadow\(s\.metrics\.noticeDrawerShadowX, s\.metrics\.noticeDrawerShadowY, s\.metrics\.noticeDrawerShadowBlur, 0, /);
});

test("gpuikit places a row by its place and its modifiers", () => {
  const rust = writerOf("gpuikit")(read(panel()));
  assert.match(rust, /\.top\(self\.top\)/);
  assert.match(rust, /if &\*self\.style == "drawer" \{/);
  assert.match(rust, /\.h\(self\.room\)/);
  assert.match(rust, /\.max_h\(self\.look\.length\("notice-center-max-h"\)\.min\(self\.room\)\)/);
  assert.match(rust, /\.right\(self\.look\.length\("toast-right"\)\)/);
  assert.match(rust, /self\.look\.length\("notice-drawer-shadow-x"\)/);
});

test("a place names lengths of chrome metrics or length parameters", () => {
  assert.throws(() => read(panel({ place: { position: "fixed", top: "top", right: "nothing-here" } })), /the place right nothing-here is no length parameter and no chrome length/);
});
