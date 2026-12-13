// The kinds of the spec surface renderer (docs/spec/spec-renderer.md): the generator writes one drawer per generated component of mygo and
// gpuikit into spec_kinds.go and components_spec_kinds.rs, read from the signature that its own writer emits, so a plugin spec draws each component
// that core draws and no host draws a kind by hand. This test spawns nothing: it reads the spec and calls the writers of Go and Rust.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { SPEC_DRAWN_FAMILIES, SPEC_KIND_FILES, engineGaps, goSpecArg, specKindName, repositorySpec, rustSpecArg, specColorTokens, specDrawerFindings, specKindFiles } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const files = specKindFiles(repositorySpec());
const go = files[SPEC_KIND_FILES.mygo];
const rust = files[SPEC_KIND_FILES.gpuikit];
const page = files[SPEC_KIND_FILES.page];

test("the spec kind files are the files that the generator writes", () => {
  for (const [path, text] of Object.entries(files)) assert.equal(readFileSync(join(REPOSITORY, path), "utf8"), text, path);
});

test("every generated component of mygo and gpuikit has one drawer of its name", () => {
  for (const component of repositorySpec().filter(SPEC_DRAWN_FAMILIES)) {
    // A generic component draws its kind (docs/spec/spec-renderer.md#generic-kinds).
    const kind = JSON.stringify(specKindName(component));
    assert.equal(go.split(`kinds[${kind}] = `).length, 2, `mygo ${kind}`);
    assert.equal(rust.split(`kinds.insert(${kind}.into(), `).length, 2, `gpuikit ${kind}`);
    assert.equal(page.split(`  ${kind}: (doc, n, children, ctx) => `).length, 2, `page ${kind}`);
  }
});

test("a children param of a builder draws the children in one box", () => {
  assert.match(rust, /ChromeBell::new\([^\n]*\.count\(gpui_kit::div\(\)\.children\(children\)\)/);
});

test("a drawer of mygo calls the draw method with the element, the props and the event of the node", () => {
  assert.match(go, /\ts\.chromeAct\(c, n\.Expose, specCommand\(n, "press"\), specText\(n, "label"\), specText\(n, "icon"\), specParams\(n, "press"\)\)\n/);
  assert.match(go, /\ts\.statusBar\(c, n\.Expose, specAxis\(n, "size", 0\), specAxis\(n, "size", 1\), specLengthOr\(n, "topLine", s\.palette\.BorderWidth\), children\)\n/);
  assert.match(go, /\ts\.statusText\(c, n\.Expose, specText\(n, "text"\), specColor\(s, n, "color"\)\)\n/);
  assert.match(go, /\ts\.noticeProgressBar\(c, specFraction\(n, "fraction"\)\)\n/);
  assert.match(go, /\tstatusSpacer\(c\)\n/);
  assert.match(go, /specChoices\(n, "options"\), specNow\(n, "now"\), specFlag\(n, "disabled"\), specCommand\(n, "select"\), specSelect\(n\)\)/);
});

