// A box of a text drawn by its border (F1987-6.66, docs/spec/host-parity.md#components-from-one-spec): the key cap of the home footer is a
// text in a box of a line of the theme width in a theme token on every side, its padding and its radius, with no fill, in the page, mygo
// and gpuikit alike, as the design draws .ln-foot kbd. The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns
// nothing.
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

/** A key cap: a text in the mono font in a box of a border, a padding and a radius, with no fill. */
const cap = (look = {}) => ({
  name: "sampleCap",
  family: "home",
  summary: "a sample key cap",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { font: "ui-mono-font", size: "set-text-kbd", line: "line-height", wrap: "none", color: "fg2", border: "edge", radius: "home-kbd-r",
    padding: ["u-0", "home-kbd-pad-x"], ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-cap", tag: "kbd" } },
});

test("the reader takes a box of a border with its padding and radius, and refuses a border alone or of no token", () => {
  assert.equal(read(cap()).look.border, "edge");
  assert.equal(read(cap({ fill: "bg2" })).look.fill, "bg2");
  refused(cap({ radius: undefined }), /a box needs a fill or a border, padding and radius/);
  refused(cap({ padding: undefined }), /a box needs a fill or a border, padding and radius/);
  refused(cap({ border: "no-such-token" }), /the look border no-such-token is no theme token/);
  refused(cap({ border: undefined }), /a box needs a fill or a border, padding and radius/);
  refused(cap({ wrap: "ellipsis" }), /a text that elides draws no box/);
});

test("the page writes the key cap as a kbd with the border on every side and no background", () => {
  const factory = writerOf("page")(read(cap()));
  assert.ok(factory.includes('createElement("kbd")'), factory);
  const rules = writerOf("page", 1)(read(cap()));
  assert.ok(rules.includes("border:var(--bw) solid var(--edge)"), rules);
  assert.ok(rules.includes("border-radius:var(--home-kbd-r)"), rules);
  assert.equal(rules.includes("background:"), false, rules);
});

test("mygo draws the key cap in a box of the border, the padding and the radius, and no background", () => {
  const drawn = writerOf("mygo")(read(cap()));
  assert.ok(drawn.includes(".Radius(s.metrics.homeKbdR).Border(s.palette.BorderWidth, s.palette.Edge)"), drawn);
  assert.ok(drawn.includes("pad := [4]float32{0, s.metrics.homeKbdPadX, 0, s.metrics.homeKbdPadX}"), drawn);
  assert.equal(drawn.includes(".Background("), false, drawn);
});

test("gpuikit draws the key cap with the border of the theme width in its token and no background", () => {
  const drawn = writerOf("gpuikit")(read(cap()));
  assert.ok(drawn.includes(".border(self.look.palette.bw)"), drawn);
  assert.ok(drawn.includes(".border_color(self.look.palette.edge)"), drawn);
  assert.ok(drawn.includes('.rounded(declarations().length("home-kbd-r"))'), drawn);
  assert.equal(drawn.includes(".bg("), false, drawn);
});
