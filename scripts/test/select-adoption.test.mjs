// The adoption of the select of the components spec (F1987-6.30, docs/spec/host-parity.md#components-from-one-spec): controlsSelect of
// controls.json draws the select of the settings in every host, the hand selects are gone with their panics, and mygo reads every chrome
// metric that the written method names. These tests read the files of the repository and start nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { TARGETS, blocksOf, readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const file = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(file("packages/workbench/workbench.json"));
const CONTROLS = JSON.parse(file("docs/spec/components/controls.json"));
const SPEC = CONTROLS.components.find((component) => component.name === "controlsSelect");

/** The text of a file outside its generated blocks, and the text of its block name. */
function split(path, name) {
  const text = file(path);
  const lines = text.split("\n");
  const block = blocksOf(text, path).get(name);
  if (block === undefined) return { outside: text, inside: "" };
  return { outside: [...lines.slice(0, block.start), ...lines.slice(block.end + 1)].join("\n"), inside: lines.slice(block.start, block.end + 1).join("\n") };
}

test("controls.json declares controlsSelect, the select of the settings, with the text of its choice as an element", () => {
  assert.ok(SPEC, "docs/spec/components/controls.json has no controlsSelect");
  assert.equal(SPEC.role, "combobox");
  assert.equal(SPEC.parts.kind, "select");
  assert.deepEqual(SPEC.targets.page, { class: "set-select", list: "set-pop", item: "set-opt", kit: "formSelect" });
  assert.equal(SPEC.parts.chevron.stroke, "design");
  assert.equal(SPEC.parts.item.check.stroke, "design");
  const value = SPEC.params.find((param) => param.name === SPEC.parts.value?.element);
  assert.equal(value?.kind, "element", "the select names no value element");
  assert.doesNotThrow(() => readSpec({ components: [SPEC] }, DECLARATION));
});

test("the page draws the select of the spec: formSelect and the rules of .set-select, .set-pop and .set-opt are the generated block", () => {
  const form = split("packages/workbench/components-form.js", "controlsSelect");
  assert.match(form.inside, /export function formSelect\(doc, \{/);
  assert.doesNotMatch(form.outside, /function formSelect/);
  const css = split("packages/workbench/settings.css", "controlsSelect");
  for (const rule of [".set-select{", ".set-pop{", ".set-opt{", ".set-opt--hi{", ".set-opt__check{", ".set-opt__hint{"]) {
    assert.ok(css.inside.includes(rule), `the generated rules have no ${rule}`);
  }
  // A hand rule of a selector that ends at a class of the select draws only the inherited font of every control of the set; a rule of its
  // place names the class of its holder first (.set-side-row .set-select-w).
  const hand = css.outside.replace(/\/\*[\s\S]*?\*\//g, "").split("}").map((rule) => rule.split("{")).filter(([selectors]) => selectors
    .split(",").some((selector) => /^\.set-(select|pop|opt)\b/.test(selector.trim())))
    .filter(([, body]) => body.split(";").map((each) => each.trim()).filter(Boolean).some((each) => !["font: inherit", "letter-spacing: inherit"].includes(each)));
  assert.deepEqual(hand.map(([selectors]) => selectors.trim()), [], "settings.css draws the select by hand");
  const settings = file("packages/workbench/settings-components.js");
  assert.doesNotMatch(settings, /settings choice \$\{String\(now\)\} of \$\{key\} is not declared/);
  assert.match(settings, /formSelect\(document, \{[^}]*report: \(text\) => showError\(document, "workbench", text\)/);
  assert.match(file("packages/plugin-api/ui.js"), /formSelect\(doc, \{[^}]*report: \(text\) => report\(new Error\(text\)\)/);
});

test("mygo draws every select of the settings with controlsSelect and reads every chrome metric that it names", () => {
  assert.ok(split("packages/workbench-mygo/src/components_controls.go", "controlsSelect").inside.includes("func (s *Shell) controlsSelect("));
  const settings = file("packages/workbench-mygo/src/components_settings.go");
  assert.doesNotMatch(settings, /func \(s \*Shell\) drawSelect\(/);
  assert.match(settings, /s\.controlsSelect\(c, /);
  const [component] = readSpec({ components: [SPEC] }, DECLARATION);
  const go = TARGETS.find((target) => target.target === "mygo").write(component);
  const shell = file("packages/workbench-mygo/src/shell.go");
  for (const name of new Set([...go.matchAll(/s\.metrics\.(\w+)/g)].map(([, name]) => name))) {
    assert.match(shell, new RegExp(`read\\("[a-z0-9-]+", &m\\.${name}\\)`), `shell.go reads no chrome metric into ${name}`);
    assert.equal(shell.match(new RegExp(`&m\\.${name}\\)`, "g")).length, 1, `shell.go reads ${name} more than once`);
  }
});

test("gpuikit draws every select with ControlsSelect, and the hand Select and its panics are gone", () => {
  const controls = file("packages/workbench-gpuikit/src/components_controls.rs");
  assert.ok(split("packages/workbench-gpuikit/src/components_controls.rs", "controlsSelect").inside.includes("pub struct ControlsSelect {"));
  assert.doesNotMatch(controls, /pub struct Select \{|panic!\("the select/);
  assert.match(controls, /pub struct SelectOption \{/);
  for (const path of ["components_settings.rs", "settings_tab_view.rs", "components_debug.rs"]) {
    const text = file(`packages/workbench-gpuikit/src/${path}`);
    assert.doesNotMatch(text, /\bSelect::new\(/, `${path} draws the hand Select`);
    assert.match(text, /ControlsSelect::new\(/, `${path} draws no ControlsSelect`);
  }
});

test("the plugin binding holds the element of controlsSelect and its declarations", () => {
  assert.match(split("packages/plugin-api/ui-elements.js", "controlsSelect").inside, /ELEMENTS\.set\("sok-controls-select"/);
  assert.match(split("packages/plugin-api/ui-elements.d.ts", "controlsSelect").inside, /export interface SokControlsSelectElement extends HTMLElement/);
});
