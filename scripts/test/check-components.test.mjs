import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync, readdirSync } from "node:fs";

import { auditMygoFile, auditRepository, auditWebModule, mygoSources, webModules } from "../check-components.mjs";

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
