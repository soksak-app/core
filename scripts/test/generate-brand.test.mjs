// The button of an image icon (F1987-6.24, docs/spec/host-parity.md#components-from-one-spec): a declared icon of the shape image keeps its
// own colors, so the button draws it at a chrome text size -at-base, as wide as its box keeps it, with no stroke, and its current color
// is a mode color, the chrome value <name>-dark or <name>-light of the palette mode. The logo of the title bar, chromeBrand, is that button.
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

/** A button of an image icon of the family menu: the icon at the text size brand-logo-at-base in the mode color brand-text. */
const sampleLogo = (look = {}, change = {}) => ({
  name: "sampleLogo",
  family: "menu",
  summary: "a sample logo",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { scale: "brand-logo-at-base" }, color: { mode: "brand-text" }, frame: true, ...look },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-logo" } },
  ...change,
});

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

test("the reader takes an image icon at a text size -at-base in a mode color, and refuses a mode color elsewhere", () => {
  assert.equal(readOne(sampleLogo()).length, 1);
  const hover = { states: [{ state: "hover", look: { color: "fg" } }] };
  for (const [component, refusal] of [
    [sampleLogo({ icon: { scale: "brand-logo-at-base", size: "act-icon" } }), /the look icon has both size and scale/],
    [sampleLogo({ icon: { scale: "brand-logo-at-base", stroke: "act" } }), /the look icon of a scale has no stroke/],
    [sampleLogo({ icon: { scale: "act-icon" } }), /the look icon scale act-icon is no chrome metric -at-base/],
    [sampleLogo({ icon: { scale: "brand-logos-at-base" } }), /the look icon scale brand-logos-at-base is no chrome metric -at-base/],
    [sampleLogo({ color: "fg" }), /the look color of an icon of a scale is no mode color/],
    [sampleLogo({ color: { mode: "brand-texts" } }), /the look color mode brand-texts has no chrome values brand-texts-dark and brand-texts-light/],
    [sampleLogo({ icon: { size: "act-icon", stroke: "act" } }), /the look color mode brand-text needs an icon of a scale/],
    [sampleLogo({}, hover), /the state hover of an icon of a scale draws no color/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});

// The page draws the markup of the declared icon with its own box and no paint, as high as the size times the metric over text-base and
// as wide as its box keeps it, in the mode color of dark and a rule of the light mode. A button of the frame zooms by the frame text factor
// unless its page target inherits frame from a container that zooms (F1987-51.02).
test("a button of an image icon of the page draws the icon markup at its scale in a rule per mode", () => {
  const [component] = readOne(sampleLogo());
  assert.equal(writerOf("page", 0)(component), [
    "/** Creates a sample logo in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */",
    "export function sampleLogoElement(doc, { name, label, icon } = {}) {",
    '  const el = doc.createElement("button");',
    '  el.className = "sample-logo";',
    '  el.type = "button";',
    "  el.dataset.expose = name;",
    "  el.title = label;",
    '  el.setAttribute("aria-label", label);',
    "  el.innerHTML = iconMarkup(icon);",
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(writerOf("page", 1)(component), [
    "button.sample-logo{display:inline-flex;align-items:center;justify-content:center;flex:none;padding:0;border:0;background:none;"
      + "color:var(--brand-text-dark);cursor:pointer}",
    ":root[data-mode=light] button.sample-logo{color:var(--brand-text-light)}",
    "button.sample-logo > svg{height:calc(var(--size) * var(--brand-logo-at-base) / var(--text-base));width:auto}",
    "button.sample-logo:focus-visible{outline:var(--bw) solid var(--rail);outline-offset:0;box-shadow:0 0 0 calc(var(--bw) + var(--set-focus-ring)) var(--acc-soft)}",
    // A button of the frame that no zoomed row holds zooms by the frame text factor (F1987-46.4).
    ":root[data-frame-text] button.sample-logo{zoom:var(--frame-text)}",
  ].join("\n"));
});

// mygo draws the declared icon through drawImageIcon of the shell, which keeps the proportions of its box, at the frame text size of the
// metric, with the mode value of the color.
test("a button of an image icon of mygo draws the icon through drawImageIcon in the mode value of its color", () => {
  const [component] = readOne(sampleLogo());
  assert.equal(writerOf("mygo")(component), [
    "// sampleLogo draws a sample logo: the declared icon icon, an image of its own colors, at the text size brand-logo-at-base in the mode color",
    "// brand-text, and label is its name and its tooltip. It presses the command command with params under the element name name.",
    "func (s *Shell) sampleLogo(c *ui.Context, name, command, label, icon string, params any) ui.Element {",
    '\tbutton := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label)',
    "\ts.partFocus(button, button.FocusVisible(), 0)",
    "\tbutton.Shrink(0).Center()",
    "\tbutton.Children(func() {",
    '\t\ts.drawImageIcon(c, icon, s.modeValue("brand-text"), s.frameLength(s.textAt(s.metrics.brandLogoAtBase)))',
    "\t})",
    "\treturn button",
    "}",
  ].join("\n"));
});

// gpuikit draws ImageIcon of components.rs at the text of the frame look in the chrome color of the mode of the palette, and an icon that
// ImageIcon cannot draw is reported through the binder, so the button stays without an icon and nothing panics.
test("a button of an image icon of gpuikit draws ImageIcon in the color of the mode of the palette and reports a refusal", () => {
  const [component] = readOne(sampleLogo());
  const rust = writerOf("gpuikit")(component);
  assert.equal(rust.split("\n").slice(0, 2).join("\n"), [
    "/// SampleLogo is a sample logo: the declared icon icon, an image of its own colors, at the text size brand-logo-at-base in the mode color",
    "/// brand-text. It is the element of its name with the role button, and label is its name and its tooltip.",
  ].join("\n"));
  const render = rust.slice(rust.indexOf("impl RenderOnce for SampleLogo {"));
  assert.equal(render, [
    "impl RenderOnce for SampleLogo {",
    // A part without a press of its caller makes the press of its command (F2083).
    "    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        if self.press.is_none() {",
    "            self.press = self",
    "                .commands",
    "                .press()",
    "                .and_then(|command| self.binder.press(command));",
    "        }",
    "        let id = ElementId::Name(self.name.clone());",
    "        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);",
    "        let ring = crate::components::part_focus(&self.look);",
    "        let icon = match crate::components::ImageIcon::new(",
    "            self.icon,",
    '            format!("brand-text-{}", self.look.palette.mode),',
    '            self.look.text("brand-logo-at-base"),',
    "        ) {",
    "            Ok(icon) => Some(icon),",
    "            Err(error) => {",
    '                self.binder.fail("workbench", error);',
    "                None",
    "            }",
    "        };",
    '        let button = crate::components::accessible(div().id(id), "button", self.label.clone())',
    "            .track_focus(&focus)",
    "            .cursor_pointer()",
    "            .flex()",
    "            .flex_none()",
    "            .items_center()",
    "            .justify_center()",
    "            .tipped(self.label.clone(), self.look.look())",
    "            .focus_visible(move |style| style.shadow(ring))",
    "            .when_some(self.press.clone(), |button, press| {",
    "                button.on_click(move |_, window, cx| {",
    "                    cx.stop_propagation();",
    "                    press(window, cx)",
    "                })",
    "            })",
    "            .children(icon);",
    "        let bound = Bound::new(self.binder, self.name, button)",
    "            .focus(&focus)",
    '            .role("button")',
    "            .text(self.label)",
    // The element states the command that the part holds, pressed or not (docs/spec/exposure.md#window-snapshot, F1987-58.17).
    "            .held(self.commands.press())",
    "            .disabled(self.press.is_none());",
    "        match self.press {",
    "            Some(press) => bound.on_press(press),",
    "            None => bound,",
    "        }",
    "    }",
    "}",
  ].join("\n"));
  // The palette carries its mode, and ImageIcon refuses by a result where the hand Logo panicked.
  const components = read("packages/workbench-gpuikit/src/components.rs");
  assert.match(components, /pub mode: &'static str,/);
  assert.match(components, /pub fn new\(\s*name: impl Into<SharedString>,\s*color: impl Into<SharedString>,\s*height: Pixels,\s*\) -> Result<Self, String> \{/);
});

// The logo of the title bar is chromeBrand of the spec. The hosts agree on its drawn values, the logo at brand-logo-at-base in the brand
// text of the mode with no hover, which stay; the page drew a div of the role img that a hand bind pressed, while mygo and gpuikit drew a
// button, and the design .logo-btn (docs/design/settings-projects-plugins.html:342) is a button, so the page now draws a button too.
test("the logo of the title bar is the button chromeBrand of the spec, which every host draws", () => {
  const spec = JSON.parse(read("docs/spec/components/menu.json")).components.find((component) => component.name === "chromeBrand");
  assert.ok(spec !== undefined, "menu.json has no chromeBrand");
  assert.equal(spec.role, "button");
  assert.deepEqual(spec.params, [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }]);
  assert.deepEqual(spec.parts, { kind: "button", text: "label", icon: "icon" });
  assert.deepEqual(spec.look, { icon: { scale: "brand-logo-at-base" }, color: { mode: "brand-text" }, frame: true });
  assert.deepEqual(spec.states, []);
  assert.equal(spec.targets.page.class, "brand");
  const page = read("packages/workbench/components-shell.js");
  assert.match(page, /chromeBrandElement\(doc, \{ name: "core\.chrome\.projects", label: "soksak", icon: "brand-logo" \}\)/);
  assert.doesNotMatch(page, /role: "img", "aria-label": "soksak"/);
  assert.doesNotMatch(read("packages/workbench/index.html"), /drawBrandLogo\(document\.querySelector\("\.brand__logo"\)\)/);
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.brand__logo\{/);
  assert.match(css, /\.chrome-bar__lead\{display:flex;margin:0 var\(--u-1\) 0 0;flex:0 0 auto\}/);
  const go = read("packages/workbench-mygo/src/components_chrome.go");
  assert.match(go, /s\.chromeBrand\(c, "core\.chrome\.projects", "core\.projects\.browse", "soksak", "brand-logo", nil\)/);
  assert.doesNotMatch(go, /func \(s \*Shell\) drawBrand\(/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_chrome.rs"), /pub struct Brand \{/);
  assert.match(read("packages/workbench-gpuikit/src/chrome.rs"), /ChromeBrand::new\(/);
});
