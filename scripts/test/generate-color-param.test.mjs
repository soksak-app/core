// The one form of a color of the caller (F1987-34.29): a color parameter, which its caller gives per instance, reads bare or as the color
// value {of: <param>, alpha: <chrome share>} wherever a look reads a color, and the default of the parameter, itself a color value,
// replaces the whole color that reads it when its caller gives none, as a project of no color is in front on the rail at alpha-3. The
// test checks the same key on a row and on a chip in the page, mygo and gpuikit, and the chip in a column (F1987-34.28). It reads the
// spec and runs the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const flat = (text) => text.replace(/\s+/g, "");

const close = (look = {}, page = {}) => ({ name: "sampleClose", family: "home", summary: "a close", element: "name", role: "button", behaviors: ["press"],
  params: [{ name: "name", kind: "element" }], parts: { kind: "chipClose" }, look: { gap: "bar-tab-gap", padX: "bar-tab-x-pad", opacity: "bar-tab-x-opacity", ...look },
  states: [], targets: { page: { class: "sample-x", ...page } } });
const chip = (look = {}, page = {}, parts = {}) => ({ name: "sampleChip", family: "home", summary: "a chip", element: "name", role: "button", behaviors: ["press"],
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "on", kind: "flag" }, { name: "tint", kind: "color", default: { of: "rail", alpha: "alpha-3" } }],
  parts: { kind: "chip", text: "text", on: "on", close: "sampleClose", ...parts },
  look: { height: "project-chip-h", pad: "project-chip-pad", gap: "bar-tab-gap", radius: "bar-tab-radius", maxWidth: "bar-tab-max-w", color: "fg3",
    on: { color: "fg", fill: { of: "tint", alpha: "project-tab-mix" } }, hover: "chip", ...look },
  states: [], targets: { page: { class: "sample-chip", name: "sample-chip__name", ...page } } });
const read = (...components) => readSpec({ components }, DECLARATION);

