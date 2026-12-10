// The coverage of the components spec (F1987, docs/spec/host-parity.md#components-from-one-spec): every design part that a workbench
// draws is written from docs/spec/components/<family>.json in the three workbenches. scripts/component-coverage.mjs reads the inventory of the parts
// and the places where each workbench draws them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readFileSync } from "node:fs";
import * as coverageModule from "../component-coverage.mjs";
import { coverage, families, repositoryCoverage, symbolLength, symbolLine } from "../component-coverage.mjs";

const GO = [
  "package x",
  "",
  "// generated:begin chip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block",
  "func (s *Shell) chip(c *ui.Context) {",
  "\tui.Text(c, \"\")",
  "}",
  "// generated:end chip",
  "",
  "func row(c *ui.Context) {",
  "\tui.Row(c)",
  "}",
].join("\n");
const RS = ["pub struct Chip {", "    text: String,", "}", "", "pub fn row(look: &Look) -> Div {", "    div()", "}"].join("\n");
const CSS = [".a, .b { color: red; }", ".row {", "  display: grid;", "}"].join("\n");
const JSON_FORM = ["export function formToggle(doc) {", "  return null;", "}"].join("\n");
const JS = ["export function chip(document) {", "  return null;", "}", "const row = (x) => x;"].join("\n");

test("a symbol is found by the kind of its file", () => {
  assert.equal(symbolLine(GO, "x.go", "chip"), 3);
  assert.equal(symbolLine(GO, "x.go", "row"), 8);
  assert.equal(symbolLine(RS, "x.rs", "Chip"), 0);
  assert.equal(symbolLine(RS, "x.rs", "row"), 4);
  assert.equal(symbolLine(CSS, "x.css", ".a"), 0);
  assert.equal(symbolLine(CSS, "x.css", ".row"), 1);
  assert.equal(symbolLine(JS, "x.js", "chip"), 0);
  assert.equal(symbolLine(JS, "x.js", "row"), 3);
  assert.equal(symbolLine(GO, "x.go", "missing"), -1);
  assert.equal(symbolLength(GO, "x.go", 8), 3);
  assert.equal(symbolLength(CSS, "x.css", 1), 3);
  assert.equal(symbolLength(CSS, "x.css", 0), 1);
});

test("a part is from the spec only when every workbench draws it inside its generated block", () => {
  const files = { "a.go": GO, "a.rs": RS, "a.css": CSS, "packages/plugin-api/ui-elements.js": "" };
  const read = (path) => files[path];
  const states = coverage({
    parts: [
      { name: "chip", family: "controls", spec: "chip", page: [{ file: "a.css", symbol: ".a" }], mygo: [{ file: "a.go", symbol: "chip" }],
        gpuikit: [{ file: "a.rs", symbol: "Chip" }] },
      { name: "row", family: "settings", spec: null, page: [], mygo: [{ file: "a.go", symbol: "row" }], gpuikit: [] },
    ],
  }, read);
  assert.deepEqual(states, [
    { name: "chip", family: "controls", hosts: { page: "hand", mygo: "spec", gpuikit: "hand", plugin: "none" },
      hand: [{ file: "a.css", symbol: ".a", lines: 1 }, { file: "a.rs", symbol: "Chip", lines: 3 }], outside: [], binding: false, composition: null, fromSpec: false },
    { name: "row", family: "settings", hosts: { page: "none", mygo: "hand", gpuikit: "none", plugin: "none" }, hand: [{ file: "a.go", symbol: "row", lines: 3 }],
      outside: [], binding: null, composition: null, fromSpec: false },
  ]);
  assert.deepEqual(families(states), [
    { family: "controls", parts: 1, hand: 1, lines: 4, outside: 0 },
    { family: "settings", parts: 1, hand: 1, lines: 3, outside: 0 },
  ]);
  // A definition that draws two parts of one family counts once.
  assert.deepEqual(families([...states, { ...states[1], name: "row2" }])[1], { family: "settings", parts: 2, hand: 2, lines: 3, outside: 0 });
  assert.throws(() => coverage({ parts: [{ name: "x", family: "f", spec: null, page: [], mygo: [{ file: "a.go", symbol: "gone" }], gpuikit: [] }] },
    read), /names gone in a\.go, which does not define it/);
});

