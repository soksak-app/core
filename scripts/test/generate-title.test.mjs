// The tooltip that follows a state of a flag and the colors of the box of a button at rest (F1987-6.25,
// docs/spec/host-parity.md#components-from-one-spec): the toggle of a tab overlay shows `<label>` followed by the show word, and, while it is pressed,
// `<label>` followed by the close-and-show-tab words, with the border edge and the fill bg at rest, in every host from docs/spec/components/controls.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec, repositorySpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const source = (path) => readFileSync(join(REPOSITORY, path), "utf8");

/** A toggle of a label, pressed by its flag, with a tooltip of each state and a framed box at rest. */
const toggle = (change = {}, look = {}) => ({
  name: "sampleToggle",
  family: "controls",
  summary: "a sample toggle",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "pressed", kind: "flag" }],
  parts: { kind: "button", text: "label", children: [{ kind: "text", text: "label", look: { scale: "text-small-at-base", wrap: "none" } }] },
  look: { height: "card-button", padding: ["u-0", "u-4"], radius: "r-2", color: "fg", background: "bg", border: "edge", edge: true, ...look },
  title: "{label} 보기",
  states: [{ state: "hover", look: { border: "rail" } },
    { state: "pressed", look: { background: { mix: "mix-3", of: "rail", with: "bg" }, border: "rail" }, title: "{label} 닫고 탭 보기" }],
  behaviors: ["press"],
  targets: { page: { class: "sample-toggle" } },
  ...change,
});

const refused = (component, pattern) => assert.throws(() => read(component), pattern);

test("the reader takes a title of the component and of one state of a flag, and the colors of a box at rest", () => {
  const read1 = read(toggle());
  assert.equal(read1.title, "{label} 보기");
  assert.equal(read1.states[1].title, "{label} 닫고 탭 보기");
  refused(toggle({ title: "{name} 보기" }), /the title names name, which is no text parameter/);
  refused(toggle({ title: "{missing} 보기" }), /the title names missing, which is no text parameter/);
  refused(toggle({ title: 3 }), /the title is no text/);
  refused(toggle({ title: undefined }), /the title of the state pressed needs the title of the component/);
  refused(toggle({ states: [{ state: "hover", look: { border: "rail" }, title: "{label}" }, toggle().states[1]] }), /the state hover holds a title, which only a state of a flag holds/);
  refused(toggle({ params: [...toggle().params, { name: "tip", kind: "text", into: ["title"] }] }), /a title stands with no parameter into title/);
  refused(toggle({}, { background: "nothing" }), /the look background color nothing is no color parameter and no theme token/);
  refused(toggle({}, { border: "nothing" }), /the look border color nothing is no color parameter and no theme token/);
  refused(toggle({}, { edge: undefined }), /the look border needs the edge/);
});

test("the page writes the title function, the tooltip of the state and the box at rest", () => {
  const component = read(toggle());
  const factory = writerOf("page")(component);
  assert.ok(factory.includes([
    "export function sampleToggleTitle(label, pressed) {",
    "  return pressed ? `${label} 닫고 탭 보기` : `${label} 보기`;",
    "}",
  ].join("\n")), factory);
  assert.ok(factory.includes("  el.title = sampleToggleTitle(label, pressed);"), factory);
  const css = writerOf("page", 1)(component);
  assert.ok(css.includes("border:var(--bw) solid var(--edge);background:var(--bg);"), css);
  assert.ok(!css.includes("solid transparent"), css);
});

test("mygo writes the title function, the tooltip of the pressed element and the box at rest", () => {
  const drawn = writerOf("mygo")(read(toggle()));
  assert.ok(drawn.includes([
    "func sampleToggleTitle(label string, pressed bool) string {",
    "\tif pressed {",
    '\t\treturn label + " 닫고 탭 보기"',
    "\t}",
    '\treturn label + " 보기"',
    "}",
  ].join("\n")), drawn);
  assert.ok(drawn.includes("\tbackground, edge := s.palette.Bg, s.palette.Edge"), drawn);
  assert.ok(drawn.includes(".Tooltip(sampleToggleTitle(label, pressed))"), drawn);
});