/** A row of a color parameter fill, read at an alpha for its background and bare for its border, of the default def. */
const row = (def) => ({ name: "sampleRow", family: "home", summary: "a row", element: null, role: null, behaviors: [],
  params: [{ name: "fill", kind: "color", ...(def === undefined ? {} : { default: def }) }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { background: { of: "fill", alpha: "project-tab-mix" }, border: { sides: ["top"], color: "fill" } },
  states: [], targets: { page: { class: "sample-row" } } });

test("a chip reads its color at a share, and its default replaces the whole fill when none is given", () => {
  const [tab, x] = read(chip(), close());
  const rules = writerOf("page", 1)(tab);
  assert.match(rules, /^\.sample-chip\{display:flex;/m, rules);
  assert.match(rules, /^\.sample-chip\[data-on=true\]\{background:var\(--sample-chip-tint-at-project-tab-mix, color-mix\(in srgb, var\(--rail\) var\(--alpha-3\), transparent\)\);color:var\(--fg\)\}$/m, rules);
  assert.doesNotMatch(rules, /tinted/, rules);
  assert.match(writerOf("page", 1)(x), /^\.sample-x:hover\{opacity:var\(--opaque\)\}$/m);
  const factory = writerOf("page")(tab);
  assert.ok(factory.includes("export function sampleChipElement(doc, { name, text, on = false, tint = \"\" })"), factory);
  assert.ok(factory.includes('el.style.setProperty("--sample-chip-tint", tint);'), factory);
  assert.match(rules, /^\.sample-chip\{--sample-chip-tint-at-project-tab-mix:color-mix\(in srgb, var\(--sample-chip-tint\) var\(--project-tab-mix\), transparent\)\}$/m, rules);
  const go = writerOf("mygo")(tab);
  assert.ok(go.includes("func (s *Shell) sampleChip(c *ui.Context, key, title string, on bool, tint ui.Color, pick func() ui.Element,"), go);
  assert.ok(go.includes('colorOr(tint, faded(tint, s.chromePercent("project-tab-mix")), s.alpha(s.palette.Rail, "alpha-3"))'), go);
  const rust = flat(writerOf("gpuikit")(tab));
  assert.ok(rust.includes("tint:Option<Rgba>,"), rust);
  assert.ok(rust.includes("pubfntint(mutself,tint:Option<Rgba>)->Self{self.tint=tint;self}"), rust);
  assert.ok(rust.includes('self.tint.map_or(self.look.alpha(self.look.palette.rail,"alpha-3"),|tint|'), rust);
});

test("a row reads the same key: bare, at a share, and replaced by its default", () => {
  for (const def of [undefined, { of: "rail", alpha: "alpha-3" }]) {
    const [sample] = read(row(def));
    const fallback = def === undefined ? "" : ", color-mix(in srgb, var(--rail) var(--alpha-3), transparent)";
    const rules = writerOf("page", 1)(sample);
    assert.ok(rules.includes(`background:var(--sample-row-fill-at-project-tab-mix${fallback})`), rules);
    assert.ok(rules.includes(`solid var(--sample-row-fill${fallback})`), rules);
    const factory = writerOf("page")(sample);
    assert.ok(factory.includes('root.style.setProperty("--sample-row-fill", fill);'), factory);
    assert.ok(rules.includes(".sample-row{--sample-row-fill-at-project-tab-mix:color-mix(in srgb, var(--sample-row-fill) var(--project-tab-mix), transparent)}"), rules);
    const go = writerOf("mygo")(sample);
    const faded = 'faded(fill, s.chromePercent("project-tab-mix"))';
    assert.ok(go.includes(def === undefined ? faded : `colorOr(fill, ${faded}, s.alpha(s.palette.Rail, "alpha-3"))`), go);
  }
});

test("the reader refuses a chip color of no default and a default that is no color value", () => {
  const plain = chip();
  plain.params = plain.params.map((param) => (param.name === "tint" ? { name: "tint", kind: "color" } : param));
  assert.throws(() => read(plain, close()), /the color parameter tint of a chip has no default/);
  const wrong = chip();
  wrong.params = wrong.params.map((param) => (param.name === "tint" ? { ...param, default: { of: "rail", alpha: "nothing" } } : param));
  assert.throws(() => read(wrong, close()), /the default of tint is no theme token at an alpha step or a chrome share/);
});

test("a chip of a column fills the width with its title in the middle and its close at an inset, shown by the hover or the focus", () => {
  const [tab, x] = read(chip({ height: "project-tab-h", pad: "project-tab-pad", column: "project-tab-x-inset" }, { scope: "sample-column" }),
    close({ inset: "project-tab-x-inset" }, { scope: "sample-column", chip: "sample-chip" }));
  const rules = writerOf("page", 1)(tab);
  assert.match(rules, /^\.sample-column \.sample-chip\{[^}]*position:relative;width:var\(--fill\);justify-content:center\}$/m, rules);
  assert.match(rules, /^\.sample-column \.sample-chip__name\{overflow:hidden;text-overflow:ellipsis;max-width:var\(--fill\);text-align:center\}$/m, rules);
  const closing = writerOf("page", 1)(x);
  assert.match(closing, /^\.sample-column \.sample-x\{position:absolute;top:var\(--project-tab-x-inset\);right:var\(--project-tab-x-inset\);opacity:0;/m, closing);
  assert.match(closing, /^\.sample-column \.sample-chip:hover \.sample-x,\.sample-column \.sample-chip:focus-within \.sample-x\{opacity:var\(--opaque\)\}$/m, closing);
  const go = writerOf("mygo")(tab);
  assert.ok(go.includes("func (s *Shell) sampleChip(c *ui.Context, key, title string, on bool, tint ui.Color, width float32, pick func() ui.Element,"), go);
  assert.ok(go.includes("s.sampleClose(c, close(), color, size, inset, chip.Hovered())"), go);
  const goClose = writerOf("mygo")(x);
  assert.ok(goClose.includes("func (s *Shell) sampleClose(c *ui.Context, closing ui.Element, color ui.Color, size, inset float32, shown bool) {"), goClose);
  assert.ok(goClose.includes("\tif !shown && !closing.FocusVisible() {\n\t\tclosing.Opacity(0)\n\t}"), goClose);
  const rust = flat(writerOf("gpuikit")(tab));
  assert.ok(rust.includes(".relative().w_full().justify_center()"), rust);
  assert.ok(rust.includes("close.placed(key,color,size,look.length(\"project-tab-x-inset\"),group.clone(),window,cx,)"), rust);
  const rustClose = flat(writerOf("gpuikit")(x));
  assert.ok(rustClose.includes(".absolute().top(inset).right(inset)"), rustClose);
  assert.ok(rustClose.includes(".opacity(0.).group_hover(group,|style|style.opacity(1.)).focus_visible(|style|style.opacity(1.))"), rustClose);
  assert.throws(() => read(chip({ column: "nothing" }, { scope: "sample-column" }), close()), /the look column nothing is no chrome metric/);
  assert.throws(() => read(chip(), close({ inset: "project-tab-x-inset" })), /the page target of a chipClose of an inset names the class of its chip/);
});