// A part of a family that a plugin draws (controls, room) has its custom element when ui-elements.js holds the generated block of its
// component (docs/spec/host-parity.md#targets-of-the-generator); a part of another family has no element of the binding (F1987).
test("a part of a plugin family has its binding when ui-elements.js holds the block of its component", () => {
  const block = (name) => [`// generated:begin ${name} by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block`,
    `ELEMENTS.set("sok-${name}", (Base) => class extends Base {});`, `// generated:end ${name}`].join("\n");
  const read = (path) => (path === "packages/plugin-api/ui-elements.js" ? block("chip") : undefined);
  const part = (name, family, spec) => ({ name, family, spec, page: [], mygo: [], gpuikit: [] });
  const states = coverage({ parts: [part("chip", "controls", "chip"), part("toggle", "controls", "toggle"), part("bubble", "room", null),
    part("bar", "status", "bar")] }, read);
  assert.deepEqual(states.map((state) => [state.name, state.binding]), [["chip", true], ["toggle", false], ["bubble", false], ["bar", null]]);
});

// A composition of the clubhouse spec (F1987-6.94) is no component of core, so core's binding holds no element of it and it has no binding.
test("a composition part of a plugin family has no binding of core (F1987-6.94)", () => {
  const part = { name: "roomBubble", family: "room", spec: null, composition: "bubble", page: [], mygo: [], gpuikit: [], clubhouse: [] };
  const [state] = coverage({ parts: [part] }, () => "");
  assert.equal(state.binding, null);
});

// A composition of the clubhouse draws its parts with the kinds that it names in docs/spec/clubhouse-compositions.json (F1987-6.94). A
// composition has no binding of its own, so each kind that it uses must be a builder of the plugin kit, which the plugin draws through.
test("every kind that a composition of the clubhouse draws is a builder of the plugin kit", async () => {
  const { kinds } = JSON.parse(readFileSync(new URL("../../docs/spec/clubhouse-compositions.json", import.meta.url), "utf8"));
  const kit = await import("../../packages/plugin-api/ui-kinds.js");
  assert.deepEqual(kinds.filter((kind) => typeof kit[kind] !== "function"), []);
});

// The plugin kit is the fourth implementation: it copies the page file of the controls and the kit rules of settings.css, so a part that
// the page draws there is a part of the kit in the state of the page, and the kit draws no other part (F1987).
test("a part that the page draws in the files of the plugin kit is a part of the kit in the state of the page", () => {
  const files = { "packages/workbench/components-form.js": JSON_FORM, "packages/workbench/settings.css": ".set-chip {\n}\n.set-row {\n}\n" };
  const read = (path) => (path === "packages/plugin-api/ui-style.js" ? 'export const UI_STYLE = ":where(.set-chip) {}";' : files[path]);
  const [chip, row, form] = coverageModule.coverage({
    parts: [
      { name: "chip", family: "controls", spec: null, page: [{ file: "packages/workbench/settings.css", symbol: ".set-chip" }], mygo: [], gpuikit: [] },
      { name: "row", family: "settings", spec: null, page: [{ file: "packages/workbench/settings.css", symbol: ".set-row" }], mygo: [], gpuikit: [] },
      { name: "toggle", family: "controls", spec: null, page: [{ file: "packages/workbench/components-form.js", symbol: "formToggle" }], mygo: [],
        gpuikit: [] },
    ],
  }, read);
  assert.equal(chip.hosts.plugin, "hand");
  assert.equal(row.hosts.plugin, "none");
  assert.equal(form.hosts.plugin, "hand");
  assert.deepEqual(coverageModule.HOSTS, ["page", "mygo", "gpuikit", "plugin"]);
});

test("every part of the inventory is written from the components spec in the three workbenches", () => {
  const hand = repositoryCoverage().filter((state) => !state.fromSpec);
  assert.deepEqual(hand.map(({ name, family, hosts }) => `${family} ${name} ${hosts.page}/${hosts.mygo}/${hosts.gpuikit}/${hosts.plugin}`), []);
});