test("a drawer of gpuikit builds the component with the binder, the props, the press and the children of the node", () => {
  assert.match(rust, /ChromeAct::new\(\s*&binder,\s*n\.expose\.clone\(\),\s*spec_text\(n, "label"\),\s*spec_text\(n, "icon"\),\s*look,?\s*\)\s*\.on_press\(spec_press\(&press, n, "press"\)\)/);
  assert.match(rust, /NoticeHeading::new\(spec_text\(n, "text"\), look\)/);
  // An optional own name binds the part only when the node has an expose (F2173 spec_own).
  assert.match(rust, /let part = match spec_own\(n\) \{ Some\(value\) => part\.named\(&binder, value\), None => part \}/);
  assert.match(rust, /StatusBar::new\(\s*&binder,\s*n\.expose\.clone\(\),\s*spec_size\(n, "size"\),\s*spec_length_or\(n, "topLine", look\.palette\.bw\),\s*look,?\s*\)\s*\.children\(children\)/);
  assert.match(rust, /\.on_choose\(spec_choose\(&press, n\)\)/);
  // A children param that a builder takes as one element gets the children of the node in a box.
  assert.match(rust, /ChromeBell::new\([^\n]*\.count\(gpui_kit::div\(\)\.children\(children\)\)/);
});

test("only the renderer and the generated kinds hold drawers of a kind", () => {
  assert.deepEqual(specDrawerFindings(REPOSITORY), []);
  const planted = { "packages/workbench-mygo/src/chrome.go": "var x SpecDrawer\n", "packages/workbench-mygo/src/chrome_test.go": "var y SpecDrawer\n" };
  assert.deepEqual(specDrawerFindings(REPOSITORY, planted), [
    "packages/workbench-mygo/src/chrome.go: a SpecDrawer is written by hand; the drawers of the kinds come from scripts/generate-components.mjs",
  ]);
});

test("a missing length prop reads the default of its spec param, a theme length; a length without a default is required", () => {
  const component = { name: "probe", parts: { kind: "row" }, params: [{ name: "line", kind: "length", default: "bw" }, { name: "gap", kind: "length" }, { name: "odd", kind: "length", default: "nowhere" }] };
  assert.equal(goSpecArg(component, "line", "float32"), 'specLengthOr(n, "line", s.palette.BorderWidth)');
  assert.equal(rustSpecArg(component, "line", "Pixels"), 'spec_length_or(n, "line", look.palette.bw)');
  assert.equal(goSpecArg(component, "gap", "float32"), 'specLength(n, "gap")');
  assert.equal(rustSpecArg(component, "gap", "Pixels"), 'spec_length(n, "gap")');
  assert.throws(() => goSpecArg(component, "odd", "float32"), /probe: the length default nowhere of odd has no value in mygo/);
  assert.throws(() => rustSpecArg(component, "odd", "Pixels"), /probe: the length default nowhere of odd has no value in gpuikit/);
});

test("a missing text or color prop reads the default of its spec param; a color without a default is required", () => {
  const component = { name: "probe", parts: { kind: "row" }, params: [{ name: "bounds", kind: "text", default: "0 0 16 16" }, { name: "tone", kind: "color", default: "fg2" }, { name: "ink", kind: "color" }] };
  assert.equal(goSpecArg(component, "bounds", "string"), 'specTextOr(n, "bounds", "0 0 16 16")');
  assert.equal(rustSpecArg(component, "bounds", "impl Into<SharedString>"), 'spec_text_or(n, "bounds", "0 0 16 16")');
  assert.equal(goSpecArg(component, "tone", "ui.Color"), 'specColorOr(s, n, "tone", "fg2")');
  assert.equal(rustSpecArg(component, "tone", "Rgba"), 'spec_color_or(&look, n, "tone", "fg2")');
  assert.equal(goSpecArg(component, "ink", "ui.Color"), 'specColor(s, n, "ink")');
  assert.equal(rustSpecArg(component, "ink", "Rgba"), 'spec_color(&look, n, "ink")');
});

test("the props of each kind: a prop whose param has no default is required, and a color prop names a theme token", () => {
  assert.match(go, /\tprops\["statusText"\] = \[\]SpecProp\{\{Name: "color", Kind: "color", Required: true\}\}\n/);
  assert.match(go, /\tprops\["statusButton"\] = \[\]SpecProp\{\{Name: "label", Kind: "text", Required: true\}, \{Name: "color", Kind: "color"\}\}\n/);
  assert.match(go, /\tprops\["chromeAct"\] = \[\]SpecProp\{\{Name: "label", Kind: "text", Required: true\}, \{Name: "icon", Kind: "icon", Required: true\}\}\n/);
  assert.match(go, /\tprops\["noticeProgressBar"\] = \[\]SpecProp\{\{Name: "fraction", Kind: "fraction", Required: true\}\}\n/);
  assert.match(rust, /    props\.insert\("statusText", vec!\[SpecProp \{ name: "color", kind: "color", required: true \}\]\);\n/);
  assert.match(rust, /    props\.insert\("statusButton", vec!\[SpecProp \{ name: "label", kind: "text", required: true \}, SpecProp \{ name: "color", kind: "color", required: false \}\]\);\n/);
  // A flag reads false, an element names a part, an item is the key of the row and a tone or a choice has its default: none is required.
  assert.doesNotMatch(go, /Name: "(pressed|disabled|name|key|item|state|place)"/);
  // A text read from the row, such as the item of a settings dot, is no prop.
  assert.match(go, /\tprops\["settingsMenuDot"\] = \[\]SpecProp\{\{Name: "label", Kind: "text", Required: true\}\}\n/);
});

test("the picker and the select read the depth, the highlight, the icon and the options of a node", () => {
  // The picker heading uses its row key for group; its SVG, bounds and label precede children and depth (F1987-27.68, F1987-27.70, F1987-27.73).
  assert.match(go, /\ts\.pickerGroup\(c, n\.Item, specText\(n, "plane"\), specTextOr\(n, "bounds", "0 0 16 10"\), specText\(n, "label"\), children, specDepth\(n, "depth"\)\)\n/);
  assert.match(go, /specFlag\(n, "grouped"\), specDepth\(n, "depth"\), specHighlight\(n, "highlighted"\)\)/);
  assert.match(rust, /PickerGroup::new\(&binder, n\.item\.clone\(\), spec_text\(n, "label"\), spec_optional_text\(n, "plane"\), spec_depth\(n, "depth"\), look\)\.children\(children\)/);
  assert.match(rust, /PickerItem::new\([^;]*spec_optional_text\(n, "icon"\)[^;]*spec_depth\(n, "depth"\), look\)\.on_press\(spec_press\(&press, n, "press"\)\)\.into_any_element\(\)/);
  assert.match(rust, /ControlsSelect::new\(&binder, n\.expose\.clone\(\), spec_name\(n, "option"\), spec_name\(n, "current"\), spec_select_options\(n, "options"\), look\)/);
});

