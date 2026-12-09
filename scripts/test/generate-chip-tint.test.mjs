// The project tabs as chips (F1987-34.28): a chip may stand in no scope, as the project tab of the title bar and of the row under the
// work area; it may be in front on a mix of a theme color, as a project tab on the rail at alpha-3; it may take the color of its project
// from a color parameter mixed at a chrome share while it is in front, as a project tab on its project color at project-tab-mix; and in a
// column it fills the width with its title in the middle and its close control at an inset of its top right corner, shown while the
// pointer or the keyboard focus is on the tab. The test reads the spec and runs the writers only; it spawns nothing.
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
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "on", kind: "flag" }, { name: "tint", kind: "color" }],
  parts: { kind: "chip", text: "text", on: "on", close: "sampleClose", tint: "tint", ...parts },
  look: { height: "project-chip-h", pad: "project-chip-pad", gap: "bar-tab-gap", radius: "bar-tab-radius", maxWidth: "bar-tab-max-w", color: "fg3",
    on: { color: "fg", fill: { of: "rail", alpha: "alpha-3" } }, hover: "chip", tint: "project-tab-mix", ...look },
  states: [], targets: { page: { class: "sample-chip", name: "sample-chip__name", ...page } } });
const read = (...components) => readSpec({ components }, DECLARATION);

test("a chip of no scope is in front on a mix and on the color of its tint at its share", () => {
  const [tab, x] = read(chip(), close());
  const rules = writerOf("page", 1)(tab);
  assert.match(rules, /^\.sample-chip\{display:flex;/m, rules);
  assert.match(rules, /^\.sample-chip\[data-on=true\]\{background:color-mix\(in srgb, var\(--rail\) var\(--alpha-3\), transparent\);color:var\(--fg\)\}$/m, rules);
  assert.match(rules, /^\.sample-chip\[data-tinted=true\]\{background:color-mix\(in srgb, var\(--sample-chip-tint\) var\(--project-tab-mix\), transparent\)\}$/m, rules);
  assert.match(writerOf("page", 1)(x), /^\.sample-x:hover\{opacity:var\(--opaque\)\}$/m);
  const factory = writerOf("page")(tab);
  assert.ok(factory.includes("export function sampleChipElement(doc, { name, text, on = false, tint = \"\" })"), factory);
  assert.ok(factory.includes('  if (on && tint !== "") {\n    el.dataset.tinted = "true";\n    el.style.setProperty("--sample-chip-tint", tint);\n  }'), factory);
  const go = writerOf("mygo")(tab);
  assert.ok(go.includes("func (s *Shell) sampleChip(c *ui.Context, key, title string, on bool, tint ui.Color, pick func() ui.Element,"), go);
  assert.ok(go.includes("\t\tif tint != (ui.Color{}) {\n\t\t\tfill = faded(tint, s.chromePercent(\"project-tab-mix\"))\n\t\t}"), go);
  const rust = flat(writerOf("gpuikit")(tab));
  assert.ok(rust.includes("tint:Option<Rgba>,"), rust);
  assert.ok(rust.includes("pubfntint(mutself,tint:Option<Rgba>)->Self{self.tint=tint;self}"), rust);
  assert.ok(rust.includes('(true,_)=>(p.fg,self.tint.map_or(crate::components::mix(p.rail,d.number("alpha-3"),crate::components::transparent()),|tint|crate::components::mix(tint,d.number("project-tab-mix"),crate::components::transparent()))),'), rust);
});

test("the reader refuses a tint that is no color parameter or has no share", () => {
  assert.throws(() => read(chip({}, {}, { tint: "text" }), close()), /its chip is tinted by text, which is no color parameter of no default/);
  assert.throws(() => read(chip({ tint: undefined }), close()), /the look tint of a chip of a tint is a chrome share/);
  assert.throws(() => read(chip({ tint: "nothing" }), close()), /the look tint of a chip of a tint is a chrome share/);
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
  assert.ok(rust.includes("close.placed(key,color,size,look.length(\"project-tab-x-inset\"),group,window,cx)"), rust);
  const rustClose = flat(writerOf("gpuikit")(x));
  assert.ok(rustClose.includes(".absolute().top(inset).right(inset)"), rustClose);
  assert.ok(rustClose.includes(".opacity(0.).group_hover(group,|style|style.opacity(1.)).focus_visible(|style|style.opacity(1.))"), rustClose);
  assert.throws(() => read(chip({ column: "nothing" }, { scope: "sample-column" }), close()), /the look column nothing is no chrome metric/);
  assert.throws(() => read(chip(), close({ inset: "project-tab-x-inset" })), /the page target of a chipClose of an inset names the class of its chip/);
});