// A literal of a spec file is a number or a color written as a value: it names no token, so a change of a token leaves it as it is
// (docs/spec/host-parity.md#values-are-tokens). The count of a grow is the form of a space, not a value of a token.
test("a number or a color of a look is a literal value by its component, its place and its field", () => {
  assert.equal(typeof coverageModule.literals, "function", "component-coverage.mjs has no check of the literal values");
  const text = { name: "sampleText", family: "notice", parts: { kind: "text" }, states: [{ state: "hover", look: { weight: 600, color: "fg2" } }],
    look: { size: "size-small", weight: 650, color: "#fff", fill: "bg4", underline: true } };
  const row = { name: "sampleRow", family: "status", parts: { kind: "row" }, states: [],
    look: { height: { text: "small", space: "u-2" }, background: { mix: "mix-1", of: "fg", with: "rgb(0, 0, 0)" }, text: { weight: 700, color: "black" } } };
  const space = { name: "sampleSpace", family: "status", parts: { kind: "space" }, states: [], look: { grow: 1 } };
  assert.deepEqual(coverageModule.literals([text, row, space]), [
    "notice sampleText: the look weight 650",
    "notice sampleText: the look color #fff",
    "notice sampleText: the state hover weight 600",
    "status sampleRow: the look background with rgb(0, 0, 0)",
    "status sampleRow: the look text weight 700",
    "status sampleRow: the look text color black",
  ]);
});

// Every value of a look names a token, so a token that the person changes reaches every component of every target
// (docs/spec/host-parity.md#values-are-tokens). A number or a color in a spec file is a literal (F1987).
test("the spec files hold no literal value", async () => {
  assert.equal(typeof coverageModule.literals, "function", "component-coverage.mjs has no check of the literal values");
  const { repositorySpec } = await import("../generate-components.mjs");
  assert.deepEqual(coverageModule.literals(repositorySpec()), []);
});

// Every value of a look is a step of the scale or the name of a chrome metric that workbench.json declares, so a part follows the text
// size and the radius by the rules of scale in workbench.json or keeps the declared length that the hand-written part drew
// (docs/spec/host-parity.md#the-scale). A number, or a name that neither the scale nor the chrome declares, is a finding (F1987-1-2).
test("a value of a look that is no step of the scale and no chrome metric is a finding by its component, its place and its field", () => {
  assert.equal(typeof coverageModule.outsideScale, "function", "component-coverage.mjs has no check of the values outside the scale");
  const look = { size: "size-small", line: "line-small", weight: "weight-strong", color: "fg", font: "ui-mono-font", padding: ["u-2"], radius: "r-1", fill: "bg4" };
  const text = { name: "sampleText", family: "notice", parts: { kind: "text" }, look, states: [{ state: "hover", look: { color: "fg2" } }] };
  const row = { name: "sampleRow", family: "status", parts: { kind: "row" }, states: [],
    look: { height: { text: "small", space: "u-2" }, padX: "statusbar-pad", gap: "u-4", text: { size: "statusbar-text", weight: 650 } } };
  const drift = { ...text, name: "sampleDrift", look: { ...look, line: "line-height", radius: "notice-radius-xs", padding: ["no-such-pad"] },
    states: [{ state: "hover", look: { weight: 600 } }] };
  const scaled = { ...text, name: "sampleScaled", look: { scale: "text-caption-at-base", weight: "notice-title-weight", color: "fg" }, states: [] };
  const keyword = { ...text, name: "sampleKeyword", look: { scale: "caption", color: "fg" }, states: [] };
  assert.deepEqual(coverageModule.outsideScale([text, row, drift, scaled, keyword]), [
    "status sampleRow: the look text weight 650",
    "notice sampleDrift: the look padding no-such-pad",
    "notice sampleDrift: the state hover weight 600",
    "notice sampleKeyword: the look scale caption",
  ]);
});

