// The structure fields of a look of the components spec (docs/spec/host-parity.md#components-from-one-spec): the padding of four sides,
// the column direction, the grid columns, the border of chosen sides, the widths of a role and the role of a heading or a paragraph. Each
// writer draws a field from the steps of the scale and the theme tokens only: the page by var(), mygo by the steps of the shell and its
// palette, gpuikit by the steps of the frame look and its palette, and the plugin kit by the page rules it copies (F1987).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { outsideScale } from "../component-coverage.mjs";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const page = (component) => write("page", "js")(component);
const css = (component) => write("page", "css")(component);
const go = (component) => write("mygo", "go")(component);
const rust = (component) => write("gpuikit", "rust")(component);
/** The one component of a spec that holds component, as the reader gives it. */
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A row of the family settings whose look is look. */
const row = (look) => ({
  name: "sampleRow",
  family: "settings",
  summary: "a sample row",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-row" } },
});

/** A text of the family settings whose look is look. */
const text = (look, extra = {}) => ({
  name: "sampleText",
  family: "settings",
  summary: "a sample text",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-text" } },
  ...extra,
});

// ---- padding of four sides -----------------------------------------------------------------------------------------------------------

// padding is the CSS shorthand of one to four space steps, top, right, bottom and left, where u-0 is no space. A row, a text and the
// box of a text take it, and a row keeps padX for its two sides only.
test("padding takes one to four space steps, chrome metrics or u-0, and refuses another kind, five sides and a second padding", () => {
  assert.deepEqual(read(row({ padding: ["u-6", "u-6", "u-2", "u-6"] })).look.padding, ["u-6", "u-6", "u-2", "u-6"]);
  assert.deepEqual(read(text({ padding: ["u-0", "u-4"], color: "fg" })).look.padding, ["u-0", "u-4"]);
  assert.deepEqual(read(row({ padding: ["set-row-pad-y"] })).look.padding, ["set-row-pad-y"]);
  refused(row({ padding: ["r-1"] }), /the look padding r-1 is no step u- of the scale and no chrome metric/);
  refused(row({ padding: ["no-such-pad"] }), /the look padding no-such-pad is no step u- of the scale and no chrome metric/);
  refused(row({ padding: [] }), /the look padding holds one to four sides/);
  refused(row({ padding: ["u-1", "u-1", "u-1", "u-1", "u-1"] }), /the look padding holds one to four sides/);
  refused(row({ padding: ["u-2"], padX: "u-4" }), /the look has both padding and padX/);
});

