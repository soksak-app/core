// The parts of the settings tab that docs/spec/components/settings.json draws in the mygo and the gpuikit workbench: each is the
// generated block of its component in mygo components_settings.go and gpuikit components_settings.rs, and each host draws it through
// that block (docs/spec/settings.md); packages/workbench/test/settings-spec-parts.test.mjs checks the page. These tests read the files of
// the repository and start nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
const GO = read("packages/workbench-mygo/src/components_settings.go");
const RUST = read("packages/workbench-gpuikit/src/components_settings.rs");

/** The generated block name of text, or "" when text has none. */
function blockOf(text, name) {
  const start = text.indexOf(`generated:begin ${name} `);
  // The end of the block follows its begin, and a longer name that starts with name ends another block.
  const end = start < 0 ? -1 : text.slice(start).search(new RegExp(`generated:end ${name}\\b`));
  return start < 0 || end < 0 ? "" : text.slice(start, start + end);
}

/** The text outside every generated block of text. */
const handOf = (text) => text.replace(/generated:begin (\w+) [\s\S]*?generated:end \1/g, "");

/** Asserts that name has its generated block in mygo and in gpuikit. */
function hosts(name) {
  for (const [host, text] of [["mygo", GO], ["gpuikit", RUST]]) assert.notEqual(blockOf(text, name), "", `${host} has no block ${name}`);
}

test("the meta line of a plugin row is the paragraph settingsPluginMeta in mygo and gpuikit", () => {
  hosts("settingsPluginMeta");
  assert.match(handOf(GO), /s\.settingsPluginMeta\(c, row\.description\)/);
  assert.match(handOf(RUST), /SettingsPluginMeta::new\(meta, look\.unframed\(\)\)/);
});

test("the list of plugin rows is the column settingsPluginList in mygo and gpuikit", () => {
  hosts("settingsPluginList");
  assert.match(handOf(GO), /s\.settingsPluginList\(c, draw\)/);
  assert.match(handOf(RUST), /SettingsPluginList::new\(look\.unframed\(\)\)/);
});

// The rule line between two plugin rows is the look between of the list (F1987-50.03): the page writes .set-plugin-list>*+*, mygo its
// Dividers and gpuikit the top line of each cell after the first, so no row draws a line of its own and no hand rule draws it.
test("the list of plugin rows draws the rule line between two of its rows in every host", () => {
  const settings = JSON.parse(read("docs/spec/components/settings.json"));
  assert.equal(settings.components.find((each) => each.name === "settingsPluginList").look.between, "rule");
  assert.match(read("packages/workbench/settings.css"), /\.set-plugin-list>\*\+\*\{border-top:var\(--bw\) solid var\(--rule\)\}/);
  assert.ok(!read("packages/workbench/settings.css").includes(".set-plugin-row:not(:first-child)"), "a hand rule draws the line of a plugin row");
  assert.match(blockOf(GO, "settingsPluginList"), /\.Dividers\(s\.palette\.BorderWidth, s\.palette\.Rule\)/);
  assert.match(blockOf(RUST, "settingsPluginList"), /\.when\(at > 0, \|cell\| cell\.border_t\(p\.bw\)\.border_color\(p\.rule\)\)/);
  assert.doesNotMatch(handOf(RUST), /fn plugin_row_lines\([^)]*rule: bool/);
});

test("the list of account rows is the column settingsAccountList in gpuikit", () => {
  hosts("settingsAccountList");
  assert.match(handOf(RUST), /SettingsAccountList::new\(look\.unframed\(\)\)/);
});

test("the actions of a plugin row are the line settingsPluginActions in mygo and gpuikit, set-control-w wide", () => {
  hosts("settingsPluginActions");
  assert.match(handOf(GO), /s\.settingsPluginActions\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsPluginActions::new\(look\.unframed\(\)\)/);
});

