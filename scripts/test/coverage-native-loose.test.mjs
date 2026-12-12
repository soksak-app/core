// A drawing call of a native workbench outside every generated block and outside every place of the inventory draws by hand, so the
// coverage counts it as the loose hand rules of the stylesheets are counted (F1987-70.08): the gpuikit and mygo workbenches drew colors,
// borders, radii, shadows and text sizes in helpers such as sidebar_edge_button and drawSettingsRow that no part of the inventory names, and
// the count of the parts drawn by hand missed them.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as coverageModule from "../component-coverage.mjs";

const RS = [
  "// generated:begin chip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block",
  "pub fn chip(look: &Look) -> Div {",
  "    div().bg(look.card)",
  "}",
  "// generated:end chip",
  "",
  "pub fn placed(look: &Look) -> Div {",
  "    div().rounded(look.r)",
  "}",
  "",
  "/// loose draws a line: .bg(x) in a comment is no call.",
  "pub fn loose(look: &Look) -> Div {",
  "    div().w(px(4.)).h_full().flex_none()",
  "        .text_size(look.size) // .border(x)",
  "}",
  "",
  "impl RenderOnce for Zone {",
  "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
  "        div().border_color(self.edge)",
  "    }",
  "}",
  "",
  "#[cfg(test)]",
  "mod tests {",
  "    fn fixture() -> Div {",
  "        div().bg(red())",
  "    }",
  "}",
].join("\n");

const GO = [
  "package x",
  "",
  "import (",
  "\t\"context\"",
  "",
  "\t\"github.com/egoist/mygo/ui\"",
  ")",
  "",
  "// generated:begin chip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block",
  "func (s *Shell) chip(c *ui.Context) {",
  "\tui.Text(c, \"\").TextColor(s.palette.Fg)",
  "}",
  "// generated:end chip",
  "",
  "func (s *Shell) drawRow(c *ui.Context) {",
  "\tui.Row(c).Gap(s.step(\"u-2\")).Padding(1, 2, 1, 2).Width(10)",
  "\tui.Text(c, \"\").FontSize(s.textBody()).TextColor(s.palette.Muted)",
  "\t_ = context.Background()",
  "}",
].join("\n");

// A file of mygo that does not import the ui package draws nothing: Radius of a scale rule is a number, not a setter.
const PLAIN_GO = ["package x", "", "func (r ScaleRules) steps() float64 {", "\treturn r.Radius(2, 4)", "}"].join("\n");

const FILES = {
  "packages/workbench-gpuikit/src/components_x.rs": RS,
  "packages/workbench-mygo/src/components_x.go": GO,
  "packages/workbench-mygo/src/scale_x.go": PLAIN_GO,
};

test("a drawing call of a native workbench outside the generated blocks and the places of the inventory is loose", () => {
  assert.equal(typeof coverageModule.looseNativeDrawing, "function", "component-coverage.mjs has no check of the loose native drawing");
  const inventory = { parts: [{ name: "placed", family: "controls", spec: null, page: [], mygo: [], gpuikit: [{ file: "packages/workbench-gpuikit/src/components_x.rs", symbol: "placed" }] }] };
  const found = coverageModule.looseNativeDrawing(inventory, (path) => FILES[path], Object.keys(FILES));
  assert.deepEqual(found.map(({ file, line, fn, call }) => `${file}:${line} ${fn} ${call}`), [
    "packages/workbench-gpuikit/src/components_x.rs:14 loose text_size",
    "packages/workbench-gpuikit/src/components_x.rs:19 Zone::render border_color",
    "packages/workbench-mygo/src/components_x.go:17 drawRow FontSize",
    "packages/workbench-mygo/src/components_x.go:17 drawRow TextColor",
  ]);
});

test("the setters of a place of a measured layout are no drawing (F1987-25.30)", () => {
  const found = coverageModule.looseNativeDrawing({ parts: [] }, (path) => FILES[path], ["packages/workbench-mygo/src/components_x.go"]);
  assert.ok(found.every(({ call }) => !["Gap", "Padding", "Width"].includes(call)), found.map(({ call }) => call).join());
});

test("component-coverage counts the loose native drawing in a line of its own and exits by it", () => {
  const script = fileURLToPath(new URL("../component-coverage.mjs", import.meta.url));
  const run = spawnSync(process.execPath, [script], { encoding: "utf8" });
  const counted = /^(\d+) loose native drawing calls$/m.exec(run.stdout);
  assert.ok(counted !== null, run.stdout.slice(-400));
  assert.equal(Number(counted[1]), coverageModule.looseNativeDrawing().length);
  if (Number(counted[1]) > 0) assert.notEqual(run.status, 0);
});