test("the color tokens are the theme tokens that a theme mode colors or that the chrome colors on light and on dark", () => {
  const declaration = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
  const tokens = specColorTokens(declaration);
  assert.ok(tokens.includes("acc-soft") && tokens.includes("acc-fg") && tokens.includes("bg"));
  for (const shape of ["r", "bw", "half-gap", "font", "size"]) assert.ok(!tokens.includes(shape), shape);
  const planted = {
    themeTokens: ["--bg", "--glow", "--ink", "--r"],
    themes: [{ name: "t", shape: {}, dark: { bg: "#000", glow: "#111" }, light: { bg: "#fff", glow: "#eee" } }],
    chrome: { "ink-on-light": "#111", "ink-on-dark": "#fff" },
  };
  assert.deepEqual(specColorTokens(planted), ["bg", "glow", "ink"]);
});

test("the token tables of both hosts are generated from the color tokens, and no hand list of tokens is left", () => {
  const declaration = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
  const tokens = specColorTokens(declaration);
  assert.match(go, /\nfunc specPaletteColors\(p Palette\) map\[string\]PaletteColor \{\n/);
  assert.match(rust, new RegExp(`\\npub const SPEC_TOKENS: \\[&str; ${tokens.length}\\] = \\[`));
  assert.match(rust, /\npub fn spec_token\(look: &FrameLook, name: &str\) -> Option<Rgba> \{\n/);
  for (const token of tokens) {
    const upper = token.replace(/(^|-)([a-z0-9])/g, (_, __, ch) => ch.toUpperCase());
    assert.ok(new RegExp(`\\t${JSON.stringify(token)}: +p\\.${upper},`).test(go), `mygo ${token}`);
    assert.ok(rust.includes(`${JSON.stringify(token)} => p.${token.replace(/-/g, "_")},`), `gpuikit ${token}`);
  }
  const goHand = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/spec_surface.go"), "utf8");
  const rustHand = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/spec_surface.rs"), "utf8");
  assert.doesNotMatch(goHand, /func specPaletteColors/);
  assert.doesNotMatch(rustHand, /SPEC_TOKENS: \[|fn spec_token\b/);
});

test("a drawer of the page calls the generated factory of the page with the element, the props and the children of the node", () => {
  assert.match(page, /^\/\/ Code generated by scripts\/generate-components\.mjs/);
  assert.match(page, /^import \{ [^}]*\bchromeActElement\b[^}]*\} from "\.\/components-shell\.js";$/m);
  assert.match(page, /"chromeAct": \(doc, n, children, ctx\) => chromeActElement\(doc, \{ name: n\.expose, label: specText\(n, "label"\), icon: specText\(n, "icon"\) \}\),/);
  assert.match(page, /"statusBar": \(doc, n, children, ctx\) => specParent\(statusBarElement\(doc, \{ size: null \}\), children\),/);
  assert.match(page, /"statusText": \(doc, n, children, ctx\) => statusTextElement\(doc, \{ name: specOwn\(n\), text: specText\(n, "text"\) \}\),/);
  assert.match(page, /"noticeProgressBar": \(doc, n, children, ctx\) => noticeProgressBarElement\(doc, specFraction\(n, "fraction"\)\),/);
  assert.match(page, /"statusDot": \(doc, n, children, ctx\) => statusDotElement\(doc, \{ state: specNow\(n, "state"\) \}\),/);
  assert.match(page, /"pickerGroup": \(doc, n, children, ctx\) => pickerGroupElement\(doc, \{ group: n\.item, plane: specText\(n, "plane"\), bounds: specTextOr\(n, "bounds", "0 0 16 10"\), label: specText\(n, "label"\), children: children, depth: specDepth\(n, "depth"\) \}\),/);
  assert.match(page, /bounds: specTextOr\(n, "bounds", "0 0 16 16"\)/);
  assert.match(page, /"pickerItem": [^\n]*key: n\.item,/);
  assert.match(page, /"controlsLink": \(doc, n, children, ctx\) => formLink\(doc, \{ text: specText\(n, "text"\), url: specText\(n, "url"\) \}\),/);
  assert.match(page, /"controlsSegmented": \(doc, n, children, ctx\) => specRadios\(ctx, n, "choice", formSegmented\(doc, \{ label: specNow\(n, "label"\), options: specChoices\(n, "options"\), now: specChosen\(n, "now"\), disabled: specFlag\(n, "disabled"\), report: ctx\.report \}\)\),/);
  assert.match(page, /"controlsSelect": \(doc, n, children, ctx\) => specSelectBox\(n, "current", formSelect\(doc, \{ [^\n]*chevron: designIcon\("settings-down", "design"\), check: designIcon\("settings-check", "design"\), gap: parseFloat\(CHROME\["set-pop-gap"\]\), edge: parseFloat\(CHROME\["set-pop-edge"\]\), choose: \(value\) => ctx\.select\(n, value\), option: specOption\(n, "option"\) \}\)\),/);
  assert.doesNotMatch(page, /document\./, "a drawer draws into the document that it is given");
});

test("the page drawers read the props of a node with the readers of the page renderer", async () => {
  const readers = await import("../../packages/workbench/spec-surface.js");
  const used = new Set([...page.matchAll(/\b(spec[A-Z]\w*)\(/g)].map((match) => match[1]));
  for (const name of used) assert.equal(typeof readers[name], "function", name);
});

test("a stack and a countdown of the toasts are no spec kinds", () => {
  for (const name of ["toastStack", "toastBar"]) {
    assert.ok(!go.includes(`kinds[${JSON.stringify(name)}]`), name);
    assert.ok(!page.includes(`  ${JSON.stringify(name)}: `), name);
  }
});

// The drawers of gpuikit build the elements of the generated components, so their file is a component file of the set, which no page
// rule reads (docs/spec/hosts.md#gpuikit-component-set, F1987-37.27).
test("the gpuikit drawers are a component file of the set", () => {
  assert.equal(SPEC_KIND_FILES.gpuikit, "packages/workbench-gpuikit/src/components_spec_kinds.rs");
});

// A drawer of gpuikit is a SpecDrawer of the component file components_spec.rs, built by SpecDrawer::new, so no file exports an alias
// of a GPUI closure; the drawing half of the renderer is a home of the drawers (F1987-37.33).
test("the gpuikit drawers are built by SpecDrawer::new in their homes", () => {
  assert.ok(rust.includes(".into(), { Rc::new(") === false && rust.includes("SpecDrawer::new(move |n: &SpecDrawn,"), rust.slice(0, 2000));
  assert.ok(!rust.includes("as SpecDrawer"));
  assert.deepEqual(specDrawerFindings(REPOSITORY, { "packages/workbench-gpuikit/src/components_spec.rs": "pub struct SpecDrawer;\n" }), []);
});

test("a look key that the layout engine does not know stops the generator, and so does a gap that its component no longer holds", () => {
  const row = (look, modifiers = []) => ({ name: "probeRow", params: [], parts: { kind: "row" }, look, modifiers });
  assert.deepEqual(engineGaps(row({ gap: "u-2", background: "bg" })), []);
  assert.throws(() => engineGaps(row({ floats: "left" })), /^Error: probeRow: the look key floats is in no list of the layout engine/);
  assert.throws(() => engineGaps(row({}, [{ modifier: "on", look: { floats: "left" } }])), /the look key floats is in no list/);
  assert.deepEqual(engineGaps(row({ floats: "left" }), { probeRow: { floats: "a reason" } }), ["floats"]);
  assert.throws(() => engineGaps(row({}), { probeRow: { floats: "a reason" } }), /ENGINE_GAPS names floats, which its look no longer holds/);
  // A reveal that fades keeps its room; one that leaves takes none until it shows, which the engine does not read.
  assert.deepEqual(engineGaps(row({ reveal: { flags: ["open"] } })), []);
  assert.throws(() => engineGaps(row({ reveal: { flags: ["open"], leave: true } })), /the look key reveal is in no list/);
});
