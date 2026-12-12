import assert from "node:assert/strict";
import test from "node:test";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

import { auditDuplicateComponents, auditGenericFactories, auditGoFile, auditPageMarkup, auditRepository, auditRustFile, auditWebModule, goSources, gpuiCrates, readGo, readRust, rustSources, webModules } from "../check-components.mjs";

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

/** The findings of the lines of a mygo source, read by go/parser. */
const goAudit = (file, lines) => auditGoFile(file, readGo([{ file, text: lines.join("\n") }])[0]);
// The package clause and the import of the ui package, which the cases below put before their lines, so their lines start at line 5.
const GO_HEADER = ["package src", "", "import \"github.com/egoist/mygo/ui\"", ""];
/** The findings of the lines of a mygo draw source after GO_HEADER, at the lines of the case. */
const goCase = (file, lines) => goAudit(file, [...GO_HEADER, ...lines]).map((finding) => ({ ...finding, line: finding.line - GO_HEADER.length }));
/** The line, the place and the first words of each finding of a mygo source. */
const goFindings = (file, lines) => goAudit(file, lines).map(({ line, where, what }) => [line, where, what.split(" in ")[0]]);

test("a mygo ui item outside the page allowlist in a draw source is a finding, and a ui item in a component file is not read", () => {
  const lines = ["func (s *Shell) page(c *ui.Context) {", "\tui.Column(c).Children(func() {})", "}", "", "func color() {", "\t_ = ui.Hex(\"#000000\")", "}"];
  assert.deepEqual(goCase("packages/workbench-mygo/src/cards.go", lines), [
    { file: "packages/workbench-mygo/src/cards.go", line: 2, where: "page", what: "ui.Column is outside the page allowlist in page; a page names only the ui items that build, style, lay out or paint no element" },
    { file: "packages/workbench-mygo/src/cards.go", line: 6, where: "color", what: "ui.Hex is outside the page allowlist in color; a page names only the ui items that build, style, lay out or paint no element" },
  ]);
  assert.deepEqual(goCase("packages/workbench-mygo/src/components_cards.go", lines), []);
  assert.deepEqual(goSources(["cards.go", "components_cards.go", "components_settings.go", "cards_test.go"]), ["cards.go"]);
});

test("a mygo page that calls a ui primitive is a finding, and a page that calls the components Group, SideGroup and SideList is not", () => {
  const lines = ["func (s *Shell) buildA(b *settingsBuilder) error {", "\tb.Group(\"테마\", \"\", rows...)", "\trows, _ := s.SideList(b, list, sets, links)", "\tui.Column(c).Children(func() {})", "\treturn nil", "}"];
  assert.deepEqual(goCase("packages/workbench-mygo/src/settings_pages.go", lines).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [4, "ui.Column"],
  ]);
});