test("the sets of a page stand in the column settingsSetList, and the button New set in its line settingsSetNew", () => {
  hosts("settingsSetList");
  hosts("settingsSetNew");
  assert.match(handOf(GO), /s\.settingsSetList\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsSetNew\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsSetList::new\(look\.unframed\(\)\)/);
  assert.match(handOf(RUST), /SettingsSetNew::new\(look\.unframed\(\)\)\.child\(/);
});

test("the row 필요 of a plugin page before installation is the line settingsPluginNeeds of settingsPluginNeed in mygo and gpuikit", () => {
  hosts("settingsPluginNeeds");
  hosts("settingsPluginNeed");
  hosts("settingsPluginNeedName");
  assert.match(handOf(GO), /s\.settingsPluginNeeds\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsPluginNeed\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsPluginNeedName\(c, /);
  assert.ok(!/requiredName/.test(handOf(GO)), "mygo keeps the caption kind requiredName");
  assert.ok(!/fn plugin_needs\(|fn plugin_need\(/.test(handOf(RUST)), "gpuikit keeps plugin_needs or plugin_need");
  const view = read("packages/workbench-gpuikit/src/settings_tab_view.rs");
  assert.match(view, /SettingsPluginNeeds::new\(look\.parts\)/);
  assert.match(view, /SettingsPluginNeed::new\(look\.parts\)/);
  assert.match(view, /SettingsPluginNeedName::new\(/);
});

test("the removal control of a plugin page is the line settingsPluginRemoval in mygo and gpuikit", () => {
  hosts("settingsPluginRemoval");
  assert.match(handOf(GO), /s\.settingsPluginRemoval\(c, func\(\) \{/);
  const view = read("packages/workbench-gpuikit/src/settings_tab_view.rs");
  assert.match(view, /SettingsPluginRemoval::new\(look\.parts\)/);
  for (const name of ["core.settings-tab.delete", "core.settings-tab.confirm-no", "core.settings-tab.confirm-yes"]) {
    assert.ok(view.includes(`"${name}"`), `gpuikit draws no ${name} of a plugin`);
  }
});

test("the account rows of a plugin stand in the column settingsAccountList in mygo too", () => {
  assert.match(handOf(GO), /s\.settingsAccountList\(c, func\(\) \{/);
  assert.match(read("packages/workbench-mygo/src/settings_tab_view.go"), /\trows\[at\]\.account = true\n/);
});

test("the foot of the tab is settingsFoot of its line, its ok mark and its text in mygo and gpuikit", () => {
  for (const name of ["settingsFoot", "settingsFootLine", "settingsFootOk", "settingsFootSaved"]) hosts(name);
  assert.match(handOf(GO), /s\.settingsFoot\(c\.Key\(settingsFootRow\{\}\), func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsFootOk\(c, "badge-ok"\)/);
  assert.match(handOf(RUST), /SettingsFoot::new\(look\)/);
  assert.match(handOf(RUST), /SettingsFootOk::new\("badge-ok", look\)/);
});

test("the toolbar of Installed is settingsPluginTool of the search place and the free room in mygo and gpuikit", () => {
  for (const name of ["settingsPluginTool", "settingsToolSearch", "settingsToolFill"]) hosts(name);
  assert.match(handOf(GO), /s\.settingsPluginTool\(c, func\(\) \{/);
  assert.match(handOf(GO), /settingsToolFill\(c\)/);
  assert.match(handOf(RUST), /SettingsPluginTool::new\(parts\)/);
  assert.match(handOf(RUST), /\.part\(SettingsToolFill\)/);
  assert.ok(!/\.mb\(d\.length\("u-6"\)\)/.test(handOf(RUST)), "gpuikit keeps the margin under the toolbar");
});

test("the card that opens Browse is settingsBrowseCard around its dashed box settingsBrowseBox in mygo and gpuikit", () => {
  for (const name of ["settingsBrowseCard", "settingsBrowseBox", "settingsBrowseText", "settingsBrowseTitle"]) hosts(name);
  assert.match(handOf(GO), /s\.settingsBrowseCard\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsBrowseCard::new\(parts\)/);
  assert.ok(!/\.mt\(d\.length\("set-browse-card-mt"\)\)/.test(handOf(RUST)), "gpuikit keeps the margin above the browse card");
  assert.ok(!/Margin\(pane\.browseTop/.test(handOf(GO)), "mygo keeps the margin above the browse card");
});

test("the sections of a plugin page are the chips of settingsPluginSections in mygo and gpuikit", () => {
  hosts("settingsPluginSections");
  assert.match(handOf(GO), /s\.settingsPluginSections\(c, func\(\) \{/);
  assert.match(read("packages/workbench-mygo/src/settings_plugin_pages.go"), /settingsRow\{controls: chips, sections: true\}/);
  assert.match(handOf(RUST), /SettingsPluginSections::new\(look\.unframed\(\)\)/);
});

test("the row 필요 of an installed plugin warns with settingsPluginWarn, the warn mark and text, in mygo and gpuikit", () => {
  for (const name of ["settingsPluginWarn", "settingsPluginWarnMark", "settingsPluginWarnText"]) hosts(name);
  assert.match(handOf(GO), /s\.settingsPluginWarnMark\(c, "badge-warn"\)/);
  assert.match(read("packages/workbench-mygo/src/settings_plugin_pages.go"), /settingsRow\{name: "필요", pluginWarn: true,/);
  assert.match(handOf(RUST), /SettingsPluginWarnMark::new\("badge-warn", look\)/);
  assert.match(read("packages/workbench-gpuikit/src/settings_tab_view.rs"), /warn_row\(\n\s+look,\n\s+"필요",/);
});

test("the group name above a row of a search result is settingsSearchCrumb in mygo and gpuikit, and mygo groups the result by page", () => {
  hosts("settingsSearchCrumb");
  assert.match(handOf(GO), /s\.settingsSearchCrumb\(c, crumb\)/);
  const search = read("packages/workbench-mygo/src/settings_search.go");
  assert.match(search, /b\.group\(rows\.pageName\(page\), "", grouped\.\.\.\)/);
  assert.match(search, /row\.crumb = rows\.pageName\(page\) \+ " · " \+ name/);
  assert.match(handOf(RUST), /SettingsSearchCrumb::new\(shown\(group\), pane\.parts\)/);
});

test("the side of the page head is settingsHeadScope in mygo and gpuikit", () => {
  hosts("settingsHeadScope");
  assert.match(handOf(GO), /s\.settingsHeadScope\(c, func\(\) \{/);
  assert.match(handOf(RUST), /SettingsHeadScope::new\(pane\.parts\)/);
});

test("the head of Browse is settingsBrowseHead with its lines and cells in mygo and gpuikit", () => {
  for (const name of ["Head", "Top", "Search", "Sort", "Sub", "Count"]) {
    hosts(`settingsBrowse${name}`);
    assert.match(handOf(GO), new RegExp(`s\\.settingsBrowse${name}\\(c, func\\(\\) \\{`));
    assert.match(handOf(RUST), new RegExp(`SettingsBrowse${name}::new\\(look\\.unframed\\(\\)\\)`));
  }
  assert.match(read("packages/workbench-mygo/src/settings_plugin_pages.go"), /browseHead: true/);
});

test("the folder caption of the project scope is the caption settingsHeadFolder in mygo and gpuikit, and its path breaks by the spec", () => {
  hosts("settingsHeadFolder");
  assert.match(handOf(GO), /s\.settingsHeadFolder\(c, "core\.settings-tab\.folder", model\.folder\)/);
  assert.doesNotMatch(GO, /drawSettingsFolder/);
  assert.match(handOf(RUST), /SettingsHeadFolder::new\(binder, "core\.settings-tab\.folder", folder, pane\.parts\)/);
  assert.doesNotMatch(handOf(RUST), /test_text\(folder\.clone\(\)\)/);
  const spec = JSON.parse(read("docs/spec/components/settings.json")).components.find((component) => component.name === "settingsHeadFolder");
  assert.equal(spec?.look?.breaks, "path");
  assert.equal(spec?.element, "name");
});

test("the count at the end of a menu item is settingsMenuCount in mygo and gpuikit, in one line at the help size", () => {
  hosts("settingsMenuCount");
  assert.match(handOf(GO), /s\.settingsMenuCount\(c, control\.Badge\)/);
  assert.doesNotMatch(handOf(GO), /ui\.Text\(c, control\.Badge\)/);
  assert.match(handOf(RUST), /SettingsMenuCount::new\(count, pane\.parts\)/);
  assert.doesNotMatch(handOf(RUST), /\.child\(count\.clone\(\)\)/);
  const spec = JSON.parse(read("docs/spec/components/settings.json")).components.find((component) => component.name === "settingsMenuCount");
  assert.deepEqual(spec?.look, { size: "set-text-help", wrap: "none", color: "muted" });
});

test("the chips of Browse are the radios settingsBrowseCategory in mygo and gpuikit", () => {
  hosts("settingsBrowseCategory");
  assert.match(handOf(GO), /s\.settingsBrowseCategory\(c, /);
  assert.ok(!/func \(s \*Shell\) (drawChips|chipButton)\(/.test(handOf(GO)), "mygo keeps a hand chip row");
  assert.match(handOf(RUST), /SettingsBrowseCategory::new\(/);
  assert.ok(!/fn browse_category\(/.test(handOf(RUST)), "gpuikit keeps a hand chip row");
});

test("the side list of a sidebar group is the list settingsSideList in mygo and gpuikit, named by its label, with no border", () => {
  hosts("settingsSideList");
  assert.match(handOf(GO), /s\.settingsSideList\(c, /);
  assert.match(handOf(RUST), /SettingsSideList::new\(/);
  assert.ok(!/Border\(s\.palette\.BorderWidth, s\.palette\.Line2\)\.Role\(ui\.RoleList\)/.test(blockOf(GO, "settingsSideList")), "the side list draws no line2 border");
  assert.ok(!blockOf(GO, "settingsSideList").includes("Border("), "the side list of mygo draws no border");
  // The rule line between two rows is the line of controlsBox between (cell.border_t at > 0), no border of the list.
  const own = blockOf(RUST, "settingsSideList").split("\n").filter((line) => !line.includes(".when(at > 0, |cell| cell.border_t(p.bw)")).join("\n");
  assert.ok(!/\.border|border_/.test(own), "the side list of gpuikit draws no border");
  assert.match(blockOf(GO, "settingsSideList"), /\.Role\(ui\.RoleList\)\.Label\(label\)/);
  assert.match(blockOf(RUST, "settingsSideList"), /accessible\(.*"list", self\.label\.clone\(\)\)/s);
});

test("the rows of a box are settingsRowPad around settingsRow or settingsRowWide, and the tab is settingsTab, in mygo and gpuikit", () => {
  for (const name of ["settingsRowPad", "settingsRow", "settingsRowLead", "settingsRowWide", "settingsTab"]) hosts(name);
  assert.match(handOf(GO), /s\.settingsRowPad\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsRow\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsRowWide\(c, func\(\) \{/);
  assert.match(handOf(GO), /s\.settingsTab\(c\.Key\(Exposed\{Name: "core\.settings-tab"\}\), func\(\) \{/);
  assert.match(handOf(RUST), /SettingsRowPad::new\(/);
  assert.match(handOf(RUST), /SettingsRow::new\(/);
  assert.match(handOf(RUST), /SettingsRowWide::new\(/);
  assert.match(handOf(RUST), /SettingsTab::new\(/);
  // The functions that are left place the generated parts and draw no box of their own.
  assert.match(handOf(GO), /func \(s \*Shell\) drawWideRow\([^\n]*\n\ts\.settingsRowWide\(/);
  assert.match(handOf(RUST), /pub fn settings_tab\([^)]*\) -> impl IntoElement \{\n\s+SettingsTab::new\(/);
});

test("settingsRow, settingsRowControl and settingsTab are drawn from the spec in every host", async () => {
  const { coverage } = await import("../component-coverage.mjs");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const states = coverage(inventory, read);
  for (const name of ["settingsRow", "settingsRowControl", "settingsTab"]) {
    const state = states.find((each) => each.name === name);
    assert.ok(state, name);
    for (const host of ["page", "mygo", "gpuikit", "plugin"]) assert.notEqual(state.hosts[host], "hand", `${name} ${host}`);
    assert.ok(state.fromSpec, name);
  }
});

// The scope marks of a row, the scopeChips of the design, are placements of the controls of the component set, which draw them in every
// host (F1987-31.22, docs/spec/settings.md#scope-of-a-control): the project value badge of a setting that the project overrides and the
// global-only badge of a global setting are placements of controlsBadge, the reset control of an override is a placement of controlsButton
// and the applied chip `<project>: <value>` is a placement of controlsAppliedMark. Each host picks the label, the tone and the command
// from its model, which draws nothing, so the inventory names no such caller: it named the composing functions as places, so the part
// counted as drawn by hand.
test("the scope marks of a row are placements of the controls of the spec, drawn from it in every host", async () => {
  const { coverage } = await import("../component-coverage.mjs");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const placements = [["settingsRowScopeBadge", "controlsBadge"], ["settingsRowReset", "controlsButton"], ["settingsRowAppliedMark", "controlsAppliedMark"]];
  for (const [name, spec] of placements) {
    const part = inventory.parts.find((each) => each.name === name);
    assert.ok(part, `the inventory names the part ${name}`);
    assert.equal(part.spec, spec, name);
    for (const host of ["page", "mygo", "gpuikit"]) assert.deepEqual(part[host], [], `${name} names a place of ${host}`);
  }
  assert.equal(inventory.parts.some((each) => each.name === "settingsRowScopeMarks"), false, "the inventory keeps settingsRowScopeMarks");
  for (const state of coverage(inventory, read)) {
    if (placements.some(([name]) => name === state.name)) assert.ok(state.fromSpec, state.name);
  }
  // The definition name of text, from its head to the brace that closes it.
  const body = (text, head) => text.slice(text.indexOf(head)).split("\n}\n")[0];
  // The page picks the marks in scopeMarks and gives them to the generated controls; no rule of a mark is written by hand.
  const controls = read("packages/workbench/settings-controls.js");
  const components = read("packages/workbench/settings-components.js");
  const marks = body(controls, "export function scopeMarks(");
  assert.match(marks, /badge\(\{ text: "전역 전용" \}\)/);
  assert.match(marks, /tone: "acc", expose: "core\.settings-tab\.override"/);
  assert.match(marks, /resetButton\(key, label\)/);
  assert.match(marks, /appliedChip\(/);
  assert.doesNotMatch(marks, /createElement|className|\.style\b/);
  assert.match(body(components, "export function badge("), /formBadge\(document,/);
  assert.match(body(components, "export function appliedChip("), /controlsAppliedMarkElement\(document,/);
  assert.match(body(components, "export function button("), /controlsButtonElement\(document,/);
  assert.match(body(controls, "export function resetButton("), /iconButton\(/);
  assert.match(body(controls, "export function iconButton("), /componentButton\(/);
  assert.doesNotMatch(handOf(read("packages/workbench/settings.css")), /\.set-applied|\.set-badge|\.set-reset/);
  // mygo adds the marks to the model of the row as controls, which drawControl draws through the generated controls.
  const view = read("packages/workbench-mygo/src/settings_tab_view.go");
  const override = body(view, "func (s *Shell) overrideControls(");
  assert.match(override, /Name: "core\.settings-tab\.override"/);
  assert.match(override, /Name: "core\.settings-tab\.applied"/);
  assert.match(override, /b\.resetButton\(key, /);
  assert.doesNotMatch(override, /\bui\.[A-Z]/);
  assert.match(body(view, "func (b *settingsBuilder) resetButton("), /iconControl\(/);
  const drawn = body(handOf(GO), "func (s *Shell) drawControl(");
  assert.match(drawn, /s\.controlsAppliedMark\(/);
  assert.match(drawn, /s\.controlsBadge\(/);
  assert.match(drawn, /s\.settingsButton\(/);
  // gpuikit picks the marks in scope_marks and scope_mark gives each to the generated control.
  const scope = body(read("packages/workbench-gpuikit/src/components_settings.rs"), "pub fn scope_mark(");
  assert.match(scope, /controls::Badge::new\(/);
  assert.match(scope, /controls::ControlsButton::new\(/);
  assert.match(scope, /controls::ControlsAppliedMark::new\(/);
  assert.doesNotMatch(scope, /div\(\)|\.flex\(\)|\.gap\(/);
});

// One width decides both the layout of a settings row and its padding, the width of the box, as the container query of the design
// .c-card does (F1987-31.15, docs/spec/settings.md#rows). Each host measures the box that a part fills: the page asks the container of
// its holder, mygo and gpuikit the box of the part. A holder that changed its padding at a breakpoint left the row inside it a width
// smaller by that padding, so in a 490px box the row went narrow while the padding stayed wide. The row carries its padding, and a sub
// row starts set-row-sub-pad inside the box at every width, 36 as the design .c-row.sub (F1987-31.16).
test("in a box 490px wide a settings row takes its layout and its padding from the same range", async () => {
  const { scaleOf } = await import("../../packages/workbench/scale.js");
  const declared = JSON.parse(read("packages/workbench/workbench.json"));
  const scale = scaleOf({ size: 13, radius: 10 });
  const tokens = Object.assign({}, ...Object.values(declared).filter((value) => value && typeof value === "object" && !Array.isArray(value)));
  const px = (length) => (scale[length] ?? Number.parseFloat(tokens[length]));
  const components = JSON.parse(read("docs/spec/components/settings.json")).components;
  const named = (name) => components.find((component) => component.name === name);
  // The range of a part at a width: the count of its breakpoints that the width is below.
  const range = (component, width) => (component.look.breakpoints ?? []).filter((breakpoint) => width < px(breakpoint.below)).length;
  // The padding of a part at a width: its own padding, then the padding of each breakpoint the width is below; a sub row then takes the
  // start padding of its modifier sub over every range.
  const padding = (component, width, sub = false) => {
    let sides = component.look.padding ?? ["u-0"];
    for (const breakpoint of component.look.breakpoints ?? []) if (width < px(breakpoint.below) && breakpoint.look.padding) sides = breakpoint.look.padding;
    const [top, right = top, bottom = top, left = right] = sides.map(px);
    const start = (component.modifiers ?? []).find((modifier) => modifier.modifier === "sub")?.look.padStart;
    return { top, right, bottom, left: sub && start !== undefined ? px(start) : left };
  };
  // The holder of a sub row adds no padding and no breakpoint, so the row inside it is as wide as the box.
  const branch = named("settingsRowBranch");
  assert.equal(branch.look.padding, undefined, "settingsRowBranch pads its row");
  assert.equal(branch.look.breakpoints, undefined, "settingsRowBranch has breakpoints of its own");
  for (const rowName of ["settingsRow", "settingsRowWide"]) {
    const row = named(rowName);
    assert.ok(row.look.padding !== undefined && row.look.breakpoints.some((breakpoint) => breakpoint.look.padding !== undefined), `${rowName} owns its padding`);
    for (const [box, narrow] of [[490, 0], [470, 1]]) {
      assert.equal(range(row, box), narrow, `${rowName} at ${box}px is in range ${range(row, box)}`);
      const wide = padding(row, box);
      assert.equal(wide.left, narrow === 0 ? px("set-row-pad-x") : px("u-6"), `${rowName} at ${box}px starts ${wide.left}px in`);
      assert.equal(padding(row, box, true).left, 36, `the sub ${rowName} at ${box}px starts ${padding(row, box, true).left}px in, not at 36 as .c-row.sub`);
    }
  }
  // No host puts a row of the spec in settingsRowPad: the page returns the row, mygo draws it unpadded when it pads itself, and gpuikit
  // pads only a Line of its own kind.
  assert.doesNotMatch(read("packages/workbench/components-form.js").match(/export function formRow\([\s\S]*?\n}\n/)[0], /settingsRowPadElement/);
  assert.match(handOf(GO), /if row\.padsItself\(\) \{\n\t\t\ts\.drawSettingsRow\(c, row, inner\)/);
  assert.match(handOf(RUST), /Line::Row\(row\) => row,/);
});

test("the surface of a view is settingsSurface from the spec in every host, with no hand rule or hand shape", () => {
  hosts("settingsSurface");
  const css = read("packages/workbench/settings.css");
  const block = blockOf(css, "settingsSurface");
  assert.match(block, /\.set-surface\{[^}]*container-type:inline-size[^}]*word-break:keep-all/);
  assert.match(block, /\.set-surface,\.set-surface \*\{box-sizing:border-box\}/);
  assert.doesNotMatch(handOf(css), /\.set-surface/);
  for (const path of ["packages/workbench/components-form.js", "packages/plugin-api/ui-shapes.js"]) {
    assert.doesNotMatch(read(path), /formSurface/, `${path} keeps the hand shape formSurface`);
  }
  assert.match(read("packages/plugin-api/ui.js"), /settingsSurfaceElement\(doc\);\s+surface\.append\(\.\.\.children\)/);
  assert.match(blockOf(GO, "settingsSurface"), /\.KeepAll\(\)/);
});

// The chips of a wide declared row stand in settingsChips of the spec in mygo, as .set-chips on the page (F1987-45.47).
test("the chips of a wide row are the line settingsChips in mygo and gpuikit", () => {
  hosts("settingsChips");
  assert.match(handOf(GO), /s\.settingsChips\(c, func\(\) \{/);
  assert.doesNotMatch(handOf(GO), /\.c-chips: the controls in the flow of a line/);
});
