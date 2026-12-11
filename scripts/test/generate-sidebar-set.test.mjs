// The set of a card sidebar stops before the band of its grip on the inner edge of its side (docs/spec/example-model.md#example-model):
// the holder margin of sidebarSet in sidebarCard of the spec, which the generator writes for the page, mygo and gpuikit, and which no
// hand rule of the page and no hand margin of a host draws. The test reads the spec and the sources and runs the writers; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { repositorySpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const set = () => repositorySpec().find((component) => component.name === "sidebarSet");
// The inner edge of each side, where its grip stands: the margin of the set on that edge is the divider.
const INNER = { left: ["right", "mr", 1], right: ["left", "ml", 3], top: ["bottom", "mb", 2], bottom: ["top", "mt", 0] };

test("sidebarSet records its optional element name, item, accessible group label, and rectangle", () => {
  const component = set();
  const go = writerOf("mygo")(component);
  const rust = writerOf("gpuikit")(component);
  assert.match(go, /s\.binder\.Name\(c, name, item\)/);
  assert.match(go, /\.Role\(ui\.RoleGroup\)\.Label\(label\)/);
  assert.match(rust, /Bound::new\(self\.binder, self\.name, row\)/);
  assert.match(rust, /\.item\(self\.item\.clone\(\)\)/);
  assert.match(rust, /\.measure\(self\.item\.clone\(\)\)/);
  assert.match(rust, /crate::components::accessible\(div\(\)\.id\(id\), "group", self\.label\.clone\(\)\)/);
});

test("the set of a card side keeps the divider free on the inner edge of its side, on every host", () => {
  const component = set();
  const css = writerOf("page", 1)(component);
  const go = writerOf("mygo")(component);
  const rust = writerOf("gpuikit")(component);
  for (const [side, [, call, at]] of Object.entries(INNER)) {
    const sides = ["0", "0", "0", "0"];
    sides[at] = "var(--divider)";
    assert.ok(css.includes(`.card-sidebar[data-side="${side}"] > .set{margin:${sides.join(" ")}}`), `the page rule of the ${side} side`);
    assert.match(go, new RegExp(`if insidebarcardside${side} \\{\\n\\t\\trow\\.Margin\\(`), `mygo margins the set of the ${side} side`);
    assert.match(rust, new RegExp(`\\.when\\(self\\.insidebarcardside${side}, \\|row\\| \\{\\s*row\\.${call}\\(self\\.look\\.length\\("divider"\\)\\)`), `gpuikit margins the set of the ${side} side`);
  }
});

test("no hand rule of the page and no hand margin of a host draws the inset of the set of a card side", () => {
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.card-sidebar\[data-side=(left|right|top|bottom)\] > \.set\{margin/, "a hand rule margins the set");
  // mygo passes the side of the card sidebar to the generated set, and its named set takes no margin of its own.
  const screen = read("packages/workbench-mygo/src/sidebar_screen.go");
  assert.match(screen, /s\.sidebarSet\(c, "core\.sidebar", frame\.Sidebar, frame\.Sidebar, setWidth, setRoom, sections,/);
  assert.match(screen, /frame\.Layout == "list" && frame\.Orientation == "horizontal"/);
  assert.doesNotMatch(screen, /sidebarNamedSet|sidebarPlainSet|verticalScroll|listColumn|sectionRow|ui\.Row\(c\)/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_sidebar.go"), /func sidebarNamedSet\([^)]*inset/, "the named set of mygo takes no insets by hand");
  // gpuikit draws the set of a side by the generated SidebarSet with the flag of its side, in place of a hand div of its margins.
  const cards = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.match(cards, /SidebarSet::new\(\s*&self\.binder,\s*"core\.sidebar",\s*key\.clone\(\),\s*self\.title\(\)/);
  assert.doesNotMatch(cards, /"left" => set\.mr\(divider\)/, "the side column of gpuikit margins its set by hand");
  assert.match(cards, /self\.side == "left"/);
});

// A folded side hides its set and its status line (docs/spec/example-model.md#example-model): the flag folded of sidebarCard, which
// the holder rules of sidebarSet and sidebarStatus read, and which the page marks by its class and mygo and gpuikit pass.
test("a folded card side hides its set and its status line by the holder rules of sidebarCard, on every host", () => {
  const components = repositorySpec();
  const card = components.find((component) => component.name === "sidebarCard");
  assert.ok(card.params.some((param) => param.name === "folded" && param.kind === "flag"), "sidebarCard takes the flag folded");
  const page = writerOf("page")(card);
  assert.match(page, /root\.classList\.toggle\("card-sidebar--folded", folded\);/, "the page marks a folded side by its class");
  for (const [name, selector] of [["sidebarSet", ".set"], ["sidebarStatus", ".card-sidebar__status"]]) {
    const part = components.find((component) => component.name === name);
    assert.ok(writerOf("page", 1)(part).includes(`.card-sidebar.card-sidebar--folded > ${selector}{display:none}`), `the page hides ${name} on a folded side`);
    assert.match(writerOf("mygo")(part), /if insidebarcardfolded \{\n\t\trow[^\n]*\.Hidden\(true\)/, `mygo hides ${name} on a folded side`);
    assert.match(writerOf("gpuikit")(part), /\.when\(self\.insidebarcardfolded, \|row\| row\.hidden\(\)\)/, `gpuikit hides ${name} on a folded side`);
  }
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.card\[data-sidebar-(top|bottom|left|right)=folded\] > \.card-sidebar/, "a hand rule hides the parts of a folded side");
  assert.match(read("packages/workbench/plane.js"), /sidebarCardApply\(body, \{ side, folded: state\.collapsed \}\);/, "the page marks the body of a folded side");
  assert.match(read("packages/workbench-mygo/src/shell_sidebars.go"), /\}, current\.shown\.Collapsed, string\(side\)\)/, "mygo passes the fold of the side");
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /SidebarCard::new\(self\.folded, self\.side/, "gpuikit passes the fold of the side");
});