test("a named ratio of a step of its kind or of a chrome metric is on the scale, and a ratio that the scale does not declare is a finding", () => {
  const look = { size: { ratio: "ratio-activity-icon", of: "size-base" }, gap: { ratio: "ratio-activity-gap", of: "u-8" } };
  const on = { name: "sampleIcon", family: "card", parts: { kind: "text" }, states: [], look };
  const off = { ...on, name: "sampleOff", look: { size: { ratio: "ratio-huge", of: "size-base" }, gap: { ratio: "ratio-activity-gap", of: "no-such-gap" }, padX: { ratio: "ratio-activity-gap", of: "statusbar-pad" } } };
  assert.deepEqual(coverageModule.outsideScale([on, off]), [
    "card sampleOff: the look size ratio-huge of size-base",
    "card sampleOff: the look gap ratio-activity-gap of no-such-gap",
  ]);
});

test("a ratio width of the scale is on the scale, and a ratio width that the scale does not declare is a finding", () => {
  const on = { name: "sampleBubble", family: "room", parts: { kind: "row" }, states: [], look: { maxWidth: { ratio: "ratio-bubble" } } };
  const off = { ...on, name: "sampleWide", look: { maxWidth: { ratio: "ratio-huge" } } };
  assert.deepEqual(coverageModule.outsideScale([on, off]).length, 1);
});

// The radius r of a card and r-rail of the rail around the cards are theme shape tokens, as a color token is: the settings write them from
// the theme and the gap (docs/spec/settings.md#values), so they are on the scale.
test("the radius of a card and of the rail are theme shape tokens on the scale", () => {
  const plate = { name: "samplePlate", family: "card", parts: { kind: "plate" }, states: [], look: { fill: "rule", radius: "r" } };
  const rail = { ...plate, name: "sampleRail", look: { edge: "rule", radius: "r-rail" } };
  const off = { ...plate, name: "sampleOff", look: { fill: "rule", radius: "r-card" } };
  assert.deepEqual(coverageModule.outsideScale([plate, rail, off]), ["card sampleOff: the look radius r-card"]);
});

// A length of the caller is measured where the part stands, as the height of a card status line; a padding of a chrome metric and the
// border of a card is that metric inside the line of the frame; the half gap is the theme gap that the settings write, as r is. Each is
// on the scale (F1987-32.10).
test("a length parameter, a padding of a metric and the border, and the half gap are on the scale", () => {
  const caller = { name: "sampleLine", family: "card", parts: { kind: "row" }, params: [{ name: "height", kind: "length" }], states: [], look: { height: "height" } };
  const bordered = { name: "sampleHead", family: "card", parts: { kind: "row" }, params: [], states: [], look: { padX: { metric: "card-head-pad", border: "card" } } };
  const gutter = { name: "sampleGutter", family: "card", parts: { kind: "gutter" }, params: [], states: [], look: { gap: "half-gap" } };
  const off = { ...caller, name: "sampleOff", params: [] };
  assert.deepEqual(coverageModule.outsideScale([caller, bordered, gutter, off]), ["card sampleOff: the look height height"]);
});

// The line of a group card and of a card head is the color of the rule under the head, a theme token, not a line height (F1987-32.32).
test("the line of a group card and of a card head is a color, not a line step", () => {
  const group = { name: "sampleGroup", family: "card", parts: { kind: "group" }, params: [], states: [], look: { line: { gap: "edge", seam: "rule" } } };
  const head = { name: "sampleHead", family: "card", parts: { kind: "head" }, params: [], states: [], look: { line: "line" } };
  const text = { name: "sampleText", family: "card", parts: { kind: "text" }, params: [], states: [], look: { line: "line" } };
  assert.deepEqual(coverageModule.outsideScale([group, head, text]), ["card sampleText: the look line line"]);
});

test("every value of the spec files is a step of the scale", async () => {
  assert.equal(typeof coverageModule.outsideScale, "function", "component-coverage.mjs has no check of the values outside the scale");
  const { repositorySpec } = await import("../generate-components.mjs");
  assert.deepEqual(coverageModule.outsideScale(repositorySpec()), []);
});

