// The foot of the settings tab (F1987-7.57, docs/spec/settings.md#saving-and-undo): at least set-foot-h high, it grows to hold the undo
// toast, whose wrapped text makes it taller. A row may spread its items to its two ends (look.justify between). The page, mygo and
// gpuikit draw it from settingsFoot of docs/spec/components/settings.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

const sampleFoot = (look = {}) => ({
  name: "sampleFoot",
  family: "settings",
  summary: "a sample foot",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items", placed: true },
  look: { minHeight: "set-foot-h", align: "center", justify: "between", gap: "u-4", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-foot" } },
});
const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION)[0];
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const written = (target, component, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write(component);

test("a row spreads its items to its two ends in every host, and the reader refuses another justify", () => {
  const component = readOne(sampleFoot());
  assert.equal(typeof component, "object", component);
  assert.match(String(readOne(sampleFoot({ justify: "around" }))), /the look justify around is not between/);
  assert.ok(written("page", component, 1).includes("justify-content:space-between"), written("page", component, 1));
  assert.ok(written("mygo", component).includes(".Justify(ui.SpaceBetween)"), written("mygo", component));
  assert.ok(written("gpuikit", component).includes(".justify_between()"), written("gpuikit", component));
});

test("settingsFoot of the spec is the foot in every host, at least set-foot-h high, and no host fixes its height", () => {
  const spec = JSON.parse(read("docs/spec/components/settings.json")).components.find((each) => each.name === "settingsFoot");
  assert.equal(spec?.look.minHeight, "set-foot-h", "settings.json lacks the foot settingsFoot");
  assert.equal(spec.look.height, undefined);
  const css = read("packages/workbench/settings.css");
  assert.ok(css.includes("generated:begin settingsFoot"), "settings.css lacks the generated block settingsFoot");
  assert.ok(!/^\.set-foot \{/m.test(css), "settings.css still draws the foot by hand");
  assert.ok(read("packages/workbench/settings-components.js").includes("settingsFootElement("), "the page does not draw settingsFoot");
  const go = read("packages/workbench-mygo/src/components_settings.go");
  assert.ok(go.includes("s.settingsFoot(c, func() {"), "mygo does not draw settingsFoot");
  assert.ok(!read("packages/workbench-mygo/src/settings_draw.go").includes("func (s *Shell) settingsFootHeight("), "mygo still fixes the foot height");
  const rust = read("packages/workbench-gpuikit/src/components_settings.rs");
  assert.ok(rust.includes("SettingsFoot::new("), "gpuikit does not draw SettingsFoot");
  assert.ok(!rust.includes(".h(pane.foot_h)"), "gpuikit still fixes the foot height");
});

// F1987-7.60: the line of saving of the foot is settingsFootLine, its ok mark settingsFootOk and its text settingsFootSaved of the spec in
// every host; no host draws the line, the mark or the text by hand.
test("the line of saving, its ok mark and its text are settingsFootLine, settingsFootOk and settingsFootSaved in every host", () => {
  const names = JSON.parse(read("docs/spec/components/settings.json")).components.map((component) => component.name);
  for (const name of ["settingsFootLine", "settingsFootOk", "settingsFootSaved"]) assert.ok(names.includes(name), `the spec has no ${name}`);
  const page = read("packages/workbench/settings-components.js");
  assert.ok(page.includes("settingsFootLineElement(element(") && page.includes("settingsFootOkElement(document")
    && page.includes("settingsFootSavedElement(document"), "the page foot does not compose the line of the spec");
  assert.ok(!/^\.set-foot__(line|ok) \{/m.test(read("packages/workbench/settings.css")), "settings.css keeps a hand rule of the line of saving");
  const mygo = read("packages/workbench-mygo/src/components_settings.go");
  assert.ok(!mygo.includes('s.designIcon("badge-ok")'), "mygo draws the ok mark by hand");
  assert.ok(mygo.includes('s.settingsFootOk(c, "badge-ok")'), "mygo does not draw settingsFootOk");
  const gpuikit = read("packages/workbench-gpuikit/src/components_settings.rs");
  assert.ok(gpuikit.includes("SettingsFootLine::new(") && gpuikit.includes("SettingsFootOk::new(") && gpuikit.includes("SettingsFootSaved::new("),
    "gpuikit does not compose the line of the spec");
  assert.ok(!gpuikit.includes(".text_color(pane.ok)"), "gpuikit draws the ok mark by hand");
});
