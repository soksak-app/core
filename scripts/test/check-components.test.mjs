import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync, readdirSync } from "node:fs";

import { auditDuplicateComponents, auditGenericFactories, auditMygoFile, auditPageMarkup, auditRepository, auditWebModule, mygoSources, webModules } from "../check-components.mjs";

test("a web module function that creates an element is a finding at its line, named by its declaration", () => {
  const text = ["export function row() {", "  return element(\"div\", \"row\");", "}", "", "function page() {", "  // element(\"p\") in a comment", "  return element(\"p\");", "}"].join("\n");
  assert.deepEqual(auditWebModule("packages/workbench/card.js", text), [
    { file: "packages/workbench/card.js", line: 2, where: "row", what: "creates an element in row outside a component of the component set" },
    { file: "packages/workbench/card.js", line: 7, where: "page", what: "creates an element in page outside a component of the component set" },
  ]);
});

test("a method call named element on an object draws nothing and is not a finding", () => {
  const text = "export const exposure = {\n  element: (name) => core.element(name, provide),\n};\nconst found = registry.element(name);\n";
  assert.deepEqual(auditWebModule("packages/workbench/exposure.js", text), []);
});

test("a template that only parses markup is not a drawn element, and its content is not a finding", () => {
  const text = "export function updateContent(root, html) {\n  const template = root.ownerDocument.createElement(\"template\");\n  template.innerHTML = html;\n  patchChildren(root, template.content);\n}\n";
  assert.deepEqual(auditWebModule("packages/workbench/overlay-content.js", text), []);
});

test("an innerHTML assignment to an element that is not a template is still a finding", () => {
  const text = "export function show(root, html) {\n  const holder = root.ownerDocument.createElement(\"div\");\n  holder.innerHTML = html;\n}\n";
  assert.deepEqual(auditWebModule("packages/workbench/overlay-content.js", text).map(({ line }) => line), [2, 3]);
});

test("a web module that sets innerHTML or calls createElement is a finding", () => {
  const text = "const box = document.createElement(\"div\");\nfunction html(node) {\n  node.innerHTML = \"<b></b>\";\n}";
  assert.deepEqual(auditWebModule("packages/workbench/card.js", text).map(({ line, where }) => [line, where]), [[1, "box"], [3, "html"]]);
});

test("a mygo ui primitive in a draw source is a finding, and a ui primitive in a component file is not read", () => {
  const text = ["func (s *Shell) page(c *ui.Context) {", "\tui.Column(c).Children(func() {})", "}", "", "func color() {", "\t_ = ui.Hex(\"#000000\")", "}"].join("\n");
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/cards.go", text), [
    { file: "packages/workbench-mygo/src/cards.go", line: 2, where: "page", what: "ui.Column( draws an element in page outside a component of the component set" },
  ]);
  assert.deepEqual(mygoSources(["cards.go", "components_cards.go", "components_settings.go", "cards_test.go"]), ["cards.go"]);
});

test("a mygo page that calls a ui primitive is a finding, and a page that calls the components Group, SideGroup and SideList is not", () => {
  const text = "func (s *Shell) buildA(b *settingsBuilder) error {\n\tb.Group(\"테마\", \"\", rows...)\n\trows, _ := s.SideList(b, list, sets, links)\n\tui.Column(c).Children(func() {})\n\treturn nil\n}";
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/settings_pages.go", text).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [4, "ui.Column("],
  ]);
});

