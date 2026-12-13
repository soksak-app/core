// Parts of the card family that the components spec writes in every host (F1987-8.21 and on, docs/spec/host-parity.md#components-from-one-spec):
// each part names its component, every workbench draws it only inside the generated block of that component, and the hand code is gone.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");
const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
const card = JSON.parse(read("docs/spec/components/card.json"));

/** The component name of the card spec and the coverage state of its part in the three workbenches. */
async function generatedPart(name) {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const component = card.components.find((item) => item.name === name);
  assert.ok(component, `the card spec declares ${name}`);
  assert.equal(inventory.parts.find((item) => item.name === name)?.spec, name, `the part ${name} names its component`);
  const state = repositoryCoverage().find((item) => item.name === name);
  return { component, hosts: { page: state.hosts.page, mygo: state.hosts.mygo, gpuikit: state.hosts.gpuikit } };
}

test("the frame of the group split buttons is the generated cardToolPair in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardToolPair");
  // One rounded frame of card-group-frame-radius in edge holds the two buttons card-acts-gap apart inside card-group-frame-pad; it is a
  // group of the element tree named by the names of its two buttons (docs/spec/groups.md#headers).
  assert.equal(component.role, "group");
  assert.equal(component.parts.label, "label");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/card-tools.js"), /cardToolPairElement\(toolbar\.ownerDocument, /);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardToolPair\(c, names\["group-x"\]\+", "\+names\["group-y"\]/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardToolPair::new\(pair_label\(\)/);
  assert.doesNotMatch(read("packages/workbench/components-bars.js"), /cardFramePairElement/);
});

test("the row of the overlay toggles of a card head is the generated cardOverlayRow in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardOverlayRow");
  // The toggles stand card-acts-gap apart in a row that keeps its width, between the tab strip and the tools
  // (docs/spec/plugins.md#tab-overlays); the row takes the free room of the head before it, so no hand rule places it.
  // The caller hides the row while the shown tab has no overlay; the look hidden writes that rule in the block (F1987-50.01).
  assert.deepEqual(component.look, { align: "center", gap: "card-acts-gap", fixed: true, push: "end", hidden: true });
  assert.match(read("packages/workbench/app.css"), /generated:begin cardOverlayRow[^]*\.chrome__overlays\[hidden\]\{display:none\}[^]*generated:end cardOverlayRow/);
  assert.equal(read("packages/workbench/app.css").split(".chrome__overlays[hidden]{display:none}").length, 2);
  assert.doesNotMatch(read("packages/workbench/app.css"), /\.chrome > \.chrome__overlays\{margin-left:auto\}/);
  assert.match(read("packages/workbench/app.css"), /\.chrome__overlays\{[^}]*margin-inline-start:auto/);
  assert.match(read("packages/workbench-mygo/src/components_cards.go"), /\.Margin\(0, 0, 0, ui\.Auto\)\.AlignItems/);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/components-card.js"), /cardOverlayRowElement\(document\)/);
  assert.match(read("packages/workbench-mygo/src/tab_overlays.go"), /s\.cardOverlayRow\(c, func\(\) \{/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardOverlayRow::new\(head_dot_look\(look\)\)\.children\(toggles\)/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /func \(s \*Shell\) overlayToggleRow/);
});

test("the focus mark of a card is the generated planeFocusMark corners in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("planeFocusMark");
  // Two arms of focus-mark-len and focus-mark-t in the focus color at each corner of the rectangle that the caller gives
  // (docs/spec/groups.md#drawing).
  assert.equal(component.parts.kind, "corners");
  // The caller hides the mark by its hidden attribute while no card has the focus (F1987-50.02).
  assert.deepEqual(component.look, { color: "focus", length: "focus-mark-len", thick: "focus-mark-t", hidden: true });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/components-shell.js"), /planeFocusMarkElement\(part\("div", "focusMark", null/);
  assert.match(read("packages/workbench-mygo/src/components_plane.go"), /s\.planeFocusMark\(p, ui\.Rect\{/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_plane.go"), /const length, thick = 14, 1/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /PlaneFocusMark::new\(mark, head_dot_look\(draw\.look\)\)/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_plane.rs"), /pub fn focus_mark/);
});

test("corners refuse an element, a parameter and a look of no metric", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  const mark = card.components.find((item) => item.name === "planeFocusMark");
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...mark, ...change }] }, declaration), pattern);
  refused({ element: "name" }, /corners have no element name/);
  refused({ look: { ...mark.look, thick: "no-such-metric" } }, /the look thick no-such-metric is no chrome metric/);
  refused({ look: { color: "focus", length: "focus-mark-len" } }, /the look of corners needs color, length, thick/);
});

