// The badge of an icon button (F1987-7.12, docs/spec/host-parity.md#components-from-one-spec): a button of an icon may hold a children
// parameter as its badge, drawn over the top end corner of the button. The bell of the title bar, chromeBell of menu.json, is the first:
// the badge is the count chromeBellCount of the unread notices.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

/** An icon button of the family menu with a badge. */
const sampleBell = (change = {}) => ({
  name: "sampleBell",
  family: "menu",
  summary: "a sample bell",
  element: "name",
  role: "button",
  params: [
    { name: "name", kind: "element" },
    { name: "label", kind: "text" },
    { name: "icon", kind: "icon" },
    { name: "count", kind: "children" },
  ],
  parts: { kind: "button", text: "label", icon: "icon", badge: "count" },
  look: { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-2", color: "fg2" },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-bell" } },
  ...change,
});

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

test("the reader takes the badge of an icon button from a children parameter, and refuses the rest", () => {
  assert.equal(readOne(sampleBell()).length, 1);
  for (const [component, refusal] of [
    [sampleBell({ parts: { kind: "button", text: "label", icon: "icon", badge: "label" } }), /its badge label is no children parameter/],
    [sampleBell({ parts: { kind: "button", text: "label", icon: "icon", badge: "other" } }), /its badge other is no children parameter/],
    [sampleBell({ parts: { kind: "text", text: "label", badge: "count" } }), /the part has the unknown field badge/],
    [sampleBell({ parts: { kind: "button", text: "label", icon: "icon" } }), /the children parameter count is drawn by no part/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
  const plainButton = sampleBell({ params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "count", kind: "children" }],
    parts: { kind: "button", text: "label", badge: "count" }, look: { radius: "r-2", color: "fg2" } });
  assert.throws(() => readOne(plainButton), /a badge needs a button of an icon/);
});

// The page holds the badge in a span of the class <class>__badge after the icon, which its rule places over the top end corner.
test("the page draws the badge in a span over the top end corner of the button", () => {
  const [bell] = readOne(sampleBell());
  const factory = writerOf("page", 0)(bell);
  assert.match(factory, /export function sampleBellElement\(doc, \{ name, label, icon, count = null \} = \{\}\) \{/);
  assert.match(factory, /el\.innerHTML = designIcon\(icon, "act"\);\n {2}const countEl = doc\.createElement\("span"\);\n {2}countEl\.className = "sample-bell__badge";\n {2}if \(count !== null\) countEl\.append\(count\);\n {2}el\.append\(countEl\);\n {2}return el;/);
  const rules = writerOf("page", 1)(bell);
  assert.match(rules, /^button\.sample-bell\{display:inline-flex;[^}]*position:relative[^}]*\}$/m);
  assert.match(rules, /^button\.sample-bell > \.sample-bell__badge\{position:absolute;top:0;right:0;display:flex\}$/m);
});

// mygo takes the badge as a function after the flags, which draws inside an absolute box at the top end corner of the button.
test("mygo draws the badge in an absolute box at the top end corner of the button", () => {
  const [bell] = readOne(sampleBell());
  const method = writerOf("mygo")(bell);
  assert.match(method, /^func \(s \*Shell\) sampleBell\(c \*ui\.Context, name, command, label, icon string, params any, count func\(\)\) ui\.Element \{$/m);
  assert.match(method, /\t\tui\.Icon\(c, s\.declaredIcon\(icon, "act"\)\)\.Size\(size, size\)\.TextColor\(color\)\n\t\tif count != nil \{\n\t\t\tui\.Box\(c\)\.Absolute\(\)\.Top\(0\)\.Right\(0\)\.Children\(count\)\n\t\t\}\n\t\}\)/);
});

// gpuikit keeps the badge as an optional element that the caller sets, a child of an absolute div at the top end corner.
test("gpuikit draws the badge in an absolute div at the top end corner of the button", () => {
  const [bell] = readOne(sampleBell());
  const component = writerOf("gpuikit")(bell);
  assert.match(component, /\n {4}count: Option<gpui_kit::AnyElement>,\n/);
  assert.match(component, /\n {4}pub fn count\(mut self, count: impl IntoElement\) -> Self \{\n {8}self\.count = Some\(count\.into_any_element\(\)\);\n {8}self\n {4}\}\n/);
  assert.match(component, /\n {12}\.child\(icon\)\n {12}\.when_some\(self\.count, \|button, count\| \{\n {16}button\.child\(div\(\)\.absolute\(\)\.top_0\(\)\.right_0\(\)\.child\(count\)\)\n {12}\}\);\n/);
});

// The bell of the title bar is chromeBell of menu.json in every host, its badge the count chromeBellCount, and no host keeps its hand bell.
test("the bell of the title bar is chromeBell of menu.json in every host", () => {
  const spec = JSON.parse(read("docs/spec/components/menu.json"));
  const bell = spec.components.find((component) => component.name === "chromeBell");
  assert.ok(bell !== undefined, "menu.json declares no chromeBell");
  assert.deepEqual(bell.parts, { kind: "button", text: "label", icon: "icon", badge: "count" });
  assert.equal(bell.look.icon.stroke, "act");
  assert.ok(bell.params.some((param) => param.kind === "flag" && param.name === "pressed"), "the bell has no flag pressed");
  const page = read("packages/workbench/notice-view.js");
  assert.match(page, /chromeBellElement\(document, \{/, "the page draws no chromeBellElement");
  assert.doesNotMatch(page, /bellFace|"act notice-bell"/, "the page keeps its hand bell");
  assert.doesNotMatch(read("packages/workbench/components-notice.js"), /export function bellFace/, "bellFace stays");
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.act\.notice-bell|\.notice-bell \{ position: relative; \}|\.notice-bell svg \{|\.notice-bell > \.notice-bell__count/,
    "app.css keeps hand rules of the bell");
  const go = read("packages/workbench-mygo/src/components_chrome.go");
  assert.match(go, /s\.chromeBell\(c, "core\.chrome\.notices", "core\.notices\.toggle", s\.bellTitle\(\), "bell", nil, s\.errors\.noticeOpen, /, "mygo draws no chromeBell");
  assert.doesNotMatch(go, /func \(s \*Shell\) drawBell\(/, "mygo keeps drawBell");
  const rust = read("packages/workbench-gpuikit/src/components_chrome.rs");
  assert.doesNotMatch(rust, /pub struct Bell \{/, "gpuikit keeps its hand Bell");
  assert.match(read("packages/workbench-gpuikit/src/chrome.rs"), /ChromeBell::new\(/, "gpuikit draws no ChromeBell");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  assert.equal(inventory.parts.find((part) => part.name === "chromeBell").spec, "chromeBell");
});