// The gpuikit families of the sidebar, the notice and the stage draw only through their generated blocks (F1987-70.09): the hand helpers
// notice_progress, status_text, sidebar_edge_button and DropZone drew what no caller shows or what a generated part draws, and the window
// sidebar frame CardSurface drew the frame that sidebarWindow of the spec draws.
test("the gpuikit sidebar, notice and stage files draw no loose native drawing (F1987-70.09)", () => {
  const files = ["components_sidebar.rs", "components_notice.rs", "components_tabs.rs"].map((name) => `packages/workbench-gpuikit/src/${name}`);
  const found = coverageModule.looseNativeDrawing().filter(({ file }) => files.includes(file));
  assert.deepEqual(found.map(({ file, line, fn, call }) => `${file}:${line} ${fn} ${call}`), []);
});

// The shared components of gpuikit draw only through generated blocks (F1987-70.10): the tooltip drew the frame of the popover of the design
// by hand in Tooltip::render, and the icon primitive set its own color in Icon::render.
test("the shared components of gpuikit draw no loose native drawing (F1987-70.10)", () => {
  const found = coverageModule.looseNativeDrawing().filter(({ file }) => file === "packages/workbench-gpuikit/src/components.rs");
  assert.deepEqual(found.map(({ file, line, fn, call }) => `${file}:${line} ${fn} ${call}`), []);
});

// The work placeholder and the empty state of an empty card draw their lines through generated blocks (F1987-70.13): placeholder and
// empty_state of gpuikit sized and colored the reason line and the empty line by hand, which the text parts workPlaceholderLine and
// workEmptyLine of the spec draw on the page, in mygo and in gpuikit.
test("the gpuikit work file draws no loose native drawing (F1987-70.13)", () => {
  const found = coverageModule.looseNativeDrawing().filter(({ file }) => file === "packages/workbench-gpuikit/src/components_work.rs");
  assert.deepEqual(found.map(({ file, line, fn, call }) => `${file}:${line} ${fn} ${call}`), []);
});

test("mygo settings plugin operation uses its generated shared component", () => {
  const found = coverageModule.looseNativeDrawing().filter(({ file, fn }) => file === "packages/workbench-mygo/src/components_settings.go" && fn === "drawPluginLead");
  assert.deepEqual(found, []);
});

test("mygo miscellaneous set rows use their generated shared card", () => {
  const found = coverageModule.looseNativeDrawing().filter(({ file, fn }) => file === "packages/workbench-mygo/src/components_settings.go" && fn === "drawBareRows");
  assert.deepEqual(found, []);
});

test("mygo workbench has no loose native drawing calls", () => {
  const found = coverageModule.looseNativeDrawing().filter(({ file }) => file.startsWith("packages/workbench-mygo/src/"));
  assert.deepEqual(found.map(({ file, fn, call }) => `${file} ${fn} ${call}`), [
    "packages/workbench-mygo/src/components.go surfaceStateText FontSize",
    "packages/workbench-mygo/src/components.go surfaceStateText TextColor",
    "packages/workbench-mygo/src/components.go drawCutText FontSize",
    "packages/workbench-mygo/src/components.go drawCutText TextColor",
    "packages/workbench-mygo/src/components.go drawCutText FontSize",
    "packages/workbench-mygo/src/components.go drawCutText TextColor",
    "packages/workbench-mygo/src/components_work.go drawEmptyState FontSize",
    "packages/workbench-mygo/src/components_work.go drawEmptyState TextColor",
    "packages/workbench-mygo/src/components_work.go drawPlaceholder FontSize",
    "packages/workbench-mygo/src/components_work.go drawPlaceholder TextColor",
  ]);
});

// The about line of a plugin row draws through controlsCaption of the spec, as the page (plugCaption) and mygo (controlCaption) draw it
// (F1987-70.14): special_line of gpuikit sized and colored the line by hand, so no file of gpuikit is left with loose drawing.
test("the gpuikit workbench draws no loose native drawing (F1987-70.14)", () => {
  const found = coverageModule.looseNativeDrawing().filter(({ file }) => file.startsWith("packages/workbench-gpuikit/src/"));
  assert.deepEqual(found.map(({ file, line, fn, call }) => `${file}:${line} ${fn} ${call}`), []);
});