test("the mygo settings pages draw every object through components, with no ui primitive in a page (F1290-7-1)", () => {
  const root = new URL("../../", import.meta.url);
  const dir = "packages/workbench-mygo/src";
  const pages = readdirSync(new URL(`${dir}/`, root)).filter((file) => /^settings_.*\.go$/.test(file) && !file.endsWith("_test.go"));
  const sources = pages.map((file) => ({ file: `${dir}/${file}`, text: readFileSync(new URL(`${dir}/${file}`, root), "utf8") }));
  const findings = readGo(sources).flatMap((facts) => auditGoFile(facts.file, facts));
  assert.deepEqual(findings.map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

test("the project tab, the home screen and the hue of the mark draw through components, with no ui item of a page (F1987-40.27)", () => {
  const files = ["packages/workbench-mygo/src/chrome.go", "packages/workbench-mygo/src/home_page.go", "packages/workbench-mygo/src/hue_color.go"];
  const findings = auditRepository().findings.filter((finding) => files.includes(finding.file));
  assert.deepEqual(findings.map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

test("the chrome bar, the project home, the notice screens and the range change draw through components, with no ui item of a page (F1987-40.30)", () => {
  const files = ["packages/workbench-gpuikit/src/chrome.rs", "packages/workbench-gpuikit/src/home_page.rs", "packages/workbench-gpuikit/src/screens.rs", "packages/workbench-gpuikit/src/components.rs"];
  const findings = auditRepository().findings.filter((finding) => files.includes(finding.file));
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

test("the engine placement of spec nodes writes their rect, a look there is a finding, and no other module writes that geometry", () => {
  const place = ["export function specPlace(el, rect) {", "  el.style.position = \"absolute\"; el.style.left = `${rect.x}px`; el.style.top = `${rect.y}px`;",
    "  el.style.width = `${rect.w}px`; el.style.height = `${rect.h}px`;", "  el.style.background = \"red\";", "}"].join("\n");
  assert.deepEqual(auditWebModule("packages/workbench/spec-place.js", place).map(({ line, what }) => [line, what]), [
    [4, "writes the style background in specPlace outside its allowance and outside a component of the component set"],
  ]);
  assert.deepEqual(auditWebModule("packages/workbench/spec-surface.js", place).map(({ line }) => line), [2, 2, 2, 3, 3, 4]);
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

test("a mygo ScrollHorizontal, NativeView, ButtonBase or Spacer in a draw source builds an element and is a finding", () => {
  const lines = ["func (s *Shell) page(c *ui.Context) {", "\tui.ScrollHorizontal(c).Children(func() {})", "\tui.NativeView(c, 0, 0)", "\tui.ButtonBase(c).OnClick(func() {})", "\tui.Spacer(c).Size(1, 1)", "}"];
  assert.deepEqual(goCase("packages/workbench-mygo/src/cards.go", lines).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [2, "ui.ScrollHorizontal"],
    [3, "ui.NativeView"],
    [4, "ui.ButtonBase"],
    [5, "ui.Spacer"],
  ]);
});

test("a mygo page names the ui items that build, style, lay out or paint no element, and a color, a font, a text shape, an alignment, a motion, a cursor, a vector image and a layer are none of them", () => {
  const allowed = ["func (s *Shell) page(c *ui.Context, e ui.InputEvent, node *ui.ElementNode, held *ui.Handle, state *ui.ScrollState, image ui.ImageSource) ui.Element {",
    "\t_ = []any{ui.Rect{}, ui.Key(0), ui.KeyEnter, ui.KeyA, ui.Key0, ui.InputPointerDown, ui.InputKeyDown, ui.Modifiers(0), ui.Cmd, ui.Ctrl, ui.Alt, ui.Shift, ui.Super}",
    "\t_ = []any{ui.Role(0), ui.RoleButton, ui.RoleTab, ui.Actions(0), ui.ActionPress, ui.ActionSetValue}",
    "\t_, _ = ui.Drop[int](ui.Element{})",
    "\t_, _ = ui.DecodeImage(nil)",
    "\treturn ui.Element{}",
    "}"];
  assert.deepEqual(goCase("packages/workbench-mygo/src/cards.go", allowed), []);
  const refused = ["func (s *Shell) page(c *ui.Context) {",
    "\t_ = []any{ui.Color{}, ui.RGBA(0, 0, 0, 1), ui.Transparent, ui.Theme{}, ui.Font{}, ui.Span{}, ui.TextShape{}}",
    "\t_ = ui.ShapeText(\"a\", ui.Font{}, 0)",
    "\t_ = []any{ui.Center, ui.Start, ui.End, ui.Smooth, ui.Linear, ui.CursorPointer, ui.Path{}, ui.MustParseSVG(nil)}",
    "\tui.Overlay(c, func() {})",
    "}"];
  assert.deepEqual(goCase("packages/workbench-mygo/src/cards.go", refused).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [2, "ui.Color"], [2, "ui.RGBA"], [2, "ui.Transparent"], [2, "ui.Theme"], [2, "ui.Font"], [2, "ui.Span"], [2, "ui.TextShape"],
    [3, "ui.ShapeText"], [3, "ui.Font"],
    [4, "ui.Center"], [4, "ui.Start"], [4, "ui.End"], [4, "ui.Smooth"], [4, "ui.Linear"], [4, "ui.CursorPointer"], [4, "ui.Path"], [4, "ui.MustParseSVG"],
    [5, "ui.Overlay"],
  ]);
});

test("a mygo function or callback that takes a Painter paints in a draw source and is a finding, and in a component file is not", () => {
  const lines = ["func (s *Shell) drawRail(p *ui.Painter, stage ui.Rect) {", "\tp.Fill(stage, s.palette.Rail, 0)", "}",
    "func (s *Shell) page(c *ui.Context) {", "\tbox.Draw(func(p *ui.Painter, r ui.Rect) { p.Fill(r, s.palette.Rail, 0) })", "}"];
  assert.deepEqual(goCase("packages/workbench-mygo/src/shell_statuses.go", lines).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [1, "*ui.Painter"],
    [5, "*ui.Painter"],
  ]);
  assert.deepEqual(goCase("packages/workbench-mygo/src/components_plane.go", lines), []);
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

test("the gpuikit and mygo workbenches draw every element through a component of the component set (F2174-2)", () => {
  const { findings } = auditRepository();
  const native = ["packages/workbench-gpuikit/", "packages/workbench-mygo/"];
  assert.deepEqual(findings.filter(({ file }) => native.some((root) => file.startsWith(root))).map(({ file, line, what }) => `${file}:${line}: ${what}`), []);
});

test("a mygo component file, named components_<name>.go, draws its objects without a finding, and any other mygo file does not", () => {
  const draw = ["package src", "", "import \"github.com/egoist/mygo/ui\"", "", "func drawThing(c *ui.Context, paint func(*ui.Painter)) {", "\tui.Row(c).Children(func() {})", "}"];
  assert.deepEqual(goFindings("packages/workbench-mygo/src/components_debug.go", draw), []);
  assert.deepEqual(goFindings("packages/workbench-mygo/src/debug_screen.go", draw), [
    [5, "drawThing", "*ui.Painter paints"],
    [6, "drawThing", "ui.Row is outside the page allowlist"],
  ]);
});

test("a mygo draw source that imports the ui package under another name or as a dot import is a finding, and a comment or a literal is none", () => {
  assert.deepEqual(goFindings("packages/workbench-mygo/src/debug_screen.go", [
    "package src",
    "",
    "import (",
    "\tu \"github.com/egoist/mygo/ui\"",
    "\t. \"github.com/egoist/mygo/ui\"",
    ")",
    "",
    "// ui.Text(c) in a comment",
    "func draw(c *u.Context) string { u.Text(c); Text(c); return \"ui.Row(c)\" }",
  ]), [
    [4, "<file>", "imports github.com/egoist/mygo/ui as u"],
    [5, "<file>", "imports github.com/egoist/mygo/ui as ."],
  ]);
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

/** The line and the first words of each finding of a Rust source at path under src/, read by syn. */
const rustFindings = (path, lines, crates) => {
  const [facts] = readRust([{ file: `src/${path}`, text: lines.join("\n") }]);
  return auditRustFile(`src/${path}`, path, facts, crates).map(({ line, where, what }) => [line, where, what.split(" in ")[0]]);
};

test("a Rust page that names an item of gpui-kit outside the page allowlist is a finding, also through a group, an alias or a glob", () => {
  assert.deepEqual(rustFindings("home.rs", [
    "use gpui_kit::{App, Context, IntoElement, Render, Window};",
    "use gpui_kit::{base::Switch, component::button::Button};",
    "use gpui_kit::div as block;",
    "use gpui_kit::*;",
    "use gpui_kit::{Styled, ParentElement, StyledText, rgb};",
    "fn page() -> impl IntoElement { components::button(\"b\").bg(rgb(0x334455)).child(block()) }",
  ]), [
    [2, "<file>", "imports gpui_kit::base::Switch"],
    [2, "<file>", "imports gpui_kit::component::button::Button"],
    [3, "<file>", "imports gpui_kit::div"],
    [4, "<file>", "imports every item of gpui_kit"],
    [5, "<file>", "imports gpui_kit::Styled"],
    [5, "<file>", "imports gpui_kit::ParentElement"],
    [5, "<file>", "imports gpui_kit::StyledText"],
    [5, "<file>", "imports gpui_kit::rgb"],
  ]);
});

test("a Rust page names the items that build, style, lay out or paint no element, and AnyElement is not one of them", () => {
  assert.deepEqual(rustFindings("shortcuts.rs", [
    "use gpui_kit::{px, ClipboardItem, EntityId, KeyBinding, Keystroke, Modifiers, PathPromptOptions, ScrollHandle};",
    "use gpui_kit::AnyElement;",
    "fn gap() -> gpui_kit::Pixels { gpui_kit::px(4.) }",
  ]), [
    [2, "<file>", "imports gpui_kit::AnyElement"],
  ]);
});

test("a Rust page that gives a GPUI crate an alias is a finding, and so is each path through the alias", () => {
  assert.deepEqual(rustFindings("home.rs", [
    "use gpui_kit as gpui;",
    "extern crate gpui_kit as ui;",
    "fn page() { gpui::base::Switch::new(\"t\"); ui::div(); }",
  ]), [
    [1, "<file>", "names the GPUI crate gpui_kit as gpui"],
    [2, "<file>", "names the GPUI crate gpui_kit as a crate"],
    [3, "page", "names gpui::base"],
    [3, "page", "names ui::div"],
  ]);
});

test("a Rust page that names an element, a control or a paint method by its path is a finding, also over several lines", () => {
  assert.deepEqual(rustFindings("home.rs", [
    "impl<V: Into<Vec<u8>>> gpui_kit::Element for Slot<V> {}",
    "impl",
    "    gpui_kit::Element",
    "    for Grid {}",
    "fn draw(window: &mut gpui_kit::Window) {",
    "    gpui_kit::Window::paint_quad(window, quad);",
    "    window.paint_path(path, color);",
    "    gpui_base::Switch::new(\"t\");",
    "    gpui_component::button::Button::new(\"b\");",
    "}",
  ]), [
    [1, "Slot", "names gpui_kit::Element"],
    [3, "Grid", "names gpui_kit::Element"],
    [6, "draw", "paint_quad( lays out or paints by hand"],
    [7, "draw", "paint_path( lays out or paints by hand"],
    [8, "draw", "names gpui_base::Switch"],
    [9, "draw", "names gpui_component::button"],
  ]);
});

test("a Rust page that lays out, paints or shapes an element by hand is a finding, also in the tokens of a macro call", () => {
  assert.deepEqual(rustFindings("home.rs", [
    "fn draw(element: &mut Card, window: &mut Window, cx: &mut App) {",
    "    element.prepaint_at(origin, window, cx);",
    "    element.paint(window, cx);",
    "    window.with_absolute_element_offset(origin, |window| element.layout_as_root(size, window, cx));",
    "    let line = window.text_system().shape_line(text, size, &runs, None);",
    "    Card::request_layout(element, window, cx);",
    "    log!(\"{}\", element.prepaint_as_root(origin, size, window, cx));",
    "}",
  ]), [
    [2, "draw", "prepaint_at( lays out or paints by hand"],
    [3, "draw", "paint( lays out or paints by hand"],
    [4, "draw", "with_absolute_element_offset( lays out or paints by hand"],
    [4, "draw", "layout_as_root( lays out or paints by hand"],
    [5, "draw", "shape_line( lays out or paints by hand"],
    [6, "draw", "request_layout( lays out or paints by hand"],
    [7, "draw", "prepaint_as_root( lays out or paints by hand"],
  ]);
});

test("a Rust source that caches a view is a finding, a component file as well", () => {
  assert.deepEqual(rustFindings("home.rs", [
    "fn pane(view: AnyView) -> AnyView { view.cached(style) }",
    "fn list(entity: Entity<List>) -> AnyView { AnyView::cached(entity.into(), style) }",
  ]), [
    [1, "pane", "cached( caches a view"],
    [2, "list", "cached( caches a view"],
  ]);
  assert.deepEqual(rustFindings("components_cards.rs", ["pub fn card(view: AnyView) -> AnyView { view.cached(style) }"]), [
    [1, "card", "cached( caches a view"],
  ]);
});

test("a Rust page names no GPUI item in its comments, its literals, its own functions or its test module, and none is a finding", () => {
  assert.deepEqual(rustFindings("home.rs", [
    "use gpui_kit::{App, Window};",
    "use crate::components::*;",
    "pub fn surface(id: &str) -> Surface { layout::list(id); Self::list(id); project.divide(id) } // gpui_kit::div()",
    "/* gpui_kit::div() /* nested */ gpui_kit::canvas() */",
    "fn texts<'a>(name: &'a str) -> [&'a str; 4] { [\"gpui_kit::div()\", r#\"gpui_kit::svg() \"x\"\"#, b\"gpui_kit::img()\", name] }",
    "fn quote() -> char { '\"' }",
    "fn hint(card: Card) { card.paint_hint(); }",
    "#[cfg(test)]",
    "mod tests {",
    "    use gpui_kit::{div, Styled};",
    "    fn draws() { div().bg(gpui_kit::red()).cached(style); }",
    "}",
  ]), []);
});

test("a Rust component file draws with GPUI, and re-exporting an item of a GPUI crate from it is a finding", () => {
  assert.deepEqual(rustFindings("components_cards.rs", [
    "use gpui_kit as gpui;",
    "use gpui::{div, prelude::*, IntoElement, Styled};",
    "use gpui_kit::base::v_flex as column;",
    "pub use gpui_kit::base::{h_flex, StyledExt};",
    "pub use gpui::Styled as Look;",
    "pub(crate) use self::column;",
    "pub fn card() -> impl IntoElement { div().bg(gpui::red()) }",
  ]), [
    [4, "<file>", "re-exports gpui_kit::base::h_flex of a GPUI crate"],
    [4, "<file>", "re-exports gpui_kit::base::StyledExt of a GPUI crate"],
    [5, "<file>", "re-exports gpui::Styled of a GPUI crate"],
    [6, "<file>", "re-exports column of a GPUI crate"],
  ]);
});

test("a Rust component file that re-exports a GPUI crate or item through an extern crate, a type alias, a constant or a static is a finding", () => {
  assert.deepEqual(rustFindings("components_cards.rs", [
    "pub extern crate gpui_kit as kit;",
    "use gpui_kit::Div;",
    "pub type Block = gpui_kit::Div;",
    "pub type Column = Div;",
    "pub const GAP: gpui_kit::Pixels = gpui_kit::px(4.);",
    "pub static RED: gpui_kit::Hsla = gpui_kit::red();",
    "type Local = gpui_kit::Div;",
    "pub type Cards = Vec<Card>;",
    "pub fn block() -> Block { gpui_kit::div() }",
  ]), [
    [1, "<file>", "re-exports the GPUI crate gpui_kit"],
    [3, "Block", "re-exports gpui_kit::Div of a GPUI crate"],
    [4, "Column", "re-exports Div of a GPUI crate"],
    [5, "GAP", "re-exports gpui_kit::Pixels of a GPUI crate"],
    [5, "GAP", "re-exports gpui_kit::px of a GPUI crate"],
    [6, "RED", "re-exports gpui_kit::Hsla of a GPUI crate"],
    [6, "RED", "re-exports gpui_kit::red of a GPUI crate"],
  ]);
});

test("a Rust file named components outside src itself is a page, and the Rust sources are every .rs under src except the test files", () => {
  assert.deepEqual(rustFindings("layout/components_grid.rs", ["use gpui_kit::div;"]), [[1, "<file>", "imports gpui_kit::div"]]);
  assert.deepEqual(rustSources(["home.rs", "components.rs", "home_test.rs", "layout/grid.rs", "layout/grid_test.rs", "notes.md"]), ["home.rs", "components.rs", "layout/grid.rs"]);
});

test("a Rust source that syn refuses is an error that names the file", () => {
  assert.throws(() => readRust([{ file: "src/home.rs", text: "fn page( {" }]), /^Error: src\/home\.rs:1:\d+: /);
});

test("a dependency of the manifest renamed from a GPUI package is a GPUI crate under its new name", () => {
  const crates = gpuiCrates([
    "[dependencies]",
    "ui = { version = \"=0.12.0\", package = \"gpui-kit\", default-features = false }",
    "serde_json = \"1\"",
    "[target.'cfg(target_os = \"macos\")'.dependencies]",
    "widgets = { version = \"0.12.0\", package = \"gpui-component\" }",
  ].join("\n"));
  assert.deepEqual(rustFindings("home.rs", ["use ui::{Window, div};", "fn page() { widgets::button(); serde_json::json!(1); }"], crates), [
    [1, "<file>", "imports ui::div"],
    [2, "page", "names widgets::button"],
  ]);
});

test("the check reads each package of the implementations table with the reader of its language, and a missing package is a finding", () => {
  const root = mkdtempSync(join(tmpdir(), "check-components-"));
  const write = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  try {
    const table = (rows) => ["## Workbench implementations", "", "| Workbench | Packages | Language | Applications |", "| --- | --- | --- | --- |", ...rows, ""].join("\n");
    write("docs/spec/hosts.md", table(["| bench | `packages/bench` | Rust | `bench` |", "| absent | `packages/absent` | Rust | `absent` |"]));
    write("packages/bench/Cargo.toml", "[dependencies]\ngpui-kit = \"=0.12.0\"\n");
    write("packages/bench/src/bench.rs", "use gpui_kit::div;\n");
    write("packages/bench/src/components.rs", "use gpui_kit::div;\n");
    assert.deepEqual(auditRepository(root).findings.map(({ file, where, what }) => [file, where, what.split(" in ")[0]]), [
      ["packages/bench/src/bench.rs", "<file>", "imports gpui_kit::div"],
      ["docs/spec/hosts.md", "absent", "names the package packages/absent of the workbench absent, which does not exist"],
    ]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the web modules bar-tabs, group-cards and plane draw their objects through components, with no finding of the repository audit", () => {
  const findings = auditRepository().findings;
  for (const file of ["packages/workbench/bar-tabs.js", "packages/workbench/group-cards.js", "packages/workbench/plane.js"]) {
    assert.deepEqual(findings.filter((f) => f.file === file), [], file);
  }
});
