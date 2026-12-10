// A length of a theme token times a count (F1987-61.01, docs/spec/host-parity.md#components-from-one-spec): a look gap or a padding
// side may be {times, of}, a whole count of times the theme length of, as the look preview stands twice the half gap around and between
// its cards. The only theme length is half-gap, half the gap setting, which the settings set on the root: the page writes the sum of
// its copies, and mygo and gpuikit read the half gap of their palette.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const SETTINGS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/settings.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

const TWICE = { times: 2, of: "half-gap" };
const box = (look) => ({
  name: "sampleBox",
  family: "settings",
  summary: "a sample box",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-box" } },
});
const read = (look) => readSpec({ components: [box(look)] }, DECLARATION)[0];

test("the reader takes a theme length times a count for a gap and a padding side and refuses another form", () => {
  assert.doesNotThrow(() => read({ gap: TWICE, padding: [TWICE] }));
  assert.throws(() => read({ gap: { times: 2, of: "u-4" } }), /theme length/);
  assert.throws(() => read({ gap: { times: 0, of: "half-gap" } }), /whole count/);
  assert.throws(() => read({ padding: [{ times: 2, of: "half-gap", more: 1 }] }), /more/);
});

test("the page writes the sum of the copies of the theme length", () => {
  const css = write("page", "css")(read({ gap: TWICE, padding: [TWICE] }));
  assert.ok(css.includes("gap:calc(var(--half-gap) + var(--half-gap))"), css);
  assert.ok(css.includes("padding:calc(var(--half-gap) + var(--half-gap))"), css);
});

test("mygo reads the half gap of its palette", () => {
  const go = write("mygo", "go")(read({ gap: TWICE, padding: [TWICE] }));
  assert.match(go, /\.Padding\(2\*s\.palette\.HalfGap\(\), 2\*s\.palette\.HalfGap\(\), 2\*s\.palette\.HalfGap\(\), 2\*s\.palette\.HalfGap\(\)\)/);
  // gofmt spaces the product of a call of one argument that no later call of several arguments follows.
  assert.match(go, /\.Gap\(2 \* s\.palette\.HalfGap\(\)\)/);
});

test("gpuikit reads the half gap of its palette", () => {
  const rust = write("gpuikit", "rust")(read({ gap: TWICE, padding: [TWICE] }));
  assert.ok(rust.includes(".gap(self.look.palette.half_gap() * 2.)"), rust);
  assert.ok(rust.includes(".pt(self.look.palette.half_gap() * 2.)"), rust);
});

test("settingsPreview is the box of the look preview of the spec", () => {
  const preview = SETTINGS.components.find((each) => each.name === "settingsPreview");
  assert.ok(preview !== undefined, "settings.json has no settingsPreview");
  assert.equal(preview.targets.page.class, "set-preview");
  assert.deepEqual(preview.look.gap, TWICE);
  assert.deepEqual(preview.look.padding, [TWICE]);
  assert.equal(preview.role, "group");
});