test("the writers draw the padding of four sides from the space steps", () => {
  const sides = row({ padding: ["u-6", "u-4", "u-0", "u-6"] });
  assert.match(css(sides), /^\.sample-row\{display:flex;padding:var\(--u-6\) var\(--u-4\) 0 var\(--u-6\)\}$/);
  assert.match(go(sides), /\.Padding\(s\.step\("u-6"\), s\.step\("u-4"\), 0, s\.step\("u-6"\)\)/);
  assert.match(rust(sides), /\.pt\(self\.look\.step\("u-6"\)\)\s*\.pr\(self\.look\.step\("u-4"\)\)\s*\.pl\(self\.look\.step\("u-6"\)\)/);
  assert.doesNotMatch(rust(sides), /\.pb\(/, "a side of u-0 draws no padding call");
  // One step is every side, two are the top and bottom then the sides, three the top, the sides and the bottom, as CSS reads them.
  const label = text({ padding: ["u-6", "u-6", "u-2"], color: "muted" });
  assert.match(css(label), /padding:var\(--u-6\) var\(--u-6\) var\(--u-2\)/);
  assert.match(go(label), /ui\.Text\(at, text\)\.Padding\(s\.step\("u-6"\), s\.step\("u-6"\), s\.step\("u-2"\), s\.step\("u-6"\)\)/);
  assert.match(rust(label), /\.pt\(self\.look\.step\("u-6"\)\)\s*\.pr\(self\.look\.step\("u-6"\)\)\s*\.pb\(self\.look\.step\("u-2"\)\)\s*\.pl\(self\.look\.step\("u-6"\)\)/);
});

test("a padding that is no space step and no chrome metric is outside the scale", () => {
  assert.deepEqual(outsideScale([{ ...row({ padding: ["u-6", "set-row-pad-x", "u-6", "no-such-pad"] }), family: "settings" }]),
    ["settings sampleRow: the look padding no-such-pad"]);
  assert.deepEqual(outsideScale([text({ padding: ["u-0", "u-4"] })]), []);
});

// ---- column stack --------------------------------------------------------------------------------------------------------------------

// direction column stacks the items of a row from the top, as a section stacks its title, its description and its box.
test("direction column stacks the items of a row, and the reader refuses another direction", () => {
  const stack = row({ direction: "column", gap: "u-2" });
  assert.equal(read(stack).look.direction, "column");
  refused(row({ direction: "row" }), /the look direction row is not column/);
  assert.match(css(stack), /^\.sample-row\{display:flex;flex-direction:column;gap:var\(--u-2\)\}$/);
  assert.match(go(stack), /ui\.Column\(s\.binder\.Name\(c, name, ""\)\)\.Gap\(s\.step\("u-2"\)\)/);
  assert.doesNotMatch(go(stack), /ui\.Row\(/);
  assert.match(rust(stack), /accessible\(div\(\)\.id\(id\), "group", self\.name\.clone\(\)\)\s*\.flex\(\)\s*\.flex_col\(\)\s*\.gap\(self\.look\.step\("u-2"\)\)/);
});

// ---- grid columns --------------------------------------------------------------------------------------------------------------------

// columns lays the items of a row in one track each: fr takes the rest of the room and may shrink below its content (minmax(0,1fr)),
// auto fits its content, and w-<role> is the width of a role of the scale. A settings row is a label of fr and a control of w-control.
test("columns takes the tracks fr, auto and the widths of the scale, and refuses another track and a column stack", () => {
  assert.deepEqual(read(row({ columns: ["fr", "w-control"] })).look.columns, ["fr", "w-control"]);
  refused(row({ columns: ["u-4"] }), /the look columns track u-4 is not fr, auto or a width w- of the scale/);
  refused(row({ columns: ["w-nothing"] }), /the look columns track w-nothing is not fr, auto or a width w- of the scale/);
  refused(row({ columns: [] }), /the look columns holds no track/);
  refused(row({ columns: ["fr"], direction: "column" }), /the look has both columns and direction column/);
});

test("the writers lay the items of a row in the tracks of its columns", () => {
  const grid = row({ columns: ["fr", "w-control", "auto"], align: "center", gap: "u-8" });
  assert.match(css(grid), /^\.sample-row\{display:grid;grid-template-columns:minmax\(0,1fr\) var\(--w-control\) auto;align-items:center;gap:var\(--u-8\)\}$/);
  assert.match(go(grid), /ui\.Grid\(s\.binder\.Name\(c, name, ""\)\)\.ColumnTracks\(ui\.Fr\(1\), ui\.Fixed\(s\.step\("w-control"\)\), ui\.FitContent\(\)\)/);
  // gpuikit lays one item in each track of a flex row: fr grows and shrinks to no width, a width is fixed and auto fits its content.
  const drawn = rust(grid);
  assert.match(drawn, /0 => div\(\)\.flex_1\(\)\.min_w_0\(\),/);
  assert.match(drawn, /1 => div\(\)\.flex_none\(\)\.w\(self\.look\.step\("w-control"\)\),/);
  assert.match(drawn, /_ => div\(\)\.flex_none\(\),/);
  assert.match(drawn, /\.children\(self\.children\.into_iter\(\)\.enumerate\(\)\.map\(/);
});

test("a track that is no width of the scale and no chrome metric is outside the scale", () => {
  assert.deepEqual(outsideScale([row({ columns: ["fr", "set-control-w", "auto", "w-control", "no-such-w"] })]),
    ["settings sampleRow: the look columns no-such-w"]);
});

// ---- border and radius ---------------------------------------------------------------------------------------------------------------

// border draws a line of the width bw of the theme on the sides it names, in a theme color, solid or dashed; radius rounds a row by a
// radius step, which follows the corner r of the theme. A settings box is all four sides in rule at r-0, the menu its right side.
test("border names its sides, a theme color and a style, and the reader refuses another side, color, style and a second top line", () => {
  assert.deepEqual(read(row({ border: { sides: ["right"], color: "rule" } })).look.border, { sides: ["right"], color: "rule" });
  refused(row({ border: { sides: ["middle"], color: "rule" } }), /the look border side middle is not top, right, bottom or left/);
  refused(row({ border: { sides: [], color: "rule" } }), /the look border names no side/);
  refused(row({ border: { sides: ["top", "top"], color: "rule" } }), /the look border names the side top twice/);
  refused(row({ border: { sides: ["top"], color: "red" } }), /the look border color red is no color parameter and no theme token/);
  refused(row({ border: { sides: ["top"], color: "rule", style: "dotted" } }), /the look border style dotted is not dashed/);
  refused(row({ border: { sides: ["top"], color: "rule", width: "bw" } }), /the look border has the unknown field width/);
  refused(row({ radius: "u-2" }), /the look radius u-2 is no step r- of the scale/);
});

test("the writers draw the border of the named sides at the line width of the theme, and the radius of a row from its step", () => {
  const box = row({ border: { sides: ["top", "right", "bottom", "left"], color: "rule" }, radius: "r-0" });
  assert.match(css(box), /^\.sample-row\{display:flex;border:var\(--bw\) solid var\(--rule\);border-radius:var\(--r-0\)\}$/);
  assert.match(go(box), /\.BorderWidth\(s\.palette\.BorderWidth, s\.palette\.BorderWidth, s\.palette\.BorderWidth, s\.palette\.BorderWidth\)\.BorderColor\(s\.palette\.Rule\)\.Radius\(s\.step\("r-0"\)\)/);
  assert.match(rust(box), /\.border_t\(p\.bw\)\s*\.border_r\(p\.bw\)\s*\.border_b\(p\.bw\)\s*\.border_l\(p\.bw\)\s*\.border_color\(p\.rule\)\s*\.rounded\(self\.look\.step\("r-0"\)\)/);
  const menu = row({ border: { sides: ["right"], color: "rule" } });
  assert.match(css(menu), /border-right:var\(--bw\) solid var\(--rule\)/);
  assert.match(go(menu), /\.BorderWidth\(0, s\.palette\.BorderWidth, 0, 0\)\.BorderColor\(s\.palette\.Rule\)/);
  assert.match(rust(menu), /\.border_r\(p\.bw\)\s*\.border_color\(p\.rule\)/);
  assert.doesNotMatch(rust(menu), /\.border_t\(|\.border_b\(|\.border_l\(/);
  const card = row({ border: { sides: ["top", "right", "bottom", "left"], color: "edge", style: "dashed" } });
  assert.match(css(card), /border:var\(--bw\) dashed var\(--edge\)/);
  assert.match(go(card), /\.BorderStyle\(ui\.BorderDashed\)/);
  assert.match(rust(card), /\.border_dashed\(\)/);
});

test("a radius of a row that is no radius step and no chrome metric is outside the scale", () => {
  assert.deepEqual(outsideScale([row({ radius: "set-box-r", border: { sides: ["top"], color: "rule" } })]), []);
  assert.deepEqual(outsideScale([row({ radius: "no-such-r", border: { sides: ["top"], color: "rule" } })]),
    ["settings sampleRow: the look radius no-such-r"]);
});

// ---- widths of a role ----------------------------------------------------------------------------------------------------------------

// width, minWidth and maxWidth name a width step w-<role> of the scale, which the declaration gives each role (docs/spec/settings.md
// #widths-of-the-settings-tab); a row and a text take them alike. A row with a size parameter has its width from the caller.
test("the widths take a width step w- of the scale only, and a row with a size parameter refuses its own width", () => {
  assert.deepEqual(read(text({ maxWidth: "w-reading" })).look.maxWidth, "w-reading");
  refused(text({ width: "u-4" }), /the look width u-4 is no width step w- of the scale/);
  refused(row({ minWidth: "set-menu-w" }), /the look minWidth set-menu-w is no width step w- of the scale/);
  refused(text({ maxWidth: 600 }), /the look maxWidth 600 is no width step w- of the scale/);
  const sized = row({ width: "w-menu" });
  sized.params = [...sized.params, { name: "size", kind: "size" }];
  refused(sized, /the look has both width and a size parameter/);
});

test("the writers draw each width from its step", () => {
  const menu = row({ width: "w-menu", minWidth: "w-search-min", maxWidth: "w-control" });
  assert.match(css(menu), /width:var\(--w-menu\);min-width:var\(--w-search-min\);max-width:var\(--w-control\)/);
  assert.match(go(menu), /\.Width\(s\.step\("w-menu"\)\)\.MinWidth\(s\.step\("w-search-min"\)\)\.MaxWidth\(s\.step\("w-control"\)\)/);
  assert.match(rust(menu), /\.w\(self\.look\.step\("w-menu"\)\)\s*\.min_w\(self\.look\.step\("w-search-min"\)\)\s*\.max_w\(self\.look\.step\("w-control"\)\)/);
  const reading = text({ maxWidth: "w-reading", wrap: "wrap", color: "muted" });
  assert.match(css(reading), /max-width:var\(--w-reading\)/);
  assert.match(go(reading), /\.MaxWidth\(s\.step\("w-reading"\)\)/);
  assert.match(rust(reading), /\.max_w\(self\.look\.step\("w-reading"\)\)/);
});

test("a width that is no width step and no chrome metric is outside the scale", () => {
  assert.deepEqual(outsideScale([text({ width: "set-label-w", minWidth: "no-such-w", maxWidth: "w-reading" })]),
    ["settings sampleText: the look minWidth no-such-w"]);
});

// ---- the padding of a box ------------------------------------------------------------------------------------------------------------

// The box of a text takes its sides in padding, the one field of the sides of every part, where u-0 is no space; pad, a second name of
// the same sides, is refused. The chip of a notice source is ["u-0", "u-3"]: no space above and below, u-3 left and right.
test("the padding of a box takes one to four space steps or u-0, a box needs it, and pad is refused", () => {
  const box = (padding) => text({ fill: "bg4", padding, radius: "r-0", color: "muted" });
  assert.deepEqual(read(box(["u-0", "u-3"])).look.padding, ["u-0", "u-3"]);
  refused(box(["u-0", "r-2"]), /the look padding r-2 is no step u- of the scale/);
  refused(box(["u-0", "u-0", "u-0", "u-0", "u-0"]), /the look padding holds one to four sides/);
  refused(text({ fill: "bg4", radius: "r-0", color: "muted" }), /a box needs fill, padding and radius/);
  refused(text({ fill: "bg4", pad: "u-2", radius: "r-0", color: "muted" }), /the look pad is no field: a box names its sides in padding/);
});

test("the writers draw the padding of a box by its sides, and u-0 as no space", () => {
  const chip = text({ fill: "bg4", padding: ["u-0", "u-3"], radius: "r-0", color: "muted" });
  assert.match(css(chip), /padding:0 var\(--u-3\);border-radius:var\(--r-0\)/);
  assert.match(go(chip), /pad := \[4\]float32\{0, s\.step\("u-3"\), 0, s\.step\("u-3"\)\}/);
  assert.doesNotMatch(go(chip), /ui\.Text\([^\n]*\.Padding\(/, "the box draws the padding, not its text");
  assert.match(rust(chip), /\.pr\(self\.look\.step\("u-3"\)\)/);
  assert.doesNotMatch(rust(chip), /\.pt\(|let \[top, right, bottom, left\]/, "a side of u-0 draws no padding call");
});

test("a side of the padding of a box that is no space step and no chrome metric is outside the scale", () => {
  assert.deepEqual(outsideScale([text({ fill: "bg4", padding: ["u-0", "notice-chip-pad"], radius: "r-0" })]),
    ["settings sampleText: the look padding notice-chip-pad"]);
});

// ---- the role of a heading and a paragraph -------------------------------------------------------------------------------------------

// A text that heads a section has the role heading and its level, one to six; a text that is a paragraph has the role paragraph. The page
// draws them as h<level> and p from the role, not from a tag; mygo records the heading with its level, gpuikit its role, and a paragraph
// is a text in both.
test("the role heading needs a level of one to six, a paragraph none, and neither takes a page tag or another part", () => {
  const heading = read(text({ color: "muted" }, { role: "heading", level: 2 }));
  assert.equal(heading.role, "heading");
  assert.equal(heading.level, 2);
  assert.equal(read(text({ color: "muted" }, { role: "paragraph" })).role, "paragraph");
  refused(text({ color: "muted" }, { role: "heading" }), /a heading needs a level of one to six/);
  refused(text({ color: "muted" }, { role: "heading", level: 7 }), /a heading needs a level of one to six/);
  refused(text({ color: "muted" }, { role: "paragraph", level: 2 }), /a level needs the role heading/);
  refused(text({ color: "muted" }, { role: "heading", level: 2, targets: { page: { class: "sample-text", tag: "div" } } }),
    /has both the role heading and the page tag div/);
  const group = row({});
  group.role = "heading";
  group.level = 2;
  refused(group, /the role heading needs a text part/);
});

test("the writers draw a heading with its level and a paragraph with its role", () => {
  const heading = text({ color: "muted" }, { role: "heading", level: 2 });
  assert.match(page(heading), /doc\.createElement\("h2"\)/);
  assert.match(go(heading), /\.TextColor\(s\.palette\.Muted\)\.Role\(ui\.RoleHeading\)\.Level\(2\)/);
  assert.match(rust(heading), /\.role\("heading"\)\s*\.level\(2\)/);
  const paragraph = text({ color: "muted" }, { role: "paragraph" });
  assert.match(page(paragraph), /doc\.createElement\("p"\)/);
  assert.match(go(paragraph), /\.TextColor\(s\.palette\.Muted\)\.Role\(ui\.RoleParagraph\)/);
  assert.match(rust(paragraph), /\.role\("paragraph"\)/);
  // A paragraph whose element name the caller always gives records the role as one that names it when it is given.
  const named = text({ color: "muted" }, { role: "paragraph", params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }] });
  assert.match(go(named), /\.Role\(ui\.RoleParagraph\)/);
  assert.match(rust(named), /\.role\("paragraph"\)/);
});

// ---- the states of a flag ------------------------------------------------------------------------------------------------------------

// A state of a flag draws its look while the caller sets the flag parameter of its name, as checked does for a radio: expanded and
// disabled mark a button for the person who hears it, and active and highlighted mark an item that the person sees chosen or under the
// keys. The page marks the element by aria-expanded, disabled, data-active and data-highlighted and draws the state by that mark; mygo
// marks the pressed element and reads the flag; gpuikit draws the state while the flag is set, and a disabled button takes no press.
const flagged = (state, look = { color: "fg" }) => ({
  name: "sampleButton",
  family: "settings",
  summary: "a sample button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: state, kind: "flag" }],
  parts: { kind: "button", text: "label" },
  look: { wrap: "none", color: "muted" },
  states: [{ state, look }],
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
});

test("a state of a flag needs the flag of its name, and expanded and disabled need a button part", () => {
  for (const state of ["expanded", "disabled", "active", "highlighted"]) assert.equal(read(flagged(state)).states[0].state, state);
  const unflagged = flagged("expanded");
  unflagged.params = unflagged.params.slice(0, 2);
  refused(unflagged, /the state expanded needs the flag parameter expanded/);
  refused(text({ color: "muted" }, { params: [...text({}).params, { name: "disabled", kind: "flag" }], states: [{ state: "disabled", look: { color: "fg" } }] }),
    /the state disabled needs a button part/);
  refused(flagged("active", { color: "fg", padding: ["u-2"] }), /the state active draws only color, weight, background and border/);
});

test("the page marks the element by its flag and draws each state by that mark", () => {
  const marks = { expanded: ['el.setAttribute("aria-expanded", String(expanded));', 'button.sample-button[aria-expanded="true"]{color:var(--fg)}'],
    disabled: ["el.disabled = disabled;", "button.sample-button:disabled{color:var(--fg)}"],
    active: ['el.toggleAttribute("data-active", active);', "button.sample-button[data-active]{color:var(--fg)}"],
    highlighted: ['el.toggleAttribute("data-highlighted", highlighted);', "button.sample-button[data-highlighted]{color:var(--fg)}"] };
  for (const [state, [mark, rule]] of Object.entries(marks)) {
    const component = read(flagged(state));
    assert.ok(page(component).includes(`export function sampleButtonElement(doc, { name, label, ${state} = false } = {}) {`), page(component));
    assert.ok(page(component).includes(mark), page(component));
    assert.ok(css(component).split("\n").includes(rule), css(component));
  }
});

test("mygo marks the pressed element by expanded and disabled and draws each state from its flag", () => {
  const expanded = go(read(flagged("expanded", { color: "fg", weight: "weight-strong" })));
  assert.ok(expanded.includes("func (s *Shell) sampleButton(c *ui.Context, name, command, label string, params any, expanded bool) {"), expanded);
  assert.ok(expanded.includes('\tcolor, weight := s.palette.Muted, s.weight("weight-regular")\n\tif expanded {\n\t\tcolor, weight = s.palette.Fg, s.weight("weight-strong")\n\t}'), expanded);
  assert.match(expanded, /\.Role\(ui\.RoleButton\)\.Label\(label\)\.FontWeight\(weight\)\.Expanded\(expanded\)/);
  assert.match(go(read(flagged("disabled"))), /\.Role\(ui\.RoleButton\)\.Label\(label\)\.Disabled\(disabled\)/);
  const active = go(read(flagged("active")));
  assert.ok(active.includes("\tcolor := s.palette.Muted\n\tif active {\n\t\tcolor = s.palette.Fg\n\t}"), active);
  assert.ok(active.includes(".TextColor(color)"), active);
});

test("gpuikit draws each state while its flag is set, and a disabled button takes no press", () => {
  const squeeze = (value) => value.replace(/\s+/g, "");
  for (const state of ["expanded", "active", "highlighted"]) {
    assert.ok(squeeze(rust(read(flagged(state)))).includes(`.when(self.${state},|button|{button.text_color(self.look.palette.fg)})`), rust(read(flagged(state))));
  }
  const disabled = squeeze(rust(read(flagged("disabled"))));
  assert.ok(disabled.includes(".when(self.disabled,|button|{button.text_color(self.look.palette.fg)})"), disabled);
  assert.ok(disabled.includes(".when_some(self.press.clone().filter(|_|!self.disabled),|button,press|button.on_click("), disabled);
  assert.ok(disabled.includes(".disabled(self.disabled||self.press.is_none());"), disabled);
  assert.ok(disabled.includes("matchself.press{Some(press)if!self.disabled=>bound.on_press(press),_=>bound,}"), disabled);
});

test("gpuikit records the expanded state of a button, as the page sets aria-expanded and mygo marks it Expanded", () => {
  const squeeze = (value) => value.replace(/\s+/g, "");
  assert.ok(squeeze(rust(read(flagged("expanded")))).includes('.role("button").expanded(self.expanded).text(self.label)'), rust(read(flagged("expanded"))));
});

// ---- the focus of a part -------------------------------------------------------------------------------------------------------------

// A press part that holds the keyboard focus and a row of the look focusWithin that holds it in an item draw the one focus of the parts
// (docs/spec/cases/part-focus.json), the values of the focus of a settings field: a line of the edge around the box and the ring outside
// it. The page draws it by :focus-visible and :focus-within, mygo by partFocus of the shell, and gpuikit by a focus handle that the
// window keeps for the part and the shadows of part_focus, which the block names by their path in the crate, so a family file needs no
// import of them.
const FOCUS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/cases/part-focus.json"), "utf8"));
const focusRule = (selector) => `${selector}{outline:var(--${FOCUS.edgeWidth}) solid var(--${FOCUS.edge});outline-offset:0;`
  + `box-shadow:0 0 0 calc(var(--${FOCUS.edgeWidth}) + var(--${FOCUS.width})) var(--${FOCUS.ring})}`;
const squeezed = (value) => value.replace(/\s+/g, "");

test("focusWithin is true on a row of an element name, and the reader refuses another value and a row of no element name", () => {
  assert.equal(read(row({ focusWithin: true })).look.focusWithin, true);
  refused(row({ focusWithin: "yes" }), /the look focusWithin is not true/);
  refused({ ...row({ focusWithin: true }), element: null, role: null, params: [{ name: "children", kind: "children" }] },
    /a row of no element name takes no focus/);
  refused(text({ color: "muted", focusWithin: true }), /has the unknown field focusWithin/);
});

test("the page draws the focus of the parts on a focused press part and on a row of the look focusWithin", () => {
  assert.ok(css(read(flagged("active"))).split("\n").includes(focusRule("button.sample-button:focus-visible")), css(read(flagged("active"))));
  assert.ok(css(read(row({ focusWithin: true }))).split("\n").includes(focusRule(".sample-row:focus-within")), css(read(row({ focusWithin: true }))));
  assert.ok(!css(read(row({}))).includes(":focus-within"), css(read(row({}))));
});

test("mygo gives a press part and a row of the look focusWithin the focus of the parts at the radius of the part", () => {
  const button = go(read(flagged("active")));
  assert.ok(button.includes("\ts.partFocus(button, button.FocusVisible(), 0)\n"), button);
  const within = go(read(row({ focusWithin: true })));
  assert.ok(within.includes('\trow := ui.Row(s.binder.Name(c, name, "")).Role(ui.RoleGroup).Label(name)\n'), within);
  assert.ok(within.includes("\ts.partFocus(row, row.FocusWithin(), 0).Children(children)\n"), within);
  // The page draws the outline and the shadow around the corners of a rounded row, so mygo draws its lines at the radius of the row.
  const rounded = go(read(row({ focusWithin: true, radius: "r-0" })));
  assert.ok(rounded.includes('\ts.partFocus(row, row.FocusWithin(), s.step("r-0")).Children(children)\n'), rounded);
  assert.ok(!go(read(row({}))).includes("partFocus"), go(read(row({}))));
});

test("gpuikit gives a press part a focus handle of the window and draws the focus of the parts while the keys focus it", () => {
  const button = squeezed(rust(read(flagged("active"))));
  assert.ok(button.includes("fnrender(self,window:&mutWindow,cx:&mutApp)->implIntoElement{"), button);
  assert.ok(button.includes('letid=ElementId::Name(format!("{}/{}",self.name,self.label).into());'), button);
  assert.ok(button.includes("letfocus=crate::components::part_focus_handle(id.clone(),true,window,cx);letring=crate::components::part_focus(&self.look);"), button);
  assert.ok(button.includes('letbutton=crate::components::accessible(div().id(id),"button",self.label.clone()).track_focus(&focus)'), button);
  assert.ok(button.includes(".focus_visible(move|style|style.shadow(ring))"), button);
  assert.ok(button.includes('Bound::new(self.binder,self.name,button).focus(&focus).role("button")'), button);
  // A disabled button is no stop of the keys, as the page and mygo pass over a disabled button.
  assert.ok(squeezed(rust(read(flagged("disabled")))).includes("letfocus=crate::components::part_focus_handle(id.clone(),!self.disabled,window,cx);"), rust(read(flagged("disabled"))));
});

test("gpuikit draws the focus of the parts on a row of the look focusWithin while an item holds the focus", () => {
  const within = squeezed(rust(read(row({ focusWithin: true }))));
  assert.ok(within.includes("fnrender(self,window:&mutWindow,cx:&mutApp)->implIntoElement{"), within);
  assert.ok(within.includes("letid=ElementId::Name(self.name.clone());letfocus=crate::components::part_focus_handle(id.clone(),false,window,cx);"), within);
  assert.ok(within.includes("letwithin=focus.contains_focused(window,cx)&&!focus.is_focused(window);"), within);
  assert.ok(within.includes('letrow=crate::components::accessible(div().id(id),"group",self.name.clone()).track_focus(&focus).flex()'), within);
  assert.ok(within.includes(".when(within,|row|{row.shadow(crate::components::part_focus(&self.look))})"), within);
  assert.ok(!squeezed(rust(read(row({})))).includes("part_focus"), rust(read(row({}))));
});

// ---- the background and the border of a state ----------------------------------------------------------------------------------------

// A state draws a background and a border color over the look, as the chip of the settings draws bg4 and line2 while it is on, an item of
// a picker acc-soft while the keys hold it and the add button of the tabs its chip while the pointer is over it. A part with a state of a
// border keeps a line as wide as bw in every state, transparent in the look, so the state does not move what is around it. gpuikit names
// the transparent color by its path in the crate, so a family file needs no import of it.
const hovered = (look) => ({ ...flagged("active"), params: flagged("active").params.slice(0, 2), states: [{ state: "hover", look }] });

test("a state takes a background and a border of a theme color, and the look of the part takes neither", () => {
  assert.deepEqual(read(flagged("active", { color: "fg", background: "bg4", border: "line2" })).states[0].look, { color: "fg", background: "bg4", border: "line2" });
  assert.equal(read(hovered({ background: { mix: "mix-2", of: "fg", with: "bg2" } })).states[0].state, "hover");
  refused(flagged("active", { background: "nope" }), /the state active background color nope is no color parameter and no theme token/);
  refused(flagged("highlighted", { border: "nope" }), /the state highlighted border color nope is no color parameter and no theme token/);
  refused({ ...flagged("active"), look: { wrap: "none", color: "muted", background: "bg4" } }, /the look has the unknown field background/);
});

test("the page draws the background and the border of a state, and a part of a border state keeps a transparent line", () => {
  const on = css(read(flagged("active", { color: "fg", background: "bg4", border: "line2" }))).split("\n");
  assert.ok(on.includes("button.sample-button{flex:none;white-space:nowrap;border:var(--bw) solid transparent;background:none;padding:0;color:var(--muted);cursor:pointer}"), on.join("\n"));
  assert.ok(on.includes("button.sample-button[data-active]{color:var(--fg);background:var(--bg4);border-color:var(--line2)}"), on.join("\n"));
  const hover = css(read(hovered({ background: "bg4" }))).split("\n");
  assert.ok(hover.includes("button.sample-button:hover{background:var(--bg4)}"), hover.join("\n"));
  assert.ok(hover[0].includes("border:0;"), hover.join("\n"));
});

test("mygo draws the background and the border of a state on the pressed element from variables that the states set", () => {
  const on = go(read(flagged("active", { color: "fg", background: "bg4", border: "line2" })));
  assert.ok(on.includes("\tcolor, background, edge := s.palette.Muted, ui.Color{}, ui.Color{}\n\tif active {\n\t\tcolor, background, edge = s.palette.Fg, s.palette.Bg4, s.palette.Line2\n\t}\n"), on);
  assert.ok(on.includes("\tbutton.Background(background).Border(s.palette.BorderWidth, edge)\n"), on);
  const hover = go(read(hovered({ background: "bg4" })));
  assert.ok(hover.includes("\tbackground := ui.Color{}\n"), hover);
  assert.ok(hover.includes("\tif hovered {\n\t\tbackground = s.palette.Bg4\n\t}\n"), hover);
  assert.ok(hover.includes("\tbutton.Background(background)\n"), hover);
  assert.ok(hover.indexOf("\tbutton.Background(background)\n") > hover.indexOf("\tif hovered {"), hover);
});

test("gpuikit draws the background and the border of a state, and a part of a border state keeps a transparent line", () => {
  const on = squeezed(rust(read(flagged("active", { color: "fg", background: "bg4", border: "line2" }))));
  assert.ok(on.includes(".border(self.look.palette.bw).border_color(crate::components::transparent())"), on);
  assert.ok(on.includes(".when(self.active,|button|{button.text_color(self.look.palette.fg).bg(self.look.palette.bg4).border_color(self.look.palette.line2)})"), on);
  const hover = squeezed(rust(read(hovered({ background: "bg4" }))));
  assert.ok(hover.includes("lethover_background=self.look.palette.bg4;"), hover);
  assert.ok(hover.includes(".hover(move|style|style.bg(hover_background))"), hover);
  assert.ok(!hover.includes(".border("), hover);
});

// ---- the modifiers of a part ---------------------------------------------------------------------------------------------------------

// A modifier draws a look over the look of the part while the caller chooses it: a flag modifier while its flag is set, as a small button
// of the settings (.set-btn--sm), and a value of a choice parameter while the parameter holds it, as a primary button
// ([data-variant="primary"]). The page marks the element by the class <class>--<flag> and by the data attribute of the choice, mygo
// and gpuikit read the flag and the value; the modifiers draw before the states, so a state draws over a modifier.
const SMALL = { name: "sm", kind: "flag" };
const VARIANT = { name: "variant", kind: "choice", values: ["plain", "primary", "ghost"], default: "plain" };
const PRIMARY = { modifier: "variant", value: "primary", look: { color: "acc-fg", background: "rail", border: "rail" } };
const modified = (modifiers, params = [SMALL, VARIANT], extra = {}) => ({
  name: "sampleButton",
  family: "settings",
  summary: "a sample button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, ...params],
  parts: { kind: "button", text: "label" },
  look: { wrap: "none", color: "muted" },
  states: [],
  modifiers,
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
  ...extra,
});
const both = () => read(modified([{ modifier: "sm", look: { color: "fg" } }, PRIMARY]));

test("a modifier reads a flag or a value of a choice parameter and draws color, weight, background and border", () => {
  assert.deepEqual(both().modifiers.map((each) => each.modifier), ["sm", "variant"]);
  refused(modified([{ modifier: "label", look: { color: "fg" } }], []), /the modifier label names no flag and no choice parameter/);
  refused(modified([{ ...PRIMARY, value: "loud" }], [VARIANT]), /the modifier variant has the value loud, which is none of its values/);
  refused(modified([{ modifier: "sm", value: "on", look: { color: "fg" } }], [SMALL]), /the modifier sm of a flag takes no value/);
  refused(modified([{ modifier: "variant", look: { color: "fg" } }], [VARIANT]), /the modifier variant of a choice needs a value/);
  refused(modified([{ modifier: "sm", look: { underline: true } }], [SMALL]), /the modifier sm draws only color, weight, background, border, size, height, padding, width, square, font and mono/);
  refused(modified([PRIMARY], [{ ...VARIANT, default: "nope" }]), /the choice parameter variant defaults to nope, which is none of its values/);
  refused(modified([PRIMARY], [{ ...VARIANT, values: [] }]), /the choice parameter variant has no values/);
  refused(modified([], [VARIANT]), /the choice parameter variant is read by no modifier/);
  refused(modified([{ modifier: "active", look: { color: "fg" } }], [{ name: "active", kind: "flag" }], { states: [{ state: "active", look: { color: "fg" } }] }),
    /the flag parameter active is read by both a state and a modifier/);
  refused({ ...text({ color: "muted" }), params: [...text({}).params, SMALL], modifiers: [{ modifier: "sm", look: { background: "bg4" } }] },
    /the modifier sm draws a background or a border only on a button part/);
});

test("the page marks the element by the class of a flag modifier and the data of a choice, and draws each modifier before the states", () => {
  const factory = page(both());
  assert.ok(factory.includes('export function sampleButtonElement(doc, { name, label, sm = false, variant = "plain" } = {}) {'), factory);
  assert.ok(factory.includes('  el.classList.toggle("sample-button--sm", sm);'), factory);
  assert.ok(factory.includes("  el.dataset.variant = variant;"), factory);
  const rules = css(both()).split("\n");
  assert.ok(rules[0].includes("border:var(--bw) solid transparent;"), rules.join("\n"));
  assert.ok(rules.includes("button.sample-button.sample-button--sm{color:var(--fg)}"), rules.join("\n"));
  assert.ok(rules.includes('button.sample-button[data-variant="primary"]{color:var(--acc-fg);background:var(--rail);border-color:var(--rail)}'), rules.join("\n"));
  const stated = css(read(modified([{ modifier: "sm", look: { color: "fg" } }], [SMALL, { name: "active", kind: "flag" }],
    { states: [{ state: "active", look: { color: "fg2" } }] }))).split("\n");
  assert.ok(stated.indexOf("button.sample-button.sample-button--sm{color:var(--fg)}") < stated.indexOf("button.sample-button[data-active]{color:var(--fg2)}"), stated.join("\n"));
});

test("mygo takes a flag modifier and a choice and draws each modifier from the variables of the look", () => {
  const drawn = go(both());
  assert.ok(drawn.includes("func (s *Shell) sampleButton(c *ui.Context, name, command, label string, params any, sm bool, variant string) {"), drawn);
  assert.ok(drawn.includes('\tcolor, background, edge := s.palette.Muted, ui.Color{}, ui.Color{}\n\tif sm {\n\t\tcolor = s.palette.Fg\n\t}\n'
    + '\tif variant == "primary" {\n\t\tcolor, background, edge = s.palette.AccFg, s.palette.Rail, s.palette.Rail\n\t}\n'), drawn);
  assert.ok(drawn.includes("\tbutton.Background(background).Border(s.palette.BorderWidth, edge)\n"), drawn);
});

test("gpuikit keeps a flag modifier and a choice and draws each modifier while the caller chooses it", () => {
  const drawn = squeezed(rust(both()));
  assert.ok(drawn.includes("sm:bool,variant:SharedString,look:FrameLook,"), drawn);
  assert.ok(drawn.includes("sm:bool,variant:implInto<SharedString>,look:FrameLook,"), drawn);
  assert.ok(drawn.includes("sm,variant:variant.into(),look:look.unframed(),"), drawn);
  // The formatter keeps a short closure on the line of the call, without a block.
  assert.ok(drawn.includes(".when(self.sm,|button|button.text_color(self.look.palette.fg))"), drawn);
  assert.ok(drawn.includes('.when(&*self.variant=="primary",|button|{button.text_color(self.look.palette.acc_fg).bg(self.look.palette.rail).border_color(self.look.palette.rail)})'), drawn);
  assert.ok(drawn.includes(".border(self.look.palette.bw).border_color(crate::components::transparent())"), drawn);
});

// ---- the sizes of a modifier and the hover under a modifier ---------------------------------------------------------------------------

// A modifier draws the size of a button part from steps of the scale: the small button of the settings draws a smaller text, height and
// padding, and the icon button a square box without side padding. Two modifiers add up as their fields do: the box of a small icon button
// is square at the small height, as a square box takes its height as its width (aspect-ratio 1), so no rule names the pair. A modifier
// may also draw over the hover of the part, as the ghost button draws bg4 under the pointer.
const SIZED = { modifier: "sm", look: { size: "size-control", height: { text: "small", space: "u-2" }, padding: ["u-0", "u-4"] } };
const ICON = { modifier: "icon", look: { square: true, padding: ["u-0"] } };
const GHOST = { modifier: "variant", value: "ghost", look: { color: "fg2" }, hover: { color: "fg", background: "bg4" } };
const sized = (modifiers = [SIZED, ICON, GHOST], look = {}) => read({
  ...modified(modifiers, [SMALL, { name: "icon", kind: "flag" }, { ...VARIANT, values: ["plain", "ghost"] }]),
  look: { wrap: "none", color: "muted", size: "size-base", padding: ["u-0", "u-6"], ...look },
  states: [{ state: "hover", look: { color: "fg" } }],
});

// The text size of a modifier is that of the look, a step or a chrome metric; its box is steps of the scale only.
test("the sizes of a modifier are steps of the scale or a chrome text size, and another length is refused", () => {
  assert.deepEqual(sized().modifiers.map((each) => each.modifier), ["sm", "icon", "variant"]);
  refused({ ...modified([{ modifier: "sm", look: { size: "12px" } }], [SMALL]), look: { size: "size-base" } }, /look size names 12px, which is no chrome metric/);
  assert.doesNotThrow(() => readSpec({ components: [{ ...modified([{ modifier: "sm", look: { size: "set-text-sm" } }], [SMALL]), look: { size: "size-base" } }] }, DECLARATION));
  // A chrome metric is a height of a placement (the modifier of a placement below), so a length that is neither is refused.
  refused(modified([{ modifier: "sm", look: { height: "24px" } }], [SMALL]), /the modifier sm height 24px is no chrome metric/);
  refused(modified([{ modifier: "sm", look: { height: 24 } }], [SMALL]), /the modifier sm height is no text step and space step of the scale/);
  refused(modified([{ modifier: "sm", look: { padding: ["8px"] } }], [SMALL]), /the modifier sm padding 8px is no step u- of the scale/);
  refused(modified([{ modifier: "sm", look: { square: false } }], [SMALL]), /the modifier sm square is not true/);
  refused(modified([{ modifier: "sm", look: { size: "size-control" } }], [SMALL]), /the modifier sm size needs a size in the look/);
});

test("the page draws the sizes of each modifier, a square box at the height of every modifier, and the hover under a modifier", () => {
  const rules = css(sized()).split("\n");
  assert.ok(rules[0].includes("padding:0 var(--u-6);") && !rules[0].includes(";padding:0;"), rules[0]);
  assert.ok(rules[0].includes("box-sizing:border-box"), rules[0]);
  assert.ok(rules.includes("button.sample-button.sample-button--sm{font-size:var(--size-control);height:calc(var(--line-small) + var(--u-2) + var(--u-2));padding:0 var(--u-4)}"), rules.join("\n"));
  assert.ok(rules.includes("button.sample-button.sample-button--icon{padding:0;aspect-ratio:1}"), rules.join("\n"));
  const hover = rules.indexOf('button.sample-button[data-variant="ghost"]:hover{color:var(--fg);background:var(--bg4)}');
  assert.ok(hover > rules.indexOf("button.sample-button:hover{color:var(--fg)}"), rules.join("\n"));
});

test("mygo draws the sizes of each modifier from variables and the box calls, and the hover under a modifier", () => {
  const drawn = go(sized());
  assert.ok(drawn.includes('\tcolor, background, size, pad := s.palette.Muted, ui.Color{}, s.step("size-base"), [4]float32{0, s.step("u-6"), 0, s.step("u-6")}\n'), drawn);
  assert.ok(drawn.includes('\tif sm {\n\t\tsize, pad = s.step("size-control"), [4]float32{0, s.step("u-4"), 0, s.step("u-4")}\n\t}\n'), drawn);
  assert.ok(drawn.includes("\tif icon {\n\t\tpad = [4]float32{0, 0, 0, 0}\n\t}\n"), drawn);
  assert.ok(drawn.includes(".FontSize(size)"), drawn);
  assert.ok(drawn.includes(".AlignItems(ui.Center).Justify(ui.Center)"), drawn);
  assert.ok(drawn.includes('\tif sm {\n\t\tbutton.Height(s.step("line-small") + 2*s.step("u-2"))\n\t}\n'), drawn);
  assert.ok(drawn.includes("\tif icon {\n\t\tbutton.AspectRatio(1)\n\t}\n"), drawn);
  assert.ok(drawn.includes("\tif hovered {\n\t\tcolor = s.palette.Fg\n\t\tif variant == \"ghost\" {\n\t\t\tcolor, background = s.palette.Fg, s.palette.Bg4\n\t\t}\n\t}\n"), drawn);
  assert.ok(drawn.includes(".Padding(pad[0], pad[1], pad[2], pad[3])"), drawn);
});

test("gpuikit draws the sizes of each modifier from the steps of the frame look, and the hover under a modifier", () => {
  const drawn = squeezed(rust(sized()));
  assert.ok(drawn.includes(".flex().items_center().justify_center()"), drawn);
  assert.ok(drawn.includes('.text_size(self.look.step("size-control"))'), drawn);
  assert.ok(drawn.includes('.h(self.look.step("line-small")+self.look.step("u-2")*2.)'), drawn);
  assert.ok(drawn.includes('.pt(gpui_kit::px(0.)).pr(self.look.step("u-4"))'), drawn);
  assert.ok(drawn.includes(".aspect_square()"), drawn);
  assert.ok(drawn.includes("letvariant_ghost_hover_color=self.look.palette.fg;letvariant_ghost_hover_background=self.look.palette.bg4;"), drawn);
  assert.ok(drawn.includes('.when(&*self.variant=="ghost",|button|{button.hover(move|style|{style.text_color(fg).text_color(variant_ghost_hover_color).bg(variant_ghost_hover_background)})})'), drawn);
});

// ---- the indent of a depth ------------------------------------------------------------------------------------------------------------

// An item of a picker stands one indent further in for each group that holds it: the look indent is a space step that the start side of
// the padding grows by for each level of the depth parameter, 0 when the caller gives none. The page writes the start side by the writing
// direction; mygo and gpuikit have none, so their start side is the left side.
const DEPTH = { name: "depth", kind: "depth" };
const indented = (look = {}, params = [DEPTH], extra = {}) => ({
  name: "sampleItem",
  family: "settings",
  summary: "a sample item",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, ...params],
  parts: { kind: "button", text: "label" },
  look: { wrap: "none", color: "fg", padding: ["u-3", "u-4"], indent: "u-6", ...look },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-item" } },
  ...extra,
});
/** The look of indented without the field key. */
const without = (key) => {
  const component = indented();
  delete component.look[key];
  return component;
};

test("an indent is a space step that a depth parameter reads, on a padded text or button part only", () => {
  assert.equal(read(indented()).look.indent, "u-6");
  assert.equal(read(text({ padding: ["u-2"], indent: "u-6", color: "fg" }, { params: [...text({}).params, DEPTH] })).look.indent, "u-6");
  refused(indented({ indent: "r-1" }), /the look indent r-1 is no step u- of the scale/);
  refused(indented({ indent: "picker-indent" }), /the look indent picker-indent is no step u- of the scale/);
  refused(without("padding"), /the look indent needs a padding/);
  refused(indented({}, []), /the look indent needs a parameter of the kind depth/);
  refused(without("indent"), /the depth parameter depth is read by no indent/);
  refused(indented({}, [DEPTH, { name: "level", kind: "depth" }]), /has the two depth parameters depth and level/);
  refused(indented({}, [{ ...DEPTH, default: 1 }]), /the parameter depth has the unknown field default/);
  refused({ ...row({ padding: ["u-2"], indent: "u-6" }), params: [...row({}).params, DEPTH] }, /the look has the unknown field indent/);
  refused(text({ padding: ["u-2"], indent: "u-6", fill: "bg4", radius: "r-1", color: "fg" }, { params: [...text({}).params, DEPTH] }),
    /a part of an indent draws no box/);
  refused(indented({}, [DEPTH, SMALL], { modifiers: [{ modifier: "sm", look: { padding: ["u-0"] } }] }), /an indent takes no modifier that draws a padding/);
  refused(indented({}, [DEPTH], { family: "controls", targets: { page: { class: "sample-item", kit: "sampleItem" } } }),
    /a kit factory takes no depth parameter/);
});

test("the page sets --depth on the element and grows the start side of the padding by the indent for each level", () => {
  const factory = page(read(indented()));
  assert.ok(factory.includes("export function sampleItemElement(doc, { name, label, depth = 0 } = {}) {"), factory);
  assert.ok(factory.includes('  el.style.setProperty("--depth", String(depth));'), factory);
  assert.ok(css(read(indented())).includes("padding:var(--u-3) var(--u-4);padding-inline-start:calc(var(--u-4) + var(--depth) * var(--u-6))"),
    css(read(indented())));
  assert.ok(css(read(indented({ padding: ["u-2", "u-0"] }))).includes("padding-inline-start:calc(var(--depth) * var(--u-6))"),
    css(read(indented({ padding: ["u-2", "u-0"] }))));
});

test("mygo takes the depth as an int and grows the left side of the padding by the indent for each level", () => {
  const drawn = go(read(indented()));
  assert.ok(drawn.includes("func (s *Shell) sampleItem(c *ui.Context, name, command, label string, params any, depth int) {"), drawn);
  assert.ok(drawn.includes('.Padding(s.step("u-3"), s.step("u-4"), s.step("u-3"), s.step("u-4")+float32(depth)*s.step("u-6"))'), drawn);
  assert.ok(go(read(indented({ padding: ["u-2", "u-0"] }))).includes('.Padding(s.step("u-2"), 0, s.step("u-2"), float32(depth)*s.step("u-6"))'));
});

test("gpuikit keeps the depth and grows the left side of the padding by the indent for each level", () => {
  const drawn = squeezed(rust(read(indented())));
  assert.ok(drawn.includes("depth:u32,look:FrameLook,"), drawn);
  assert.ok(drawn.includes("label:implInto<SharedString>,depth:u32,look:FrameLook"), drawn);
  assert.ok(drawn.includes("depth,look:look.unframed(),"), drawn);
  assert.ok(drawn.includes('.pl(self.look.step("u-4")+self.look.step("u-6")*self.depthasf32)'), drawn);
  assert.ok(squeezed(rust(read(indented({ padding: ["u-2", "u-0"] })))).includes('.pl(self.look.step("u-6")*self.depthasf32)'));
});

// ---- a text or a button of the frame --------------------------------------------------------------------------------------------------

// An item of the picker stands in a layer of the frame chrome and in no row of the frame, so the part itself follows the frame text
// factor: the page zooms it as a row of the frame, mygo reads each length and text size through frameLength, and gpuikit reads a chrome
// metric through length of the frame look, as it reads a step through step.
const framedButton = (look = {}) => read({
  ...modified([SIZED], [SMALL]),
  look: { wrap: "none", color: "muted", size: "size-base", padding: ["u-0", "u-6"], frame: true, ...look },
});
const framedText = () => read(text({ size: "statusbar-text", line: "line-height", color: "fg", frame: true }));

test("a text or a button part takes the look frame, and a state and a modifier take none", () => {
  assert.equal(framedButton().look.frame, true);
  assert.equal(framedText().look.frame, true);
  assert.throws(() => framedButton({ frame: false }), /the look frame is not true/);
  refused(modified([{ modifier: "sm", look: { frame: true } }], [SMALL]), /the modifier sm draws only/);
  refused({ ...modified([], []), states: [{ state: "hover", look: { frame: true } }] }, /the state hover has the unknown field frame/);
});

test("the page zooms a text or a button part of the frame by the frame text factor", () => {
  assert.ok(css(framedButton()).split("\n").includes(":root[data-frame-text] button.sample-button{zoom:var(--frame-text)}"), css(framedButton()));
  assert.ok(css(framedText()).split("\n").includes(":root[data-frame-text] .sample-text{zoom:var(--frame-text)}"), css(framedText()));
});

test("mygo reads each length and text size of a part of the frame and of its modifiers through frameLength", () => {
  const drawn = go(framedButton());
  assert.ok(drawn.includes('s.frameLength(s.step("size-base"))'), drawn);
  assert.ok(drawn.includes('[4]float32{0, s.frameLength(s.step("u-6")), 0, s.frameLength(s.step("u-6"))}'), drawn);
  assert.ok(drawn.includes('size, pad = s.frameLength(s.step("size-control")), [4]float32{0, s.frameLength(s.step("u-4")), 0, s.frameLength(s.step("u-4"))}'), drawn);
  assert.ok(drawn.includes('.Height(s.frameLength(s.step("line-small") + 2*s.step("u-2")))'), drawn);
  assert.doesNotMatch(drawn, /FontSize\(s\.step\(/);
  const label = go(framedText());
  assert.ok(label.includes(".FontSize(s.frameLength(s.metrics.statusbarText))"), label);
  assert.ok(label.includes(".FixedLineHeight(lineBox(s.frameLength(s.metrics.statusbarText), s.metrics.lineHeight))"), label);
});

test("gpuikit reads a chrome metric of a part of the frame through length of the frame look", () => {
  const drawn = squeezed(rust(framedText()));
  assert.ok(drawn.includes('.text_size(self.look.length("statusbar-text"))'), drawn);
  assert.ok(drawn.includes('.line_height(self.look.line(self.look.length("statusbar-text")))'), drawn);
  assert.doesNotMatch(drawn, /declarations\(\)\.length\("statusbar-text"\)/);
});

// A part without the frame draws each step at no frame factor in every host, whatever look its caller passes: gpuikit keeps the frame
// look of the caller at the factor 1, as the page and mygo draw the part. The case part-frame.json gives a step both ways.
const PART_FRAME = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/cases/part-frame.json"), "utf8"));

test("each case of part-frame gives its step at the frame factor of a part of the frame and at none for another part", async () => {
  const { scaleOf } = await import("../../packages/workbench/scale.js");
  for (const each of PART_FRAME.cases) {
    const step = scaleOf({ size: each.size, radius: each.radius })[each.step];
    assert.equal(each.unframed, step, JSON.stringify(each));
    assert.equal(each.framed, step * each.frame, JSON.stringify(each));
  }
});

test("gpuikit keeps the look of a part without the frame at the factor 1 and the look of a part of the frame as it is", () => {
  for (const part of [read(text({ padding: ["u-4"], color: "fg" })), read(row({ padding: ["u-4"] })), read(modified([], []))]) {
    assert.ok(squeezed(rust(part)).includes("look:look.unframed(),"), rust(part));
  }
  for (const part of [framedText(), framedButton(), read(row({ padding: ["u-4"], frame: true }))]) {
    assert.ok(!squeezed(rust(part)).includes("unframed"), rust(part));
  }
  // The page and mygo draw a part without the frame at no frame factor: no zoom, and each step without frameLength.
  assert.ok(!css(read(text({ padding: ["u-4"], color: "fg" }))).includes("zoom"));
  assert.ok(!go(read(text({ padding: ["u-4"], color: "fg" }))).includes("frameLength"));
});

// ---- a button of several texts --------------------------------------------------------------------------------------------------------

// An item of the picker shows its name and, at the end of its row, its mark: a button part holds children, text parts that each draw in
// their own look and take the color of the button, and the look of the button holds the row of its children only.
const ENTRY_CHILDREN = [{ kind: "text", text: "label", look: { wrap: "ellipsis" } }, { kind: "text", text: "mark", look: { scale: "text-small-at-base", color: "muted" }, place: "end" }];
const entry = (extra = {}) => ({
  name: "sampleEntry",
  family: "settings",
  summary: "a sample entry",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "mark", kind: "text", default: "" }, { name: "active", kind: "flag" }],
  parts: { kind: "button", text: "label", children: ENTRY_CHILDREN },
  look: { padding: ["u-3", "u-4"], gap: "u-4", color: "fg" },
  states: [{ state: "active", look: { background: { alpha: "alpha-2", of: "fg" } } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-entry" } },
  ...extra,
});
const withChildren = (children, extra = {}) => entry({ parts: { kind: "button", text: "label", children }, ...extra });

test("a button part holds text children, each in its own look, and a look of the row of its children", () => {
  assert.deepEqual(read(entry()).parts.children.map((child) => child.text), ["label", "mark"]);
  refused(withChildren([...ENTRY_CHILDREN, { kind: "button", text: "label", look: {} }]), /a child of a button is a text part/);
  refused(withChildren([...ENTRY_CHILDREN, { kind: "text", text: "nope", look: {} }]), /its child shows nope, which is no text parameter/);
  refused(withChildren([ENTRY_CHILDREN[1]]), /its text label is shown by no child/);
  refused(withChildren([{ ...ENTRY_CHILDREN[0], look: { fill: "bg4", radius: "r-1", padding: ["u-1"] } }, ENTRY_CHILDREN[1]]), /the child label has the unknown field fill/);
  refused(withChildren([{ ...ENTRY_CHILDREN[0], look: { wrap: "elide-start" } }, ENTRY_CHILDREN[1]]), /the child label wrap elide-start is no wrap of a child/);
  refused(withChildren([ENTRY_CHILDREN[0], { ...ENTRY_CHILDREN[1], place: "start" }]), /the child mark place start is not end/);
  refused(entry({ look: { padding: ["u-3"], size: "size-base" } }), /the look of a button of children has the field size/);
  refused(entry({ look: { padding: ["u-3"], gap: "picker-gap" } }), /the look gap picker-gap is no step u- of the scale/);
  refused(entry({ states: [{ state: "active", look: { weight: 600 } }] }), /the state active of a button of children draws only color, background and border/);
  refused(entry({ params: [...entry().params.slice(0, 3), { name: "sm", kind: "flag" }], states: [], modifiers: [{ modifier: "sm", look: { size: "size-small" } }] }),
    /the modifier sm of a button of children draws no size/);
  refused(text({ color: "fg" }, { parts: { kind: "text", text: "text", children: ENTRY_CHILDREN } }), /the part has the unknown field children/);
});

test("the page appends a span of each child to the button and draws the row of the button and the look of each child", () => {
  const factory = page(read(entry()));
  assert.ok(factory.includes('  markEl.className = "sample-entry__mark";\n  markEl.textContent = mark;\n'), factory);
  assert.ok(factory.includes("  el.append(labelEl, markEl);\n"), factory);
  assert.ok(!factory.includes("el.textContent"), factory);
  const rules = css(read(entry())).split("\n");
  assert.ok(rules[0].startsWith("button.sample-entry{display:flex;align-items:center;gap:var(--u-4);padding:var(--u-3) var(--u-4);"), rules.join("\n"));
  assert.ok(rules.includes(".sample-entry__label{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}"), rules.join("\n"));
  assert.ok(rules.includes(".sample-entry__mark{font-size:var(--text-small);color:var(--muted);margin-inline-start:auto}"), rules.join("\n"));
});

test("mygo draws the row of the button on the pressed element and a ui.Text of each child in the color of the button", () => {
  const drawn = go(read(entry()));
  assert.ok(drawn.includes('.AlignItems(ui.Center).Gap(s.step("u-4")).Padding(s.step("u-3"), s.step("u-4"), s.step("u-3"), s.step("u-4"))'), drawn);
  assert.ok(drawn.includes('\t\tui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).TextColor(s.palette.Fg)\n'), drawn);
  assert.ok(drawn.includes("\t\tui.Text(c, mark).Margin(0, 0, 0, ui.Auto).FontSize(s.textSmall()).TextColor(s.palette.Muted)\n"), drawn);
});

test("gpuikit draws the row of the button and a div of each child in the button", () => {
  const drawn = squeezed(rust(read(entry())));
  assert.ok(drawn.includes('.flex().items_center().gap(self.look.step("u-4"))'), drawn);
  // The formatter breaks a child wider than a chain item one call a line, with a trailing comma after the last call.
  assert.ok(drawn.includes(".child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(self.label.clone()),)"), drawn);
  assert.ok(drawn.includes('.child(div().ml_auto().text_size(self.look.text("text-small-at-base")).text_color(self.look.palette.muted).child(self.mark.clone()),)'), drawn);
  assert.ok(drawn.includes(".text_color(self.look.palette.fg)"), drawn);
});

// ---- a modifier of a placement ---------------------------------------------------------------------------------------------------------

// The add button of the tab rows takes the height and the width of the column of the projects there: a modifier of a choice draws the
// height of a chrome metric and the width fill, the values of the design as they are, and the reader takes a chrome metric name only.
const PLACE = { name: "place", kind: "choice", values: ["space", "project"], default: "space" };
const COLUMN = { modifier: "place", value: "project", look: { height: "project-tab-add-h", width: "fill" } };
const placed = (look = COLUMN.look) => ({ ...modified([{ ...COLUMN, look }], [PLACE]), look: { wrap: "none", color: "muted", padding: ["u-0", "u-4"] } });

test("a modifier takes the height of a chrome metric and the width fill, and refuses another name", () => {
  assert.deepEqual(read(placed()).modifiers[0].look, { height: "project-tab-add-h", width: "fill" });
  refused(placed({ height: "nope-h" }), /the modifier place height nope-h is no chrome metric/);
  refused(placed({ height: "u-4" }), /the modifier place height u-4 is no chrome metric/);
  refused(placed({ width: "auto" }), /the modifier place width auto is no width step w- of the scale/);
  refused({ ...placed(), look: { wrap: "none", color: "muted", padding: ["u-0", "u-4"], width: "fill" } }, /the look width fill is no width step w- of the scale/);
});

test("the page draws the height of a chrome metric and the width fill of a modifier", () => {
  assert.ok(css(read(placed())).split("\n").includes('button.sample-button[data-place="project"]{height:var(--project-tab-add-h);width:var(--fill)}'), css(read(placed())));
});

test("mygo draws the height of a chrome metric and the width fill of a modifier on the pressed element", () => {
  assert.ok(go(read(placed())).includes('\tif place == "project" {\n\t\tbutton.Height(s.metrics.projectTabAddH).FillWidth()\n\t}\n'), go(read(placed())));
});

test("gpuikit draws the height of a chrome metric and the width fill of a modifier", () => {
  assert.ok(squeezed(rust(read(placed()))).includes('.h(declarations().length("project-tab-add-h")).w_full()'), rust(read(placed())));
});

// ---- the corner of a button ------------------------------------------------------------------------------------------------------------

// A tab of the strips and its add button have the corner bar-tab-radius of the design (.ptab, border-radius 5px): the look of a button
// part, and of a button of children, takes radius, a radius step or a chrome metric, which each writer draws on the button, through the
// frame factor for a part of the frame; a text part takes a radius only in its box. The writer tests give the part as written.
const cornered = (radius, look = {}) => ({ ...modified([], []), look: { wrap: "none", color: "muted", radius, ...look } });

test("a button part takes a radius step or a chrome metric as its radius, and a text, a state and a modifier take none", () => {
  for (const part of [cornered("bar-tab-radius"), cornered("r-2"), entry({ look: { ...entry().look, radius: "r-2" } })]) assert.doesNotThrow(() => read(part));
  refused(cornered("u-2"), /the look radius u-2 is no step r- of the scale/);
  refused(cornered("nope"), /look radius names nope, which is no chrome metric/);
  refused(text({ color: "fg", radius: "r-2" }), /a box needs fill, padding and radius/);
  refused({ ...cornered("r-2"), states: [{ state: "hover", look: { radius: "r-1" } }] }, /the state hover has the unknown field radius/);
  refused(modified([{ modifier: "sm", look: { radius: "r-1" } }], [SMALL]), /the modifier sm draws only/);
});

test("the page draws the radius of a button part", () => {
  assert.ok(css(cornered("bar-tab-radius")).split("\n")[0].includes(";border-radius:var(--bar-tab-radius);"), css(cornered("bar-tab-radius")));
  assert.ok(css(cornered("r-2")).split("\n")[0].includes(";border-radius:var(--r-2);"), css(cornered("r-2")));
});

test("mygo draws the radius of a button part on the pressed element and on its focus", () => {
  const drawn = go(cornered("bar-tab-radius"));
  assert.ok(drawn.includes(".Radius(s.metrics.barTabRadius)"), drawn);
  assert.ok(drawn.includes("s.partFocus(button, button.FocusVisible(), s.metrics.barTabRadius)"), drawn);
  const framed = go(cornered("bar-tab-radius", { frame: true }));
  assert.ok(framed.includes(".Radius(s.frameLength(s.metrics.barTabRadius))"), framed);
  assert.ok(go(cornered("r-2")).includes('.Radius(s.step("r-2"))'), go(cornered("r-2")));
});

test("gpuikit draws the radius of a button part", () => {
  assert.ok(squeezed(rust(cornered("bar-tab-radius"))).includes('.rounded(declarations().length("bar-tab-radius"))'), rust(cornered("bar-tab-radius")));
  assert.ok(squeezed(rust(cornered("bar-tab-radius", { frame: true }))).includes('.rounded(self.look.length("bar-tab-radius"))'), rust(cornered("bar-tab-radius", { frame: true })));
  assert.ok(squeezed(rust(cornered("r-2"))).includes('.rounded(self.look.step("r-2"))'), rust(cornered("r-2")));
});

// ---- a part of the frame in a zoomed container ------------------------------------------------------------------------------------------

// The add button stands in the strips and in the column of the projects, which the page zooms by --frame-text already: a zoom of its own
// would apply the factor twice on the page. Such a part names frame in inherits of its page target, so the page writes no zoom, while
// mygo and gpuikit still read its lengths at the frame factor. The writer tests give the part as written.
const zoomedIn = (targets = { page: { class: "sample-text", inherits: ["frame"], reason: "the strip that holds it zooms" } }, look = {}) =>
  text({ size: "statusbar-text", line: "line-height", color: "fg", frame: true, ...look }, { targets });

test("the page target inherits the frame of a part of the frame only", () => {
  assert.doesNotThrow(() => read(zoomedIn()));
  refused(zoomedIn(undefined, { frame: undefined }), /the target page inherits frame of a part that is not of the frame/);
  refused(zoomedIn({ page: { class: "sample-text" }, gpuikit: { inherits: ["frame"], reason: "no" } }), /the target gpuikit inherits frame/);
});

test("the page writes no zoom of a part of the frame in a zoomed container, and mygo and gpuikit read its lengths at the frame factor", () => {
  assert.ok(!css(zoomedIn()).includes("zoom"), css(zoomedIn()));
  assert.ok(go(zoomedIn()).includes(".FontSize(s.frameLength(s.metrics.statusbarText))"), go(zoomedIn()));
  assert.ok(squeezed(rust(zoomedIn())).includes('.text_size(self.look.length("statusbar-text"))'), rust(zoomedIn()));
});