test("a stretch of a boundary line is the generated planeRule plate in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("planeRule");
  // A plate fills the rectangle that the caller gives: the rule color where cards meet, and the rule color at sp-line-crossing-mix where
  // a card crosses the line, the flag virtual of the view (docs/spec/groups.md#drawing).
  assert.equal(component.parts.kind, "plate");
  assert.deepEqual(component.look, { fill: "rule" });
  // The setting fullRule of the root raises a crossing line over the cards or hides it (F1987-52.02, docs/spec/settings.md#values).
  assert.deepEqual(component.modifiers, [
    { modifier: "virtual", look: { fill: { of: "rule", alpha: "sp-line-crossing-mix" } } },
    { modifier: "virtual", root: { setting: "fullRule", value: "over" }, look: { level: 70 } },
    { modifier: "virtual", root: { setting: "fullRule", value: "none" }, look: { hidden: true } },
  ]);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes(".sp-rule{position:absolute;pointer-events:none;background:var(--rule)}"), "the page fills .sp-rule");
  assert.ok(css.includes(".sp-rule[data-virtual=true]{background:color-mix(in srgb, var(--rule) var(--sp-line-crossing-mix), transparent)}"));
  assert.ok(css.includes(":root[data-full-rule=over] .sp-rule[data-virtual=true]{z-index:70}"));
  assert.ok(css.includes(":root[data-full-rule=none] .sp-rule[data-virtual=true]{display:none}"));
  assert.doesNotMatch(css, /--sp-line:|--sp-line-crossing:/);
  assert.match(read("packages/workbench-mygo/src/components_plane.go"), /s\.planeRule\(p, ruleRect\(/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_plane.go"), /faded\(color, s\.metrics\.lineCrossingMix\)/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /PlaneRule::new\(rect, stretch\.r#virtual, head_dot_look\(draw\.look\)\)/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_plane.rs"), /pub fn rule\(/);
});

test("a plate refuses a role, a parameter of no flag, a look of no fill and a modifier of an unknown field", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  const rule = card.components.find((item) => item.name === "planeRule");
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...rule, ...change }] }, declaration), pattern);
  refused({ role: "group" }, /a plate has no role/);
  refused({ params: [{ name: "virtual", kind: "text" }] }, /a plate takes flag parameters only, and virtual is no flag/);
  refused({ look: {} }, /the look of a plate needs a fill/);
  refused({ look: { fill: "rule", color: "fg" } }, /the look has the unknown field color/);
  refused({ modifiers: [{ modifier: "virtual", look: { fill: "no-such-token" } }] }, /the modifier virtual color no-such-token is no color parameter and no theme token/);
});

test("the drop preview is the generated planeDropPreview plate in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("planeDropPreview");
  // The preview is a named plate: the element core.drop of the role group, the focus color at drop-mix with a border of drop-border in
  // the focus color and the radius of a card, and at the seam no radius and a border of the theme border width
  // (docs/spec/groups.md#moving-and-dropping). The host repeats it over the surfaces as the shape drop.
  assert.equal(component.parts.kind, "plate");
  assert.equal(component.role, "group");
  // It stands over the cards and the dividers at the level drop (F1987-46.5).
  assert.deepEqual(component.look, { fill: { of: "focus", alpha: "drop-mix" }, border: "drop-border", edge: "focus", radius: "r", seam: "square", level: "drop" });
  assert.equal(component.parts.shape, "drop");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes(".drop{position:absolute;pointer-events:none;background:color-mix(in srgb, var(--focus) var(--drop-mix), transparent);border:var(--drop-border) solid var(--focus);border-radius:var(--r);z-index:40}"));
  assert.ok(css.includes(":root[data-seam=line] .drop{border-radius:0;border-width:var(--bw)}"));
  assert.match(read("packages/workbench/components-shell.js"), /planeDropPreviewElement\(part\("div", "drop", null, \{\}, doc\), \{ name: "core\.drop", label: "놓을 자리" \}\)/);
  assert.match(read("packages/workbench-mygo/src/tab_drag.go"), /s\.planeDropPreview\(c, ui\.Rect\{/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /PlaneDropPreview::new\(/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_plane.rs"), /pub fn drop_preview\(/);
});

test("a named plate needs its label and the square seam look", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  const drop = card.components.find((item) => item.name === "planeDropPreview");
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...drop, ...change }] }, declaration), pattern);
  refused({ parts: { kind: "plate", shape: "drop" } }, /a named plate needs the text parameter of its label/);
  refused({ look: { ...drop.look, radius: "r-2" } }, /the look radius of a plate is r, the radius of a card/);
  refused({ look: { ...drop.look, seam: { border: "bw", radius: 0 } } }, /the seam look of a plate is square: the border width bw and no radius/);
  refused({ look: { ...drop.look, edge: undefined } }, /a plate of a border needs its edge color/);
});

