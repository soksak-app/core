// A row shown by a state (F1987-6.67, docs/spec/host-parity.md#components-from-one-spec): the buttons of a project row keep their place
// at no opacity and show while a flag of theirs is set or while the pointer is over the row of the group that holds them, as the design
// draws .ln-row:hover .ln-ra, .ln-row.hi .ln-ra and .ln-ra.pinned, in the page, mygo and gpuikit alike. The test reads the spec and runs the
// page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A row of no element name shown while selected or pinned is set or while the pointer is over the row of the group sample-row. */
const actions = (reveal = {}, change = {}) => ({
  name: "sampleActions",
  family: "home",
  summary: "a sample row of buttons",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }, { name: "selected", kind: "flag" }, { name: "pinned", kind: "flag" }],
  parts: { kind: "row", children: "items" },
  look: { gap: "home-ra-gap", fixed: true, reveal: { flags: ["selected", "pinned"], hover: "sample-row", ...reveal } },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-actions" } },
  ...change,
});

test("the reader takes a row shown by its flags and the hover of a group, and refuses a flag or a group it does not know", () => {
  assert.deepEqual(read(actions()).look.reveal, { flags: ["selected", "pinned"], hover: "sample-row" });
  refused(actions({ flags: ["chosen"] }), /the look reveal flag chosen is no flag parameter/);
  refused(actions({ flags: ["selected", "selected"] }), /the look reveal names the flag selected twice/);
  refused(actions({ hover: "Sample Row" }), /the look reveal hover Sample Row is no group name/);
  refused(actions({ flags: [], hover: undefined }), /the look reveal needs flags/);
  refused(actions({ shown: true }), /unknown field shown/);
});

test("the page marks the flags of the row and hides it at no opacity until a flag or the hover of its group shows it", () => {
  const factory = writerOf("page")(read(actions()));
  assert.ok(factory.includes("export function sampleActionsApply(root, { selected = false, pinned = false } = {}) {"), factory);
  assert.ok(factory.includes("  root.dataset.selected = String(selected);"), factory);
  assert.ok(factory.includes("  root.dataset.pinned = String(pinned);"), factory);
  const rules = writerOf("page", 1)(read(actions()));
  assert.ok(rules.includes(".sample-actions{") && rules.includes("opacity:0"), rules);
  assert.ok(rules.includes('.sample-actions[data-selected="true"],.sample-actions[data-pinned="true"],.sample-row:hover .sample-actions{opacity:var(--opaque)}'), rules);
});

test("mygo takes the hover of the group and draws the row at no opacity until a flag or the hover shows it", () => {
  const drawn = writerOf("mygo")(read(actions()));
  assert.ok(drawn.includes("func (s *Shell) sampleActions(c *ui.Context, items func(), selected, pinned, hovered bool) {"), drawn);
  assert.ok(drawn.includes("\tif !(selected || pinned || hovered) {\n\t\trow.Opacity(0)\n\t}"), drawn);
  assert.ok(drawn.includes("\trow.Children(items)"), drawn);
});

test("gpuikit draws the row at no opacity until a flag or the hover of its group shows it", () => {
  const drawn = writerOf("gpuikit")(read(actions()));
  assert.ok(drawn.includes("    selected: bool,") && drawn.includes("    pinned: bool,"), drawn);
  assert.ok(drawn.includes(".when(!(self.selected || self.pinned), |row| {"), drawn);
  assert.ok(drawn.includes('group_hover("sample-row", |style| style.opacity(1.))'), drawn);
  // rustfmt breaks a chain wider than 60 characters, so the writer writes the hover on its own line as the formatter does.
  assert.ok(drawn.includes('                row.opacity(0.)\n                    .group_hover("sample-row", |style| style.opacity(1.))\n'), drawn);
});