test("gpuikit writes the title function, the tooltip of the div and the box at rest", () => {
  const drawn = writerOf("gpuikit")(read(toggle()));
  assert.ok(drawn.includes([
    "pub fn sample_toggle_title(label: &str, pressed: bool) -> String {",
    "    if pressed {",
    '        format!("{label} 닫고 탭 보기")',
    "    } else {",
    '        format!("{label} 보기")',
    "    }",
    "}",
  ].join("\n")), drawn);
  assert.ok(drawn.includes(["            .tipped(", "                sample_toggle_title(&self.label, self.pressed),", "                self.look.look(),", "            )"].join("\n")), drawn);
  assert.ok(drawn.includes("            .border_color(self.look.palette.edge)"), drawn);
  assert.ok(drawn.includes("            .bg(self.look.palette.bg)"), drawn);
  assert.ok(!drawn.includes("crate::components::transparent()"), drawn);
});

test("an item tells apart the elements of one name: mygo binds it, gpuikit keys the element by it, and the page keys it while it is not empty", () => {
  const params = [...toggle().params, { name: "item", kind: "item" }];
  const component = read(toggle({ params }));
  const mygo = writerOf("mygo")(component);
  assert.ok(mygo.includes("func (s *Shell) sampleToggle(c *ui.Context, name, command, label, item string, params any, pressed bool) ui.Element {"), mygo);
  assert.ok(mygo.includes("s.binder.Press(c, name, command, item, params)"), mygo);
  const gpuikit = writerOf("gpuikit")(component);
  assert.ok(gpuikit.includes("    item: SharedString,"), gpuikit);
  assert.ok(gpuikit.includes('        let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());'), gpuikit);
  assert.ok(writerOf("page")(component).includes('if (item !== "") el.dataset.key = item;'), "the page keys the element by its item");
  refused(toggle({ params: [...params, { name: "other", kind: "item" }] }), /only one parameter is an item/);
  refused(toggle({ params: [...params.slice(0, 2), { name: "item", kind: "item" }], behaviors: [], role: null, states: [], title: undefined }), /an item needs an element name and a press/);
});

test("the toggle of a tab overlay is controlsOverlayToggle of the spec, which every host draws in the card head and the layer head", () => {
  const spec = repositorySpec().find((component) => component.name === "controlsOverlayToggle");
  assert.ok(spec !== undefined, "controls.json has no controlsOverlayToggle");
  assert.equal(spec.targets.page.kit, "formOverlayToggle");
  // The page and the kit: the generated shape, which the card head and the kit OverlayToggle draw.
  assert.match(source("packages/workbench/components-form.js"), /generated:begin controlsOverlayToggle[\s\S]*export function formOverlayToggle\(doc, \{ label, pressed = false \}\)/);
  assert.match(source("packages/workbench/components-card.js"), /formOverlayToggle\(document, \{ label, pressed: shown \}\)/);
  assert.match(source("packages/plugin-api/ui.js"), /formOverlayToggle\(doc, \{ label, pressed: shown \}\)/);
  assert.doesNotMatch(source("packages/workbench/settings.css"), /^\.set-overlay-toggle \{/m);
  // mygo: the head draws the generated part, and the menu of a folded head shows its title.
  const overlays = source("packages/workbench-mygo/src/tab_overlays.go");
  assert.match(overlays, /s\.controlsOverlayToggle\(/);
  assert.match(source("packages/workbench-mygo/src/picker.go"), /controlsOverlayToggleTitle\(overlay\.Label, overlay\.Shown\)/);
  assert.doesNotMatch(source("packages/workbench-mygo/src/components_cards.go"), /func overlayToggleLook|func \(s \*Shell\) overlayToggle\(/);
  // gpuikit: the head draws the generated part, and the menu of a folded head shows its title.
  const cards = source("packages/workbench-gpuikit/src/components_cards.rs");
  assert.match(cards, /impl RenderOnce for OverlayToggle \{[^}]*ControlsOverlayToggle::new\(/);
  assert.doesNotMatch(cards, /pub fn overlay_tip/);
  assert.match(source("packages/workbench-gpuikit/src/card_commands.rs"), /controls_overlay_toggle_title\(&overlay\.label, overlay\.shown\)/);
});