test("the grab area of a boundary is the generated planeDivider in the three workbenches, with its double press and drag", async () => {
  const { component, hosts } = await generatedPart("planeDivider");
  // The seam planeDivider is an element of the role separator over the edges of the cards beside it, with the resize cursor of its axis; its grip,
  // sp-grip-thickness across and sp-grip-length along the line, lies at its center in the muted color at sp-grip-mix and in the focus
  // color while the pointer is over it, the keys focus it or a drag holds it; a stretch shorter than its grip draws none. A press and a
  // double press center the boundary, a drag moves it (docs/spec/groups.md#drawing).
  assert.equal(component.parts.kind, "seam");
  assert.equal(component.role, "separator");
  assert.deepEqual(component.behaviors, ["press", "doublePress", "drag"]);
  // It stands over the cards beside it at the level divider (F1987-46.1).
  assert.deepEqual(component.look, { thick: "sp-grip-thickness", length: "sp-grip-length", fill: { of: "muted", alpha: "sp-grip-mix" },
    active: "focus", transition: "grip-transition", level: "divider" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes(".sp-divider{z-index:4}\n"));
  assert.ok(css.includes(".sp-divider[data-axis=x]{cursor:col-resize}"));
  assert.ok(css.includes(".sp-divider[data-grip=false]::after{content:none}"));
  assert.doesNotMatch(css, /--sp-grip:|--sp-grip-active:/);
  assert.match(read("packages/workbench/plane.js"), /planeDividerElement\(el, \{ name: "core\.divider", grip: divider\.grip \}\)/);
  assert.doesNotMatch(read("packages/workbench/plane.js"), /divider\.dataset\.expose = "core\.divider"/);
  assert.match(read("packages/workbench-mygo/src/components.go"), /s\.planeDivider\(c, ui\.Rect\{/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_plane.go"), /func paintGrips/);
  // gpuikit draws the double press and the drag: a drag holds the divider, the plane draws the line where the drag puts it, and the
  // release runs the drag command core.boundary.move with that position once.
  const cards = read("packages/workbench-gpuikit/src/cards.rs");
  assert.match(cards, /PlaneDivider::new\(/);
  assert.match(cards, /\.double_command\(center\.clone\(\)\)/);
  assert.match(cards, /\.drag_command\(Command::new\(\s*"core\.boundary\.move"/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_plane.rs"), /pub fn divider\(/);
  const parts = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.match(parts, /\.on_drag\(\s*DividerDrag \{/);
  // GPUI starts a drag past its threshold; the hold starts at the press, as far back as the pointer moved since it went down.
  assert.match(parts, /- \(window\.mouse_position\(\) - pressed\.read\(cx\)\.get\(\)\)/);
  assert.match(parts, /event\.click_count == 2/);
  assert.match(read("packages/workbench-gpuikit/src/plane_drag.rs"), /pub fn divider_release\(&mut self\) -> Option<\(Command, f64\)>/);
});

test("a seam needs the role separator, its axis and grip and the gestures press, double press and drag", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  const divider = card.components.find((item) => item.name === "planeDivider");
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...divider, ...change }] }, declaration), pattern);
  refused({ role: "group" }, /a seam has the role separator/);
  refused({ behaviors: ["press"] }, /a seam has the gestures press, doublePress and drag/);
  refused({ parts: { kind: "seam", axis: "grip", grip: "grip", held: "held" } }, /the axis of a seam is a choice parameter of the values x and y/);
  refused({ look: { ...divider.look, thick: undefined } }, /the look of a seam needs thick, length, fill, active, transition/);
});

test("the edge of the stage is the generated planeStage border in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("planeStage");
  // A border draws the edge of the box that holds it: the border width of the theme in rule with the radius of the rail, r and half the
  // gap, and square at the seam (docs/spec/settings.md#values). At the seam it shares the bottom line of the space bar, and the right line
  // of the project column before the work screen (F1987-62.02); the stage places the plane by hand: its padding at the seam.
  assert.equal(component.parts.kind, "border");
  assert.deepEqual(component.look, { edge: "rule", radius: "r-rail", seam: "square", share: ["top"] });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes(".stage{border:var(--bw) solid var(--rule);border-radius:var(--r-rail)}"), "the page draws the edge of .stage");
  assert.ok(css.includes(":root[data-seam=line] .stage{border-radius:0}"));
  assert.equal(css.split("border-radius:var(--r-rail)").length, 2, "one rule rounds the stage");
  assert.ok(css.includes(":root[data-seam=line] .stage{--stage-pad:0px}"), "the hand rule of the seam keeps only the padding");
  assert.match(read("packages/workbench/components-shell.js"), /planeStageElement\(part\("main", null, null, \{\}, doc\)\)/);
  // Every host rounds the stage by r and half the gap, as the page does.
  assert.match(read("packages/workbench-mygo/src/components_cards.go"), /s\.palette\.Radius\+s\.palette\.HalfGap\(\)/);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.planeStage\(c, ui\.Rect\{/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components.go"), /func \(s \*Shell\) drawStageEdge/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /self\.look\.palette\.r \+ self\.gap \/ 2\./);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /PlaneStage::new\(px\(gap\), head_dot_look\(draw\.look\)\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /pub fn stage\(\s*edge: impl IntoElement,/);
});

test("a border has no element, no role and no parameter, and the look of its edge, the radius of a card or the rail and the square seam", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  // The stage alone, without the holder rule that names workScreen and projectColumn of other families (F1987-62.02).
  const { holders, ...stage } = card.components.find((item) => item.name === "planeStage");
  assert.ok(holders.length > 0);
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...stage, ...change }] }, declaration), pattern);
  refused({ element: "name", params: [{ name: "name", kind: "element" }] }, /a border has no element name/);
  refused({ role: "group" }, /a border has no role/);
  refused({ params: [{ name: "held", kind: "flag" }] }, /a border takes no parameter: the caller places its box/);
  refused({ look: { edge: "rule", radius: "r-rail" } }, /the look of a border needs edge, radius, seam/);
  refused({ look: { ...stage.look, radius: "r-2" } }, /the look radius of a border is r or r-rail/);
  refused({ look: { ...stage.look, seam: "round" } }, /the seam look of a border is square/);
  refused({ look: { ...stage.look, share: ["inner"] } }, /the look share side inner is not top, right, bottom or left/);
});