// A row of reveal may leave the layout until it shows, as the fold of a sidebar head leaves it outside a hovered card (the design and
// head_fold_absent of gpuikit), instead of keeping its place at no opacity (F1987-25.12).
test("a row of reveal that leaves takes no place until a flag or the hover of its group shows it, on every host", () => {
  const row = read(actions({ leave: true }));
  const rules = writerOf("page", 1)(row);
  assert.match(rules, /^\.sample-actions\{[^}]*display:none[^}]*\}$/m);
  assert.doesNotMatch(rules, /opacity:0/);
  assert.match(rules, /\.sample-actions\[data-selected="true"\],\.sample-actions\[data-pinned="true"\],\.sample-row:hover \.sample-actions\{display:flex\}/);
  assert.match(writerOf("mygo")(row), /\tif !\(selected \|\| pinned \|\| hovered\) \{\n\t\trow\.Hidden\(true\)\n\t\}/);
  const rust = writerOf("gpuikit")(row).replace(/\s+/g, "");
  // gpui prepaints no hidden element, so the caller tells the hover of the group as hovered and no style of the hover shows the row
  // (F1987-35.30).
  assert.ok(rust.includes(".when(!(self.selected||self.pinned||self.hovered),") && rust.includes("row.hidden()"), rust);
  assert.ok(!rust.includes("group_hover"), rust);
  refused(actions({ leave: 1 }), /the look reveal leave is not true/);
});

// A row of reveal may name no group: it shows by its flags only, as the box of a folding section shows while the section is open
// (settingsFoldBox, .set-group[data-folded="true"] > .set-box of the design; F1987-31.06).
test("a row of reveal of no group shows by its flags only, on every host", () => {
  const spec = actions({ leave: true });
  delete spec.look.reveal.hover;
  const row = read(spec);
  assert.deepEqual(row.look.reveal, { flags: ["selected", "pinned"], leave: true });
  const rules = writerOf("page", 1)(row);
  assert.match(rules, /^\.sample-actions\{[^}]*display:none[^}]*\}$/m);
  assert.match(rules, /^\.sample-actions\[data-selected="true"\],\.sample-actions\[data-pinned="true"\]\{display:flex\}$/m);
  assert.doesNotMatch(rules, /:hover/);
  const go = writerOf("mygo")(row);
  assert.ok(go.includes("func (s *Shell) sampleActions(c *ui.Context, items func(), selected, pinned bool) {"), go);
  assert.match(go, /\tif !\(selected \|\| pinned\) \{\n\t\trow\.Hidden\(true\)\n\t\}/);
  const rust = writerOf("gpuikit")(row).replace(/\s+/g, "");
  assert.match(rust, /\.when\(!\(self\.selected\|\|self\.pinned\),\|row\|row\.hidden\(\)\)/);
  assert.doesNotMatch(rust, /group_hover/);
});

/** A row that leaves, shown by the hover of the group sample-card or by the keyboard focus inside it, as the fold of a sidebar head. */
const fold = (reveal = {}) => actions({}, {
  params: [{ name: "item", kind: "item" }, { name: "items", kind: "children" }],
  look: { fixed: true, reveal: { flags: [], hover: "sample-card", focus: "group", leave: true, ...reveal } },
});

test("a row of reveal may show by the hover of its group and by the focus inside the group", () => {
  assert.deepEqual(read(fold()).look.reveal, { flags: [], hover: "sample-card", focus: "group", leave: true });
  refused(fold({ hover: undefined }), /the look reveal focus group needs a hover/);
  refused(fold({ focus: "yes" }), /the look reveal focus is not true/);
  const rules = writerOf("page", 1)(read(fold()));
  assert.ok(rules.includes(".sample-card:hover .sample-actions,.sample-card:focus-within .sample-actions{display:flex}"), rules);
  const go = writerOf("mygo")(read(fold()));
  assert.ok(go.includes("\tif !(hovered) {\n\t\trow.Hidden(true)\n\t}"), go);
  const rust = writerOf("gpuikit")(read(fold())).replace(/\s+/g, "");
  assert.ok(rust.includes(".when(!(self.hovered||within),") && rust.includes("row.hidden()"), rust);
  assert.ok(!rust.includes("group_hover"), rust);
});
