// A modifier of a row draws its padding (F2177, docs/spec/host-parity.md#components-from-one-spec): the bands of the room view of the
// room design v19 (Main.dc.html `.rv-head` padding 8px 12px, `.rv-lines` 12px 14px, `.composer` 8px 10px) are a Row or a Column of a
// band choice, whose value draws the padding and the rule of the band in the page, mygo and gpuikit alike. The test reads the spec and
// runs the page, mygo and gpuikit writers only; it spawns nothing.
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

/** A column of a band choice: the band head pads it and draws its rule below. */
const column = () => ({
  name: "sampleBandColumn",
  family: "settings",
  summary: "a sample column of a band",
  element: null,
  role: null,
  params: [{ name: "band", kind: "choice", values: ["none", "head"], default: "none" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { direction: "column", gap: "u-3" },
  modifiers: [{ modifier: "band", value: "head", look: { padding: ["u-4", "u-6"], border: "rule", sides: ["bottom"] } }],
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-band-column" } },
});

test("a modifier of a row draws its padding on the page, in mygo and in gpuikit (F2177)", () => {
  const css = writerOf("page", 1)(read(column()));
  assert.match(css, /\.sample-band-column\[data-band="head"\]\{padding:var\(--u-4\) var\(--u-6\);border-color:var\(--rule\);border-width:0 0 var\(--bw\) 0;border-style:solid\}/);
  const go = writerOf("mygo")(read(column()));
  const head = /if band == "head" \{\n\t\trow(\.[^\n]*)\n\t\}/.exec(go)?.[1] ?? "";
  for (const call of ['.Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6"))', ".BorderColor(s.palette.Rule)", ".BorderWidth(0, 0, s.palette.BorderWidth, 0)"]) {
    assert.ok(head.includes(call), `mygo band head draws ${call}: ${head}`);
  }
  const rust = writerOf("gpuikit")(read(column()));
  const band = rust.slice(rust.indexOf('.when(&*self.band == "head"'), rust.indexOf("})", rust.indexOf('.when(&*self.band == "head"')));
  for (const call of ['.pt(self.look.step("u-4"))', '.pr(self.look.step("u-6"))', '.pb(self.look.step("u-4"))', '.pl(self.look.step("u-6"))', ".border_color(p.rule)", ".border_b(p.bw)"]) {
    assert.ok(band.includes(call), `gpuikit band head draws ${call}: ${band}`);
  }
});

test("the generic Column and Row draw the bands of the room design v19 (F2177)", () => {
  const generic = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/generic.json"), "utf8")).components;
  const band = (name) => generic.find((each) => each.name === name).params.find((param) => param.name === "band");
  assert.deepEqual(band("genericColumn"), { name: "band", kind: "choice", values: ["none", "head", "lines", "foot"], default: "none" });
  assert.deepEqual(band("genericRow"), { name: "band", kind: "choice", values: ["none", "head", "lines", "foot"], default: "none" });
  const looks = (name) => Object.fromEntries(generic.find((each) => each.name === name).modifiers.filter((each) => each.modifier === "band").map((each) => [each.value, each.look]));
  // .rv-head padding 8px 12px and its rule below; .rv-lines 12px 14px on bg1; .composer 8px 10px and its rule above.
  const want = {
    head: { padding: ["u-4", "u-6"], border: "rule", sides: ["bottom"] },
    lines: { padding: ["u-6", "set-plugin-row-pad-x"], background: "bg1" },
    foot: { padding: ["u-4", "set-input-pad"], border: "rule", sides: ["top"] },
  };
  assert.deepEqual(looks("genericColumn"), want);
  assert.deepEqual(looks("genericRow"), want);
});