test("the name of a group card is the generated groupName handle in the three workbenches, with its press, double press and drag", async () => {
  const { component, hosts } = await generatedPart("groupName");
  // The name of a group card is a button that fills the room of its header outside its controls, at the small text size in fg2 inside the
  // padding of a tab, cut with an ellipsis, with the grab cursor; beside the icon of an activity it drops its start padding. A press clears
  // the focus, a double press renames the group card and a drag moves it (docs/spec/groups.md#headers, #moving-and-dropping).
  assert.equal(component.parts.kind, "handle");
  assert.equal(component.role, "button");
  assert.deepEqual(component.behaviors, ["press", "doublePress", "drag"]);
  assert.deepEqual(component.look, { scale: "text-small-at-base", color: "fg2", pad: "tab-pad-x" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes(".group__name--lead{padding-left:0}"));
  assert.doesNotMatch(css, /\.group__head \.activity \+ \.group__name/);
  assert.equal(css.split("\n.group__name{").length, 2, "one rule draws the name; the fit of the header measures it by hand");
  assert.match(read("packages/workbench/group-cards.js"), /groupNameElement\(document, \{ name: "core\.group\.name", text: "" \}\)/);
  const plane = read("packages/workbench/plane.js");
  // The name carries the drag: a press on the header outside the name starts none.
  assert.match(plane, /e\.target\.closest\?\.\("\.group > \.group__head > \.group__name"\)/);
  assert.match(plane, /groupNameDraw\(/);
  assert.match(read("packages/workbench/group-cards.js"), /groupNameDraw\(name, \{ text: node\.name \}\)/);
  const mygo = read("packages/workbench-mygo/src/group_cards.go");
  assert.match(mygo, /s\.groupName\(c, "core\.group\.name", "core\.card\.focus", id, focusParam\{\}, name, activity != "",/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /func groupNameLabel|func \(s \*Shell\) groupNameText/);
  // gpuikit carries the drag command core.card.move {card} on the name, which the release completes with the target.
  const cards = read("packages/workbench-gpuikit/src/cards.rs");
  assert.match(cards, /Command::new\("core\.card\.move", json!\(\{ "card": id \}\)\)/);
  assert.match(cards, /Command::new\("core\.rename\.begin", json!\(\{"kind": "group", "id": id\}\)\)/);
  const parts = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.match(parts, /GroupName::new\(/);
  assert.match(parts, /\.on_drag\(HeaderDrag \{ command \}/);
  assert.match(read("packages/workbench-gpuikit/src/plane_drag.rs"), /pub struct HeaderDrag \{\n    pub command: Command,\n\}/);
});

test("a handle needs the role button, its text and lead, the gestures press, double press and drag and its look", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(read("packages/workbench/workbench.json"));
  const name = card.components.find((item) => item.name === "groupName");
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...name, ...change }] }, declaration), pattern);
  refused({ role: "link" }, /a handle has the role button/);
  refused({ behaviors: ["press", "doublePress"] }, /a handle has the gestures press, doublePress and drag/);
  refused({ parts: { kind: "handle", text: "lead", lead: "lead" } }, /the text of a handle is a text parameter/);
  refused({ parts: { kind: "handle", text: "text", lead: "text" } }, /the lead of a handle is a flag parameter/);
  refused({ look: { scale: "text-small-at-base", color: "fg2" } }, /the look of a handle needs scale, color, pad/);
  refused({ look: { ...name.look, pad: "u-4" } }, /the look pad u-4 is no chrome metric/);
});