test("the mygo settings pages draw every object through components, with no ui primitive in a page (F1290-7-1)", () => {
  const root = new URL("../../", import.meta.url);
  const dir = "packages/workbench-mygo/src";
  const pages = readdirSync(new URL(`${dir}/`, root)).filter((file) => /^settings_.*\.go$/.test(file));
  const findings = pages.flatMap((file) => auditMygoFile(`${dir}/${file}`, readFileSync(new URL(`${dir}/${file}`, root), "utf8")));
  assert.deepEqual(findings.map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

test("a style write outside the allowance of its module is a finding at its line, and a read of a style is not", () => {
  const text = ["export function place(el, dot) {", "  el.style.height = \"12px\";", "  el.style.setProperty(\"--project-color\", dot);", "  const high = el.style.getPropertyValue(\"--project-color\");", "  return high;", "}"].join("\n");
  assert.deepEqual(auditWebModule("packages/workbench/bar-tabs.js", text), [
    { file: "packages/workbench/bar-tabs.js", line: 2, where: "place", what: "writes the style height in place outside its allowance and outside a component of the component set" },
    { file: "packages/workbench/bar-tabs.js", line: 3, where: "place", what: "writes the style --project-color in place outside its allowance and outside a component of the component set" },
  ]);
});

test("an Object.assign of a style object is a style write of each key, and a key the allowance names is not a finding", () => {
  const text = "export function frame(el, r, look) {\n  Object.assign(el.style, { left: `${r.x}px`, background: look.body });\n}\n";
  assert.deepEqual(auditWebModule("packages/workbench/group-cards.js", text).map(({ line, what }) => [line, what]), [
    [2, "writes the style left in frame outside its allowance and outside a component of the component set"],
    [2, "writes the style background in frame outside its allowance and outside a component of the component set"],
  ]);
  assert.deepEqual(auditWebModule("packages/workbench/compositor.js", "export function seat(el, r) {\n  Object.assign(el.style, { left: `${r.x}px` });\n}\n"), []);
});

test("the layout modules write the geometry of the stored tree and their layout tokens without a finding", () => {
  const text = ["export function seat(el, side, rect) {", "  el.style.left = `${rect.x}px`; el.style.width = `${rect.w}px`;", "  el.style.setProperty(`--p${side[0]}`, \"1px\");", "  el.style.setProperty(`--plane-grid-${side}`, \"1px\");", "}"].join("\n");
  assert.deepEqual(auditWebModule("packages/workbench/plane.js", text), []);
});

test("a look written by a layout module is a finding, and a theme module may write a token it copies from the declarations", () => {
  const plane = ["export function mark(el) {", "  el.style.backgroundColor = \"red\";", "  el.style.setProperty(\"--text-zoom\", \"1\");", "}"].join("\n");
  assert.deepEqual(auditWebModule("packages/workbench/plane.js", plane).map(({ line, what }) => [line, what]), [
    [2, "writes the style backgroundColor in mark outside its allowance and outside a component of the component set"],
    [3, "writes the style --text-zoom in mark outside its allowance and outside a component of the component set"],
  ]);
  const theme = "export function apply(root, token, value) {\n  root.style.setProperty(token, value);\n}\n";
  assert.deepEqual(auditWebModule("packages/workbench/settings.js", theme), []);
});

test("a mygo ScrollHorizontal or NativeView in a draw source is a finding, and a ButtonBase or Spacer draws nothing visible and is not", () => {
  const text = ["func (s *Shell) page(c *ui.Context) {", "\tui.ScrollHorizontal(c).Children(func() {})", "\tui.NativeView(c, 0, 0)", "\tui.ButtonBase(c).OnClick(func() {})", "\tui.Spacer(c).Size(1, 1)", "}"].join("\n");
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/cards.go", text).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [2, "ui.ScrollHorizontal("],
    [3, "ui.NativeView("],
  ]);
});

test("a mygo function or callback that takes a Painter paints in a draw source and is a finding, and in a component file is not", () => {
  const text = ["func (s *Shell) drawRail(p *ui.Painter, stage ui.Rect) {", "\tp.Fill(stage, s.palette.Rail, 0)", "}",
    "func (s *Shell) page(c *ui.Context) {", "\tbox.Draw(func(p *ui.Painter, r ui.Rect) { p.Fill(r, s.palette.Rail, 0) })", "}"].join("\n");
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/shell_statuses.go", text).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [1, "*ui.Painter"],
    [5, "*ui.Painter"],
  ]);
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/components_plane.go", text), []);
});

test("an element of the body of the workbench page other than a script is a finding at its line, and a script is not", () => {
  const text = ["<!doctype html><html><head><title>t</title></head>", "<body data-screen=\"home\">", "<!-- a comment -->",
    "<div class=\"app-background\"></div>", "<header class=\"chrome-bar\"><div id=\"winDrag\"></div></header>", "<script src=\"./host.js\"></script>", "</body></html>"].join("\n");
  assert.deepEqual(auditPageMarkup("packages/workbench/index.html", text).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [4, "<div>"],
    [5, "<header>"],
  ]);
  assert.deepEqual(auditPageMarkup("packages/workbench/index.html", "<!doctype html><html><body><script src=\"./host.js\"></script></body></html>"), []);
});

