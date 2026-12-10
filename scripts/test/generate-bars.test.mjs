// A bar of a row is composed in the spec (F1987-7.05, docs/spec/host-parity.md#components-from-one-spec): its slots in order, each a part
// of the family of the row with its element name, its texts of the values of the bar, its colors, its command and when it shows, so every
// workbench draws the status bar and the status line of the project home from docs/spec/components/status.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { coverage } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const STATUS = JSON.parse(read("docs/spec/components/status.json"));
const writer = (target, comment) => generator.TARGETS.find((entry) => entry.target === target && entry.comment === comment).write;

/** The components of status.json with the bars of statusBar replaced by bars. */
function withBars(bars) {
  return { components: STATUS.components.map((component) => (component.name === "statusBar" ? { ...component, bars } : component)) };
}

/** A bar of one value that shows it in a named text and presses a command. */
const sample = (slots, values = [{ name: "count", kind: "number" }]) => [{ name: "sampleBar", summary: "a sample bar", element: "core.sample", values, slots }];
const counted = { part: "statusText", name: "core.sample.count", text: "n {count}", color: "fg3" };

test("the reader takes the bars of a row and refuses a slot that no part draws or that shows no value of the bar", () => {
  const [bar] = generator.readSpec(withBars(sample([counted])), DECLARATION).filter((component) => component.name === "statusBar")[0].bars;
  assert.equal(bar.slots[0].of.name, "statusText", "a slot holds the component of its part");
  const refused = [
    [sample([{ ...counted, part: "statusNothing" }]), /draws statusNothing, which is no component/],
    [sample([{ ...counted, part: "statusDot" }]), /which is no text, button of a label or space|whose parameter state no slot fills/],
    [sample([{ ...counted, text: "n {other}" }]), /names other, which is no value of the bar/],
    [sample([{ ...counted, text: "n {count" }]), /a brace that names no value/],
    [sample([{ ...counted, color: "nothing" }]), /color color nothing is no theme token/],
    [sample([{ part: "statusText", text: "n {count}" }]), /needs the color color/],
    [sample([counted, { part: "statusButton", name: "core.sample.go", label: "go", color: "fg2" }]), /presses statusButton and needs a command/],
    [sample([{ ...counted, command: "core.sample" }]), /has the field command|command/],
    [sample([counted, { part: "statusSpacer", when: "count" }]), /shows when count, which is no text or flag|is a space/],
    [sample([counted], [{ name: "count", kind: "number" }, { name: "unused", kind: "flag" }]), /value unused is read by no slot/],
    [sample([{ ...counted, text: "{shown}" }], [{ name: "count", kind: "number" }, { name: "shown", kind: "flag" }]), /shows the flag shown/],
  ];
  for (const [bars, error] of refused) assert.throws(() => generator.readSpec(withBars(bars), DECLARATION), error, JSON.stringify(bars));
  assert.throws(() => generator.readSpec({ components: STATUS.components.map((component) => (component.name === "statusText"
    ? { ...component, bars: sample([counted]) } : component)) }, DECLARATION), /only a row of an element name has bars/);
});

/** The statusBar of the repository spec, its bars read. */
const statusBar = () => generator.repositorySpec().find((component) => component.name === "statusBar");

test("the status bar and the status line of the project home are bars of statusBar in status.json", () => {
  const bars = statusBar().bars ?? [];
  assert.deepEqual(bars.map((bar) => [bar.name, bar.element]), [["workStatusBar", "core.statusbar"], ["homeStatusBar", "core.home.status"]]);
  const [work, home] = bars;
  assert.deepEqual(work.slots.map((slot) => slot.name ?? slot.part), ["core.statusbar.home", "core.statusbar.project", "core.statusbar.cards",
    "core.statusbar.theme", "statusSpacer", "statusText"]);
  assert.deepEqual(home.slots.map((slot) => slot.name ?? slot.part), ["core.home.status.projects", "statusText", "core.home.status.open",
    "core.home.status.plugins", "core.home.status.back", "statusSpacer", "core.home.status.new"]);
  // The plugin counts show once the window has read them, and the button back while the window has a work screen to return to.
  assert.equal(home.slots[3].when, "pluginsRead");
  assert.equal(home.slots[4].when, "canReturn");
});

