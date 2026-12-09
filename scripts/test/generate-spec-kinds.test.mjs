// The kinds of the spec surface renderer (docs/spec/spec-renderer.md): the generator writes one drawer per generated component of mygo and
// gpuikit into spec_kinds.go and spec_kinds.rs, read from the signature that its own writer emits, so a plugin spec draws each component
// that core draws and no host draws a kind by hand. This test spawns nothing: it reads the spec and calls the writers of Go and Rust.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { SPEC_KIND_FILES, goSpecArg, repositorySpec, rustSpecArg, specDrawerFindings, specKindFiles } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const files = specKindFiles(repositorySpec());
const go = files[SPEC_KIND_FILES.mygo];
const rust = files[SPEC_KIND_FILES.gpuikit];

test("the spec kind files are the files that the generator writes", () => {
  for (const [path, text] of Object.entries(files)) assert.equal(readFileSync(join(REPOSITORY, path), "utf8"), text, path);
});

test("every generated component of mygo and gpuikit has one drawer of its name", () => {
  for (const component of repositorySpec().filter((each) => each.family !== "room" && each.parts.kind !== "stack")) {
    assert.equal(go.split(`kinds[${JSON.stringify(component.name)}] = `).length, 2, `mygo ${component.name}`);
    assert.equal(rust.split(`kinds.insert(${JSON.stringify(component.name)}.into(), `).length, 2, `gpuikit ${component.name}`);
  }
});

test("no spec node draws a stack, the toast layer of a window", () => {
  const stacks = repositorySpec().filter((each) => each.parts.kind === "stack");
  assert.ok(stacks.length > 0, "the spec holds a stack");
  for (const { name } of stacks) {
    assert.ok(!go.includes(`kinds[${JSON.stringify(name)}] = `), `mygo ${name}`);
    assert.ok(!rust.includes(`kinds.insert(${JSON.stringify(name)}.into(), `), `gpuikit ${name}`);
  }
});