// The plugin draws the parts of the families controls and room with the plugin binding, a custom element of each component
// (docs/spec/host-parity.md#targets-of-the-generator), so such a part is done only when its element exists (F1987).
// A part that the plugin composes from the generic kinds of core has no component of core, so it has no custom element of its own: the
// elements of the generic kinds that it composes draw it (F1987-6.94).
test("a room part composed by the plugin needs no custom element of its own", () => {
  const states = new Map(repositoryCoverage().map((state) => [state.name, state]));
  for (const name of ["roomView", "roomBubble", "roomComposer", "roomMemberRow"]) {
    assert.equal(states.get(name)?.composition !== null, true, `${name} names no composition`);
    assert.equal(states.get(name)?.binding, null, `${name} wants a custom element of its own`);
  }
  assert.equal(states.get("roomStateDot")?.binding, true);
});

test("every part that a plugin draws has its custom element in the plugin binding", () => {
  const missing = repositoryCoverage().filter((state) => ["controls", "room"].includes(state.family) && state.binding === false);
  assert.deepEqual(missing.map((state) => `${state.family} ${state.name}`), []);
});

// The key line and the folder control of the settings are the generated parts of the spec on every workbench and on the plugin kit, and
// the choice row has no place drawn by hand (F1987-24.09): their places are the generated blocks of their components.
test("controlsKeyLine and controlsFolder are drawn from the spec, and controlsChoiceRow has no place drawn by hand", () => {
  const states = new Map(repositoryCoverage().map((state) => [state.name, state]));
  for (const name of ["controlsKeyLine", "controlsFolder"]) {
    assert.equal(states.get(name)?.fromSpec, true, `${name} is drawn by hand: ${JSON.stringify(states.get(name)?.hand)}`);
  }
  assert.deepEqual(states.get("controlsChoiceRow")?.hand, [], "controlsChoiceRow is drawn by hand");
});

// The row of Installed and the row of Browse are the generated part settingsPluginRow of the spec on every workbench, and the name button
// of a row of Browse is its own generated part settingsPluginName, so the row of Browse names no place of the name (F1987-40.15).
test("settingsPluginRow and settingsBrowseRow are drawn from the spec, and the name of a Browse row is its own part", () => {
  const states = new Map(repositoryCoverage().map((state) => [state.name, state]));
  for (const name of ["settingsPluginRow", "settingsBrowseRow", "settingsPluginName"]) {
    assert.equal(states.get(name)?.fromSpec, true, `${name} is drawn by hand: ${JSON.stringify(states.get(name)?.hand)}`);
  }
});

test("settingsSurface is drawn from the spec in the page, the plugin kit, mygo and gpuikit", () => {
  const surface = repositoryCoverage().find((state) => state.name === "settingsSurface");
  assert.deepEqual(surface?.hosts, { page: "spec", mygo: "spec", gpuikit: "spec", plugin: "spec" }, `hosts of settingsSurface: ${JSON.stringify(surface?.hosts)}`);
  assert.deepEqual(surface?.hand, [], `settingsSurface is drawn by hand: ${JSON.stringify(surface?.hand)}`);
});

// The plugin kit draws a part by its own code when that code names the class of the part as a literal: such a class is a hand part of
// the kit, whatever the spec gives, since the class is then written where no generator writes it (F1987-40.22).
test("a class of a part that the plugin kit names as a literal is a hand part of the kit", () => {
  assert.equal(typeof coverageModule.kitClassFindings, "function", "the coverage has no finding of a class that the kit names by hand");
  assert.deepEqual(coverageModule.kitClassFindings('const el = doc.createElement("div");\nel.className = "set-surface";\n', ["set-surface", "set-row"]), ["set-surface"]);
  assert.deepEqual(coverageModule.kitClassFindings('import { settingsSurfaceElement } from "./ui-shapes.js";\n', ["set-surface"]), []);
});

test("the surface of the plugin kit is drawn by the generated factory, not by a class of its own", () => {
  const ui = readFileSync(new URL("../../packages/plugin-api/ui.js", import.meta.url), "utf8");
  assert.equal(typeof coverageModule.kitClassFindings, "function", "the coverage has no finding of a class that the kit names by hand");
  assert.deepEqual(coverageModule.kitClassFindings(ui, ["set-surface"]), []);
});
