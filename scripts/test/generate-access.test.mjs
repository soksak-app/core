// The accessibility of the generated gpuikit parts (F1987-6.9, docs/spec/host-parity.md#components-from-one-spec): Bound records the
// role and the text of an element in the element tree of soksak, but GPUI reads the role, the name and the states of the accessibility
// tree from the div itself (gpui-pre 0.3.15 src/elements/div.rs:1357 role, 1379 aria_label, 1453 aria_toggled; Div::a11y_role at 2007
// reports no role without override_role). A hand Button of gpui-base sets them (base/src/button.rs:287-292), so a generated part gives
// its div the role, the label and the states that it gives Bound, through accessible and toggled of components.rs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec, repositorySpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const rust = generator.TARGETS.find((entry) => entry.target === "gpuikit").write;
/** The role that Bound records for a role of the spec. */
const boundRole = (role) => (role === "image" ? "img" : role);

const iconSwitch = {
  name: "sampleAct",
  family: "menu",
  summary: "a sample icon switch",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }, { name: "pressed", kind: "flag" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-2", color: "fg2", frame: true },
  states: [{ state: "pressed", look: {} }, { state: "hover", look: { color: "fg", background: "inset" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-act" } },
};

test("a gpuikit button of an icon gives its div the role button, its label and its pressed state", () => {
  const component = rust(readSpec({ components: [iconSwitch] }, DECLARATION)[0]);
  for (const line of [
    '        let button = crate::components::accessible(div().id(id), "button", self.label.clone())',
    "            .aria_toggled(crate::components::toggled(self.pressed))",
    "            .track_focus(&focus)",
  ]) {
    assert.ok(component.includes(`${line}\n`), `${line}\n${component}`);
  }
  const plain = rust(readSpec({ components: [{ ...iconSwitch, params: iconSwitch.params.slice(0, 3), states: iconSwitch.states.slice(1) }] }, DECLARATION)[0]);
  assert.ok(!plain.includes("aria_toggled"), plain);
});

test("every generated gpuikit part of an element and a role gives its div the role that Bound records", () => {
  // Radios draw the RadioGroup and Radio of gpui-base, which give their own roles (gpui-base 0.12.0 src/radio_group.rs:310, src/radio.rs:222),
  // a field draws the Input of gpui-base, whose element gives itself the role TextInput (gpui-base src/input/base/mod.rs:267), and a
  // toggle the Switch of gpui-base, which gives its own role, and a tab strip the Tabs of gpui-base, which gives itself the role
  // TabList (gpui-base 0.12.0 src/tabs.rs:507), so none gives a second node of its role; Bound records the role.
  const parts = repositorySpec().filter((component) => component.role !== null && component.element !== null && component.parts.kind !== "radios");
  assert.ok(parts.length >= 6, parts.map((component) => component.name).join(", "));
  for (const component of parts) {
    const written = rust(component);
    if (component.parts.kind === "field" || component.parts.kind === "toggle") {
      const kit = component.parts.kind === "field" ? "gpui_kit::base::input::Input::new(" : "Switch::new(";
      assert.ok(written.includes(kit), `${component.name} draws no ${kit} of gpui-base\n${written}`);
      assert.ok(written.includes(`.role("${boundRole(component.role)}")`), `${component.name} records no role through Bound\n${written}`);
      continue;
    }
    if (component.role === "tablist" && written.includes("gpui_kit::base::Tabs::new(")) {
      assert.ok(written.includes('.role("tablist")'), `${component.name} records no role through Bound\n${written}`);
      continue;
    }
    const at = written.indexOf("crate::components::accessible(");
    assert.ok(at >= 0, `${component.name} gives its div no accessible role\n${written}`);
    assert.ok(written.slice(at).includes(`"${boundRole(component.role)}"`), `${component.name}: role ${component.role}\n${written}`);
    assert.ok(written.slice(at).includes(`.role("${boundRole(component.role)}")`), `${component.name} records the same role through Bound\n${written}`);
  }
});

test("components.rs maps each role of Bound to the role of the accessibility tree and a flag to its toggled state", () => {
  const source = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components.rs"), "utf8");
  assert.match(source, /pub fn accessible\(\n?\s*element: Stateful<Div>,\n?\s*role: &str,\n?\s*label: impl Into<SharedString>,?\n?\) -> ObservedElement<Stateful<Div>> \{/);
  for (const [role, kit] of [["button", "Button"], ["link", "Link"], ["radio", "RadioButton"], ["radiogroup", "RadioGroup"], ["group", "Group"],
    ["img", "Image"], ["heading", "Heading"], ["paragraph", "Paragraph"], ["combobox", "ComboBox"]]) {
    assert.ok(source.includes(`"${role}" => Role::${kit},`), `${role} → Role::${kit}`);
  }
  assert.match(source, /pub fn toggled\(on: bool\) -> Toggled \{/);
});

test("the gpuikit select gives its box the expanded state that Bound records", () => {
  // A ComboBox of the accessibility tree is heard open or closed by its expanded state (gpui-pre 0.3.15 src/elements/div.rs:1447
  // aria_expanded), which Bound records as expanded(open) and the div gives the tree only when it is set on the div.
  const select = repositorySpec().find((component) => component.parts.kind === "select");
  assert.ok(select !== undefined, "the spec holds a select");
  const written = rust(select);
  const line = '        let face =\n            crate::components::accessible(face, "combobox", shown.clone()).aria_expanded(open);';
  assert.ok(written.includes(`${line}\n`), `${line}\n${written}`);
  assert.ok(written.includes("            .expanded(open)\n"), `Bound records the same state\n${written}`);
});
