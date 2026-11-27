import assert from "node:assert/strict";
import test from "node:test";

import { auditMygoFile, auditRepository, auditWebModule, missingComponents, MYGO_COMPONENTS, mygoSources, webModules } from "../check-components.mjs";

test("a web settings function that creates an element is a finding at its line, named by its declaration", () => {
  const text = ["export function row() {", "  return element(\"div\", \"row\");", "}", "", "function page() {", "  // element(\"p\") in a comment", "  return element(\"p\");", "}"].join("\n");
  assert.deepEqual(auditWebModule("packages/workbench/settings-x.js", text), [
    { file: "packages/workbench/settings-x.js", line: 2, where: "row", what: "creates an element in row outside a component of the component set" },
    { file: "packages/workbench/settings-x.js", line: 7, where: "page", what: "creates an element in page outside a component of the component set" },
  ]);
});

test("a web settings module that sets innerHTML or calls createElement is a finding", () => {
  const text = "const box = document.createElement(\"div\");\nfunction html(node) {\n  node.innerHTML = \"<b></b>\";\n}";
  assert.deepEqual(auditWebModule("packages/workbench/settings-y.js", text).map(({ line, where }) => [line, where]), [[1, "box"], [3, "html"]]);
});

test("a mygo ui primitive outside a component is a finding, and inside a component is not", () => {
  const component = MYGO_COMPONENTS[0];
  const text = [`func (s *Shell) ${component}(c *ui.Context) {`, "\tui.Row(c).Children(func() {})", "}", "", "func (s *Shell) page(c *ui.Context) {", "\tui.Column(c).Children(func() {})", "}", "", "func color() {", "\t_ = ui.Hex(\"#000000\")", "}"].join("\n");
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/settings_x.go", text), [
    { file: "packages/workbench-mygo/src/settings_x.go", line: 6, where: "page", what: "ui.Column( draws an element in page outside a component of the component set" },
  ]);
});

test("a hand-drawn section or side list in a mygo page is a finding at its call", () => {
  const text = "func (s *Shell) buildA(b *settingsBuilder) error {\n\tb.group(\"테마\", \"\", rows...)\n\trows, _ := s.sideRows(b, list, sets, links)\n\treturn nil\n}";
  assert.deepEqual(auditMygoFile("packages/workbench-mygo/src/settings_pages.go", text).map(({ line, what }) => [line, what.split(" ")[0]]), [
    [2, "b.group"],
    [3, "s.sideRows"],
  ]);
});

test("a component name that no mygo source defines is reported", () => {
  assert.deepEqual(missingComponents(["func (s *Shell) drawSwitch(c *ui.Context) {}"]).includes("drawSwitch"), false);
  assert.deepEqual(missingComponents(["func other() {}"]).length, MYGO_COMPONENTS.length);
});

test("the module set reads every workbench module except the component modules, and every mygo source except the test files", () => {
  assert.deepEqual(webModules(["settings-ui.js", "settings-controls.js", "settings-components.js", "card.js", "notes.css"]), ["settings-ui.js", "card.js"]);
  assert.deepEqual(mygoSources(["settings_draw.go", "settings_draw_test.go", "card.go"]), ["settings_draw.go", "card.go"]);
});

test("every mygo component is defined by the settings draw source", () => {
  const { missing } = auditRepository();
  assert.deepEqual(missing, []);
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