test("the web modules read every workbench module except the component modules, and the mygo sources except the test and component files", () => {
  assert.deepEqual(webModules(["settings-ui.js", "components.js", "components-cards.js", "components-home.js", "components.css", "settings-controls.js", "settings-components.js", "card.js", "notes.css"]), ["settings-ui.js", "card.js"]);
});

test("every visible object of the workbench modules is drawn through a component of the set", () => {
  const { findings } = auditRepository();
  assert.deepEqual(findings.map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

test("the debug screen, the error screen, the debug view and their components draw every object through a component of the set", () => {
  const { findings } = auditRepository();
  const debugAndErrorFiles = ["packages/workbench-mygo/src/debug_screen.go", "packages/workbench-mygo/src/errors_screen.go", "packages/workbench/debug-ui.js",
    "packages/workbench-mygo/src/components_debug.go", "packages/workbench-mygo/src/components_errors.go", "packages/workbench/components-debug.js"];
  assert.deepEqual(findings.filter(({ file }) => debugAndErrorFiles.includes(file)).map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

test("a mygo component file, named components_<name>.go, draws its objects without a finding, and any other mygo file does not", () => {
  const draw = "func drawThing(c *ui.Context) {\n\tui.Row(c).Children(func() {})\n}";
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/components_debug.go", draw), []);
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/debug_screen.go", draw).map(({ line }) => line), [2]);
});

test("the notice center, the notice mark of a tab and the notice view draw every object through a component of the set", () => {
  const { findings } = auditRepository();
  const noticeFiles = ["packages/workbench-mygo/src/notice_center_draw.go", "packages/workbench-mygo/src/tab_notifications.go", "packages/workbench/notice-view.js"];
  assert.deepEqual(findings.filter(({ file }) => noticeFiles.includes(file)).map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

// A generic element factory is a function of a component module whose createElement takes a tag that is a parameter: the objects it
// draws are arbitrary, so no component names them. Its definition is a finding, and each call of it outside the component modules is one.
test("a generic element factory of a component module is a finding at its definition and at each call outside the component set", () => {
  const modules = [
    { file: "packages/workbench/components-notice.js", text: "export const el = (document, tag, className) => {\n  const node = document.createElement(tag);\n  node.className = className;\n  return node;\n};\n" },
    { file: "packages/workbench/notice-view.js", text: "import { el } from \"./components-notice.js\";\nexport const line = (document) => el(document, \"div\", \"line\");\n" },
  ];
  assert.deepEqual(auditGenericFactories(modules), [
    { file: "packages/workbench/components-notice.js", line: 1, where: "el", what: "generic element factory el creates an element whose tag is a parameter" },
    { file: "packages/workbench/notice-view.js", line: 2, where: "el", what: "calls the generic element factory el outside a component module" },
  ]);
});

test("a component whose tag is a literal is not a factory, and a private helper of a component module is not checked", () => {
  const modules = [
    { file: "packages/workbench/components-card.js", text: "export const badge = (document) => document.createElement(\"span\");\nconst cell = (document, tag) => document.createElement(tag);\n" },
    { file: "packages/workbench/card.js", text: "import { badge } from \"./components-card.js\";\nexport const b = (document) => badge(document);\n" },
  ];
  assert.deepEqual(auditGenericFactories(modules), []);
});

test("the web side list module composes components and creates no element itself (F1250-3-15)", () => {
  const root = new URL("../../", import.meta.url);
  const file = "packages/workbench/settings-sides.js";
  const findings = auditWebModule(file, readFileSync(new URL(file, root), "utf8"));
  assert.deepEqual(findings.map(({ file: where, line, what }) => `${where}:${line}: ${what}`), []);
});

// One object has one component: a second component module that exports a function of the same name is a finding (F1764).
test("two component modules that export the same component are a finding", () => {
  const modules = [
    { file: "packages/workbench/settings-components.js", text: "export function chip() {}\nexport function badge() {}\n" },
    { file: "packages/workbench/settings-controls.js", text: "function local() {}\nexport function chip() {}\n" },
    { file: "packages/workbench/settings-pages.js", text: "export function badge() {}\n" },
  ];
  assert.deepEqual(auditDuplicateComponents(modules), [
    { file: "packages/workbench/settings-controls.js", line: 2, where: "chip", what: "exports the component chip, which packages/workbench/settings-components.js exports too; one object has one component" },
  ]);
});

test("no two component modules of the repository export the same component", () => {
  assert.deepEqual(auditRepository().findings.filter((finding) => finding.what.startsWith("exports the component")), []);
});