test("the framed row of the tools of a head is the generated cardToolRow in the three workbenches, with its border on every host", async () => {
  const { component, hosts } = await generatedPart("cardToolRow");
  // The tools stand card-acts-gap apart inside the padding card-acts-pad and a border of the theme width in edge with the radius r-2, in a
  // row that keeps its width at the end of the head (docs/spec/example-model.md#card-tools). The fit of a group header counts that border,
  // so mygo draws it too.
  assert.deepEqual(component.look, { align: "center", gap: "card-acts-gap", padding: ["card-acts-pad"], radius: "r-2",
    border: { sides: ["top", "right", "bottom", "left"], color: "edge" }, fixed: true, push: "end" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench/app.css"), /\n\.chrome__acts\{margin-left:auto;display:flex/);
  assert.match(read("packages/workbench/components-bars.js"), /cardToolRowElement\(doc\)/);
  assert.equal(read("packages/workbench-mygo/src/cards.go").match(/s\.cardToolRow\(c, func\(\) \{/g)?.length, 1);
  assert.match(read("packages/workbench-mygo/src/group_cards.go"), /s\.cardToolRow\(c, func\(\) \{/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /func \(s \*Shell\) headToolsRow/);
  const parts = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.match(parts, /CardToolRow::new\(/);
  assert.doesNotMatch(parts, /fn tool_row\(/);
});

test("the close mark of a card tab is the generated cardTabClose in the three workbenches", async () => {
  // The ✕ mark is a button of the text-small size in the color of its tab, faint at rest and opaque under the pointer, its hover a
  // tenth-part mix of the no color on the tab-x-hover-mix share (docs/spec/components/card.json#cardTabClose).
  const { component, hosts } = await generatedPart("cardTabClose");
  assert.equal(component.role, "button");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench/app.css"), /^\.tab__x\b/m);
  assert.doesNotMatch(read("packages/workbench/components-card.js"), /function closeTab\(/);
});

// A button does not take the color of its holder by itself: WebKit gives it the button text color of the system, so the mark of a tab at
// rest was a neutral gray on the page where mygo and gpuikit drew the color of the tab.
test("the close mark of a card tab takes the color of its tab on the page", () => {
  assert.match(read("packages/workbench/app.css"), /^button\.tab__x\{[^}]*;color:inherit;/m);
});

test("the close mark names itself by its close label and a press on it stops at the mark in gpuikit", () => {
  // The accessible name of the close mark is its close label, not the visible mark (cardButton's accessible into label), and a press
  // stops its propagation, as the hand mark of the tab did, so the tab does not select (docs/spec/host-parity.md#components-from-one-spec).
  const component = card.components.find((item) => item.name === "cardTabClose");
  assert.ok(component.params.some((param) => param.name === "accessible" && param.into?.includes("label")), "the accessible parameter names the label");
  const rust = read("packages/workbench-gpuikit/src/components_cards.rs");
  const block = rust.slice(rust.indexOf("generated:begin cardTabClose"), rust.indexOf("generated:end cardTabClose"));
  assert.match(block, /cx\.stop_propagation\(\);/);
});

test("the strip of the tabs of a card head is the generated cardTabStrip in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardTabStrip");
  // The strip takes the room that the head leaves and scrolls its tabs along its line with no bar, card-tabs-gap apart; it keeps its
  // position in a scroll parameter, which keeps the active tab in view (docs/spec/example-model.md#card-tabs).
  assert.deepEqual(component.look, { align: "center", gap: "card-tabs-gap", grow: true, scroll: "x" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/app.css"), /\.chrome__tabs\{[^}]*overflow-x:auto;overflow-y:hidden;scrollbar-width:none/);
  assert.match(read("packages/workbench/plane.js"), /cardTabStripElement\(document\)/);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardTabStrip\(c, func\(\) \{/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardTabStrip::new\(/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /func tabStrip\(|func tabRow\(/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_cards.rs"), /fn card_tabs\(/);
  assert.doesNotMatch(read("packages/workbench/components-card.js"), /function chromeTabs\(/);
});

test("the row of the space tabs is the generated spaceRow in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("spaceRow");
  // A band of bg1 with the line under it, as high as a space tab and its padding and the line, which keeps that height, so the rename
  // field stands in the padding and the plane does not move; it scales by the frame text factor (docs/spec/example-model.md).
  assert.deepEqual(component.look.height, { space: "padding", metric: "space-tab-h", border: "bw" });
  assert.equal(component.look.frame, true);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/components-shell.js"), /spaceRowApply\(part\("div", "spaceBar"/);
  assert.match(read("packages/workbench-mygo/src/components_spaces.go"), /s\.spaceRow\(c, func\(\) \{/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /SpaceRow::new\(draw\.frame\)/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/shell_text.go"), /func \(s \*Shell\) spaceRowHeight\(\)/);
  assert.doesNotMatch(read("packages/workbench/app.css"), /:root\[data-frame-text\] \.tabs--space,/);
});

test("a button of a card or group head is the generated cardHeadButton in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardHeadButton");
  // An icon of card-icon in a box of card-button, muted, fg over inset under the pointer, the focus color while pressed also under the
  // pointer, dim while disabled, and the half of a split icon filled at card-act-half-opacity (docs/spec/example-model.md#card-tools).
  assert.equal(component.look.icon.half, "card-act-half-opacity");
  assert.deepEqual(component.states.find((state) => state.state === "pressed"), { state: "pressed", look: { color: "focus" }, over: "hover" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const page = read("packages/workbench/components-card.js");
  for (const gone of ["chromeHam", "chromeApps", "chromeMore", "sideToggle"]) assert.doesNotMatch(page, new RegExp(`export function ${gone}\\(`));
  assert.doesNotMatch(read("packages/workbench/components-bars.js"), /export function cardToolElement\(/);
  assert.doesNotMatch(read("packages/workbench/components-cards.js"), /export function groupToolButton\(/);
  const go = read("packages/workbench-mygo/src/components_cards.go");
  for (const gone of ["headButton", "dressHeadButton", "headIconColor", "iconMark"]) assert.doesNotMatch(go, new RegExp(`func (\\(s \\*Shell\\) )?${gone}\\(`));
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardHeadButton\(c, /);
  const rust = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.doesNotMatch(rust, /pub struct HeadButton \{/);
  assert.match(rust, /CardHeadButton::new\(/);
});

test("the header of a group card is the generated groupHead in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("groupHead");
  // A band of head-h in the head color of its group with the line under it, whose content starts card-head-pad inside the line of the
  // frame, and the metric alone at the seam, where the card has no border (docs/spec/groups.md#drawing).
  assert.deepEqual(component.look.padX, { metric: "card-head-pad", border: "card" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench/components-cards.js"), /export function drawGroupHead\(/);
  // The header is the element of the generated groupHead (F1987-71.03), a header tag that group-cards.js creates by its factory.
  assert.match(read("packages/workbench/components-card.js"), /export function groupHeadElement\(doc[^)]*\) \{\n  return groupHeadApply\(doc\.createElement\("header"\)/);
  assert.match(read("packages/workbench/group-cards.js"), /groupHeadElement\(document\)/);
  const css = read("packages/workbench/app.css");
  assert.equal(css.match(/^\.group__head\{/gm).length, 1, "the one rule of the header is the generated one");
  assert.doesNotMatch(css, /\.group__head\[data-(measure|fit=ham)\]/);
  const go = read("packages/workbench-mygo/src/components_cards.go");
  assert.doesNotMatch(go, /func \(s \*Shell\) groupHeader\(/);
  assert.match(read("packages/workbench-mygo/src/group_cards.go"), /s\.groupHead\(c, "core\.group\.header", id, /);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /GroupHead::new\(\n?\s*&self\.binder,\n?\s*"core\.group\.header"/);
});

test("the status line of a card is the generated cardStatus in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardStatus");
  // One line under its top line in edge, rule at the seam, as the line under the head of a card (docs/spec/groups.md#drawing).
  assert.deepEqual(component.look.border, { sides: ["top"], color: "edge", seam: "rule" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench/components-card.js"), /export function cardStatus\(\)/);
  assert.equal(read("packages/workbench/app.css").match(/^(:root\[data-seam=line\] )?\.status\{/gm).length, 2, "the rules of the status line are the generated ones");
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /func \(s \*Shell\) cardStatusRow\(/);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardStatus\(c, "core\.card\.status", id, height, /);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_cards.rs"), /pub fn card_status_row\(/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /CardStatus::new\(/);
});


test("the rail outline of the plane is the generated planeRail in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("planeRail");
  // A line of the theme border width in rail over the cards (docs/spec/external-sidebars.md#override-context-and-rail-border).
  assert.deepEqual(component.look, { color: "rail", layer: "rail-z" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/components-shell.js"), /planeRailElement\(doc\)/);
  assert.doesNotMatch(read("packages/workbench/app.css"), /^\.rail\{position:absolute;inset:0;z-index:3;/m);
  assert.match(read("packages/workbench-mygo/src/components_plane.go"), /s\.planeRail\(p, &path\)/);
  // The plane draws the rail by plane_rail_from_path, which builds the generated PlaneRail from the path of the rail (F1987-45.16).
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /\.child\(plane_rail_from_path\(path, /);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /pub fn plane_rail_from_path\(path: String, look: FrameLook\) -> PlaneRail \{\n {4}PlaneRail::new\(/);
});


test("the body of a card is the generated cardBody in the three workbenches, with the page surface and its stand-in", async () => {
  const { component, hosts } = await generatedPart("cardBody");
  assert.deepEqual(component.targets.page, { class: "slot", surface: "surface", standIn: "standin" });
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const cards = read("packages/workbench/components-cards.js");
  for (const gone of ["nativeSurfaceElement", "standInElement"]) assert.doesNotMatch(cards, new RegExp(`export function ${gone}\\(`));
  assert.doesNotMatch(read("packages/workbench/app.css"), /^\.standin\{position:absolute;inset:0;background:var\(--card\);color:var\(--fg\);\n/m);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardBody\(c, inner, body, /);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /CardBody::new\(\)/);
});

test("the surface state of a card is the generated cardSurfaceStatus row with the turning cardSurfaceMark in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardSurfaceStatus");
  assert.equal(component.parts.kind, "row");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  const mark = (await import("../../docs/spec/components/card.json", { with: { type: "json" } })).default.components.find((spec) => spec.name === "cardSurfaceMark");
  assert.equal(mark.parts.kind, "mark");
  assert.equal(mark.parts.turn, "turning");
  assert.doesNotMatch(read("packages/workbench/app.css"), /\.surface-status::before/);
  assert.doesNotMatch(read("packages/workbench/components-shell.js"), /export function surfaceStatusIndicator\(/);
  const mygo = read("packages/workbench-mygo/src/components_cards.go");
  for (const gone of ["surfaceStatusRow", "surfaceSpinner", "statusLabel"]) assert.doesNotMatch(mygo, new RegExp(`func \\(s \\*Shell\\) ${gone}\\(`));
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardSurfaceMark::new\(/);
});

test("the rename field is the generated tabRenameField in the three workbenches, which commits and cancels", async () => {
  const { component, hosts } = await generatedPart("tabRenameField");
  assert.equal(component.parts.kind, "rename");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  // components-bar.js is gone with the hand-drawn bar tab (F1987-34.29), so no barRenameField stays.
  assert.equal(existsSync(new URL("../../packages/workbench/components-bar.js", import.meta.url)), false);
  assert.doesNotMatch(read("packages/workbench-mygo/src/rename.go"), /drawRenameInput/);
  assert.match(read("packages/workbench-gpuikit/src/chrome.rs"), /TabRenameField::new\(/);
});

test("a space tab is the generated spaceTab chip with the generated spaceTabClose over its end in the three workbenches", async () => {
  for (const part of ["spaceTab", "spaceTabClose"]) {
    const { hosts } = await generatedPart(part);
    assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" }, part);
  }
  assert.match(read("packages/workbench-mygo/src/components_spaces.go"), /s\.spaceTab\(c, /);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /SpaceTab::new\(/);
});

test("the gutter of the stage around the plane is the generated planeGutter in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("planeGutter");
  assert.equal(component.parts.kind, "gutter");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /^func stageBox\(/m);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /PlaneGutter::stage\(/);
});

test("the frame of a content card is the generated cardFrame with its focus ring in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardFrame");
  assert.equal(component.parts.kind, "frame");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /^func focusFrame\(/m);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardFrameRing\(c, /);
});

test("a tab of a card head is the generated cardTab with its focus ring in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardTab");
  assert.equal(component.parts.kind, "tab");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench-mygo/src/cards.go"), /^func \(s \*Shell\) drawTab\(/m);
  assert.match(read("packages/workbench/components-card.js"), /cardTabElement\(document, \{ name, title: name \}\)/);
});

test("the frame and the body of a group card are the generated groupCard with its focus mark in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("groupCard");
  assert.equal(component.parts.kind, "group");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench-mygo/src/group_cards.go"), /^func \(s \*Shell\) drawGroupCard\(/m);
  // The frame is the section of the generated groupCard (F1987-71.03), which group-cards.js creates by its factory; no other component
  // module exports a groupCardElement, as one object has one component (F1764).
  assert.match(read("packages/workbench/components-card.js"), /export function groupCardElement\(doc\) \{\n  const root = doc\.createElement\("section"\);/);
  assert.match(read("packages/workbench/group-cards.js"), /groupCardElement\(document\)/);
  assert.doesNotMatch(read("packages/workbench/components-cards.js"), /export function groupCardElement\(/);
});

test("the head row of a content card is the generated cardHead with its line and its fold stages in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardHead");
  assert.equal(component.parts.kind, "head");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /^func \(s \*Shell\) cardLine\(/m);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /let row = card_head_row\(/);
});

test("the text of a card status line is its own child, not the label of the surface state that it holds", () => {
  // The surface state at the start of the status line holds a cardStatusText label of its own, which it replaces on each state.
  assert.match(read("packages/workbench/plane.js"), /let statusText = status\.querySelector\(":scope > \.status__text"\);/);
  assert.match(read("packages/workbench/plane.js"), /el\.querySelector\(":scope > \.status > \.status__text"\)/);
  assert.match(read("packages/workbench/core-exposure.js"), /el\.querySelector\(":scope > \.status > \.status__text"\)/);
});

test("the generated card tab of gpuikit carries its drag command as a TabDrag from the point of its press (F2168)", () => {
  const parts = read("packages/workbench-gpuikit/src/components_cards.rs");
  const tab = parts.slice(parts.indexOf("// generated:begin cardTab"), parts.indexOf("// generated:end cardTab"));
  assert.match(tab, /pub fn drag_command\(mut self, command: crate::settings_controls::Command\) -> Self \{/);
  assert.match(tab, /pub fn on_hold\(mut self, hold: TabHold\) -> Self \{/);
  assert.match(tab, /tab\.on_drag\(TabDrag \{ command \}, move \|drag, _, window, cx\| \{\n\s+let at = pressed\.read\(cx\)\.get\(\);\n\s+hold\(drag, at, window, cx\);/);
  // The release of a drag is no press of the tab, and a dragged tab stands at the dragging opacity of its look.
  assert.match(tab, /if cx\.has_active_drag\(\) \{\n\s+return;\n\s+\}\n\s+press\(window, cx\)/);
  assert.match(tab, /\.when\(self\.dragging, \|tab\| \{\n\s+tab\.opacity\(d\.number\("tab-dragging-opacity"\)\)\n\s+\}\)/);
  assert.match(read("packages/workbench-gpuikit/src/plane_drag.rs"), /pub struct TabDrag \{\n    pub command: Command,\n\}/);
  assert.match(read("packages/workbench-gpuikit/src/cards.rs"), /\.drag_command\(Command::new\("core\.tab\.move", json!\(\{"tab": key\}\)\)\)/);
});
