// The lengths of the menu chrome are steps of the one scale, not chrome metrics of their own (docs/spec/host-parity.md#the-scale): a
// host reads the step, and workbench.json declares no metric for the length. The table of each metric and its step is
// the F1987-4.7 row of docs/features.md.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

const root = new URL("../../", import.meta.url);

// The title bar lengths: the gaps and the right padding of the bar, the separator of the tools and the settings chip.
const TITLE_BAR = ["title-bar-gap", "title-bar-pad-r", "title-bar-tools-gap", "title-bar-sep-h", "title-bar-sep-mx", "title-bar-chip-gap",
  "title-bar-chip-pad", "title-bar-chip-h", "title-bar-chip-x", "title-bar-chip-x-end"];

// The brand gap and the add button of the tab rows: its side padding and the size of its mark.
const BAR_ADD = ["brand-gap", "bar-tab-add-pad", "bar-tab-add-text"];

// The picker lengths, which the case docs/spec/cases/picker-lengths.json names by their steps; the two height limits stay metrics.
const PICKER = ["picker-min-w", "picker-max-w", "picker-grouped-max-w", "picker-grouped-margin", "picker-anchor-gap", "picker-outer-pad",
  "picker-shadow-y", "picker-shadow-blur", "picker-head-pad-top", "picker-head-pad-x", "picker-head-pad-bottom", "picker-gap",
  "picker-group-pad-top", "picker-group-pad-bottom", "picker-pad", "picker-indent", "picker-icon", "picker-icon-h", "picker-grouped-icon",
  "picker-item-pad-y", "picker-item-note-gap"];

// The lengths of the hint of a closed settings tab: its paddings and its radius. Its shadow is the declared shadow closed-hint-shadow of
// the spec, whose lengths are chrome metrics of workbench.json (F1987-8.51).
const CLOSED_HINT = ["closed-hint-pad-y", "closed-hint-pad-end", "closed-hint-pad-start", "closed-hint-radius"];

// The shares of the chip colors: a theme color over transparent, which is an alpha of the scale, or over bg, a mix.
const CHIP = ["chip-mix", "chip-hover-mix", "chip-on-mix", "chip-sel-mix"];

// The small radius of a tab, of the tools group and of a control inside it: the radius step r-2, not the radius times a ratio.
const SMALL_RADIUS = ["r-xs", "r-xs-ratio"];

/** The text of the source files of dir under the root whose name ends with suffix, without the test files. */
function sources(dir, suffix) {
  return readdirSync(new URL(dir, root))
    .filter((name) => name.endsWith(suffix) && !name.endsWith(`_test${suffix}`))
    .map((name) => [`${dir}${name}`, readFileSync(new URL(`${dir}${name}`, root), "utf8")]);
}

/** The metrics of names that the files name, each with the file, as `file: metric`. */
function named(files, names) {
  const out = [];
  for (const [file, text] of files) {
    for (const name of names) if (new RegExp(`(?<![\\w-])${name}(?![\\w-])`).test(text)) out.push(`${file}: ${name}`);
  }
  return out;
}

test("the page reads the title bar lengths as steps of the scale", () => {
  const page = [...sources("packages/workbench/", ".css"), ["docs/spec/components/menu.json", readFileSync(new URL("docs/spec/components/menu.json", root), "utf8")]];
  assert.deepEqual(named(page, TITLE_BAR), []);
});

test("mygo reads the title bar lengths as steps of the scale", () => {
  assert.deepEqual(named(sources("packages/workbench-mygo/src/", ".go"), TITLE_BAR), []);
});

test("gpuikit reads the title bar lengths as steps of the scale", () => {
  assert.deepEqual(named(sources("packages/workbench-gpuikit/src/", ".rs"), TITLE_BAR), []);
});

test("workbench.json declares no title bar length of its own", () => {
  const declared = JSON.parse(readFileSync(new URL("packages/workbench/workbench.json", root), "utf8"));
  assert.deepEqual(TITLE_BAR.filter((name) => name in declared.chrome), []);
});

test("the page reads the brand gap and the add button lengths as steps of the scale", () => {
  assert.deepEqual(named(sources("packages/workbench/", ".css"), BAR_ADD), []);
});

test("mygo reads the brand gap and the add button lengths as steps of the scale", () => {
  assert.deepEqual(named(sources("packages/workbench-mygo/src/", ".go"), BAR_ADD), []);
});

test("gpuikit reads the brand gap and the add button lengths as steps of the scale", () => {
  assert.deepEqual(named(sources("packages/workbench-gpuikit/src/", ".rs"), BAR_ADD), []);
});

test("workbench.json declares no brand gap or add button length of its own", () => {
  const declared = JSON.parse(readFileSync(new URL("packages/workbench/workbench.json", root), "utf8"));
  assert.deepEqual(BAR_ADD.filter((name) => name in declared.chrome), []);
});

test("no host reads a picker length as a metric of its own", () => {
  const hosts = [...sources("packages/workbench/", ".css"), ...sources("packages/workbench/", ".js"), ...sources("packages/workbench-mygo/src/", ".go"),
    ...sources("packages/workbench-gpuikit/src/", ".rs")];
  assert.deepEqual(named(hosts, PICKER), []);
});

test("workbench.json declares no picker length of its own", () => {
  const declared = JSON.parse(readFileSync(new URL("packages/workbench/workbench.json", root), "utf8"));
  assert.deepEqual(PICKER.filter((name) => name in declared.chrome), []);
});

test("no host reads a length of the closed settings hint as a metric of its own", () => {
  const hosts = [...sources("packages/workbench/", ".css"), ...sources("packages/workbench-mygo/src/", ".go"), ...sources("packages/workbench-gpuikit/src/", ".rs")];
  assert.deepEqual(named(hosts, CLOSED_HINT), []);
});

test("workbench.json declares no length of the closed settings hint of its own", () => {
  const declared = JSON.parse(readFileSync(new URL("packages/workbench/workbench.json", root), "utf8"));
  assert.deepEqual(CLOSED_HINT.filter((name) => name in declared.chrome), []);
});

test("no host reads a chip share as a metric of its own", () => {
  const hosts = [...sources("packages/workbench/", ".css"), ...sources("packages/workbench/", ".js"), ...sources("packages/workbench-mygo/src/", ".go"),
    ...sources("packages/workbench-gpuikit/src/", ".rs")];
  assert.deepEqual(named(hosts, CHIP), []);
});

test("workbench.json declares no chip share of its own", () => {
  const declared = JSON.parse(readFileSync(new URL("packages/workbench/workbench.json", root), "utf8"));
  assert.deepEqual(CHIP.filter((name) => name in declared.chrome), []);
});

test("no host reads the small radius as a ratio of its own", () => {
  const hosts = [...sources("packages/workbench/", ".css"), ...sources("packages/workbench/", ".js"), ...sources("packages/workbench-mygo/src/", ".go"),
    ...sources("packages/workbench-gpuikit/src/", ".rs")];
  assert.deepEqual(named(hosts, SMALL_RADIUS), []);
});

test("workbench.json declares no small radius ratio of its own", () => {
  const declared = JSON.parse(readFileSync(new URL("packages/workbench/workbench.json", root), "utf8"));
  assert.deepEqual(SMALL_RADIUS.filter((name) => name in declared.chrome), []);
});