test("a bar of the page creates its slots once, binds the command of each button and writes the values on each draw", () => {
  const written = writer("page", "js")(statusBar());
  // The bar applies the look of its row to the root that the caller holds (F1987-36.08).
  assert.match(written, /export function createWorkStatusBar\(root, \{ values, bind \}\) \{\n {2}const doc = root\.ownerDocument;\n {2}statusBarApply\(root\);/);
  assert.ok(written.includes('    statusButtonElement(doc, { name: "core.statusbar.home", label: "홈" }),'), written);
  assert.ok(written.includes('  bind(slots[0], "core.home.show", {});'), written);
  assert.ok(written.includes("      slots[1].textContent = `${project}`;\n      slots[1].hidden = !project;"), written);
  assert.ok(written.includes("      slots[5].textContent = `${settingsKey} 설정`;\n      slots[5].hidden = !settingsKey;"), written);
  assert.ok(written.includes('    statusTextElement(doc, { text: "·" }),'), "a text of no value is written once");
  assert.ok(written.includes("      slots[4].hidden = !canReturn;"), written);
});

test("a bar of mygo draws the row of its element and the method of the part of each slot, a slot of a when inside its condition", () => {
  const written = writer("mygo", "go")(statusBar());
  assert.ok(written.includes("type workStatusBarValues struct {\n\tproject     string\n\tcards       int\n"), written);
  assert.ok(written.includes('func (s *Shell) workStatusBar(c *ui.Context, width, height, topLine float32, values workStatusBarValues) {\n\ts.statusBar(c, "core.statusbar", width, height, topLine, func() {'), written);
  assert.ok(written.includes('\t\ts.statusButton(c, "core.statusbar.home", "core.home.show", "홈", nil, s.palette.Fg2)'), written);
  assert.ok(written.includes('\t\ts.statusText(c, "core.statusbar.cards", "카드 "+strconv.Itoa(values.cards), s.palette.Fg3)'), written);
  assert.ok(written.includes('\t\tif values.settingsKey != "" {\n\t\t\ts.statusText(c, "", values.settingsKey+" 설정", s.palette.Fg3)\n\t\t}'), written);
  assert.ok(written.includes("\t\tif values.canReturn {\n\t\t\ts.statusButton("), written);
});

test("a bar of gpuikit returns the row of its element with the part of each slot in lines that rustfmt keeps", () => {
  const written = writer("gpuikit", "rust")(statusBar());
  assert.ok(written.includes("pub struct WorkStatusBarValues {\n    pub project: SharedString,\n    pub cards: usize,"), written);
  assert.ok(written.includes('    let mut bar = StatusBar::new(binder, "core.statusbar", size, top_line, look);'), written);
  assert.ok(written.includes([
    '    let label = "홈";',
    '    let part = StatusButton::new(binder, "core.statusbar.home", label, p.fg2, look);',
    '    let part = part.on_press(press("core.home.show"));',
    "    bar = bar.part(part);",
  ].join("\n")), written);
  assert.ok(written.includes([
    "    if values.plugins_read {",
    '        let text = format!("플러그인 {}/{}", values.enabled, values.installed);',
    "        let part = StatusText::new(text, p.fg3, look);",
    '        let part = part.named(binder, "core.home.status.plugins");',
    "        bar = bar.part(part);",
    "    }",
  ].join("\n")), written);
  assert.ok(written.includes("    bar = bar.part(StatusSpacer);"), written);
});

test("every workbench draws the status bar only in the generated block of statusBar", () => {
  const inventory = JSON.parse(read(generator.SPEC_DIR.replace("components", "component-inventory.json")));
  const [state] = coverage({ parts: inventory.parts.filter((part) => part.name === "statusBar") }, read);
  assert.deepEqual(state.hosts, { page: "spec", mygo: "spec", gpuikit: "spec", plugin: "none" }, JSON.stringify(state.hand));
  assert.doesNotMatch(read("packages/workbench/index.html"), /statusbar\.js/, "the page still composes the bar by hand");
  assert.match(read("packages/workbench-mygo/src/statusbar.go"), /s\.workStatusBar\(c, width, height, topLine, workStatusBarValues\{/);
  assert.match(read("packages/workbench-gpuikit/src/chrome.rs"), /work_status_bar\(/);
});