test("a number param reads the number of the node, and a children param of a builder draws the children in one box", () => {
  assert.match(go, /s\.toastBar\(c, specFraction\(n, "left"\), specFloat\(n, "time"\), /);
  assert.match(rust, /ToastBar::new\(spec_fraction\(n, "left"\), spec_float\(n, "time"\), /);
  assert.match(rust, /ChromeBell::new\([^\n]*\.count\(gpui_kit::div\(\)\.children\(children\)\)/);
});

test("a drawer of mygo calls the draw method with the element, the props and the event of the node", () => {
  assert.match(go, /\ts\.chromeAct\(c, n\.Expose, specCommand\(n, "press"\), specText\(n, "label"\), specText\(n, "icon"\), specParams\(n, "press"\)\)\n/);
  assert.match(go, /\ts\.statusBar\(c, n\.Expose, specAxis\(n, "size", 0\), specAxis\(n, "size", 1\), specLength\(n, "topLine", s\.palette\.BorderWidth\), children\)\n/);
  assert.match(go, /\ts\.statusText\(c, n\.Expose, specText\(n, "text"\), specColor\(s, n, "color", "fg"\)\)\n/);
  assert.match(go, /\ts\.noticeProgressBar\(c, specFraction\(n, "fraction"\)\)\n/);
  assert.match(go, /\tstatusSpacer\(c\)\n/);
  assert.match(go, /specChoices\(n, "options"\), specNow\(n, "now"\), specFlag\(n, "disabled"\), specCommand\(n, "select"\), specSelect\(n\)\)/);
});

test("a drawer of gpuikit builds the component with the binder, the props, the press and the children of the node", () => {
  assert.match(rust, /ChromeAct::new\(\s*&binder,\s*n\.expose\.clone\(\),\s*spec_text\(n, "label"\),\s*spec_text\(n, "icon"\),\s*look,?\s*\)\s*\.on_press\(spec_press\(&press, n, "press"\)\)/);
  assert.match(rust, /NoticeHeading::new\(spec_text\(n, "text"\), look\)/);
  assert.match(rust, /\.named\(&binder, n\.expose\.clone\(\)\)/);
  assert.match(rust, /StatusBar::new\(\s*&binder,\s*n\.expose\.clone\(\),\s*spec_size\(n, "size"\),\s*spec_length\(n, "topLine", look\.palette\.bw\),\s*look,?\s*\)\s*\.children\(children\)/);
  assert.match(rust, /\.on_choose\(spec_choose\(&press, n\)\)/);
});

test("only the renderer and the generated kinds hold drawers of a kind", () => {
  assert.deepEqual(specDrawerFindings(REPOSITORY), []);
  const planted = { "packages/workbench-mygo/src/chrome.go": "var x SpecDrawer\n", "packages/workbench-mygo/src/chrome_test.go": "var y SpecDrawer\n" };
  assert.deepEqual(specDrawerFindings(REPOSITORY, planted), [
    "packages/workbench-mygo/src/chrome.go: a SpecDrawer is written by hand; the drawers of the kinds come from scripts/generate-components.mjs",
  ]);
});

test("a missing length prop reads the default of its spec param, a theme length, and 0 only for a param without a default", () => {
  const component = { name: "probe", parts: { kind: "row" }, params: [{ name: "line", kind: "length", default: "bw" }, { name: "gap", kind: "length" }, { name: "odd", kind: "length", default: "nowhere" }] };
  assert.equal(goSpecArg(component, "line", "float32"), 'specLength(n, "line", s.palette.BorderWidth)');
  assert.equal(rustSpecArg(component, "line", "Pixels"), 'spec_length(n, "line", look.palette.bw)');
  assert.equal(goSpecArg(component, "gap", "float32"), 'specLength(n, "gap", 0)');
  assert.equal(rustSpecArg(component, "gap", "Pixels"), 'spec_length(n, "gap", px(0.))');
  assert.throws(() => goSpecArg(component, "odd", "float32"), /probe: the length default nowhere of odd has no value in mygo/);
  assert.throws(() => rustSpecArg(component, "odd", "Pixels"), /probe: the length default nowhere of odd has no value in gpuikit/);
});

test("a missing text or color prop reads the default of its spec param", () => {
  const component = { name: "probe", parts: { kind: "row" }, params: [{ name: "bounds", kind: "text", default: "0 0 16 16" }, { name: "tone", kind: "color", default: "fg2" }, { name: "ink", kind: "color" }] };
  assert.equal(goSpecArg(component, "bounds", "string"), 'specTextOr(n, "bounds", "0 0 16 16")');
  assert.equal(rustSpecArg(component, "bounds", "impl Into<SharedString>"), 'spec_text_or(n, "bounds", "0 0 16 16")');
  assert.equal(goSpecArg(component, "tone", "ui.Color"), 'specColor(s, n, "tone", "fg2")');
  assert.equal(rustSpecArg(component, "tone", "Rgba"), 'spec_color(&look, n, "tone", "fg2")');
  assert.equal(goSpecArg(component, "ink", "ui.Color"), 'specColor(s, n, "ink", "fg")');
});

test("the picker and the select read the depth, the highlight, the icon and the options of a node", () => {
  assert.match(go, /\ts\.pickerGroup\(c, children, specDepth\(n, "depth"\)\)\n/);
  assert.match(go, /specFlag\(n, "grouped"\), specDepth\(n, "depth"\), specHighlight\(n, "highlighted"\)\)/);
  assert.match(rust, /PickerGroup::new\(spec_depth\(n, "depth"\), look\)\.children\(children\)/);
  assert.match(rust, /PickerItem::new\([^;]*spec_optional_text\(n, "icon"\)[^;]*spec_depth\(n, "depth"\), look\)\.on_press\(spec_press\(&press, n, "press"\)\)\.into_any_element\(\)/);
  assert.match(rust, /ControlsSelect::new\(&binder, n\.expose\.clone\(\), spec_name\(n, "option"\), spec_name\(n, "current"\), spec_select_options\(n, "options"\), look\)/);
});
