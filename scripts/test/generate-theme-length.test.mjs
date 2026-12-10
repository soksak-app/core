// A theme length (F1987-61.01, F1987-61.04, docs/spec/host-parity.md#values-are-tokens): a look gap or a padding side of a row may name
// a length that the settings set on the root from the theme, as the look preview stands the gutter, the whole gap between two cards,
// around and between its cards. The spec holds no number, so the length is a token: half-gap, gutter (twice the half gap) and bw. The
// page reads the custom property, which app.css derives at the root, and mygo and gpuikit read the length of their palette.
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
const GUTTER = { gap: "gutter", padding: ["gutter"] };

test("the reader takes a theme length for a gap and a padding side of a row and refuses a count", () => {
  assert.doesNotThrow(() => read(GUTTER));
  assert.doesNotThrow(() => read({ gap: "half-gap" }));
  assert.throws(() => read({ gap: { times: 2, of: "half-gap" } }), /no step u- of the scale/);
});

test("the page reads the root property of the theme length, which app.css derives from the half gap", () => {
  const css = write("page", "css")(read(GUTTER));
  assert.ok(css.includes("gap:var(--gutter)") && css.includes("padding:var(--gutter)"), css);
  const root = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  assert.match(root, /--gutter:calc\(var\(--half-gap\) \+ var\(--half-gap\)\)/);
});

test("mygo reads the gutter of its palette", () => {
  const go = write("mygo", "go")(read(GUTTER));
  assert.ok(go.includes(".Padding(s.palette.Gutter(), s.palette.Gutter(), s.palette.Gutter(), s.palette.Gutter())"), go);
  assert.ok(go.includes(".Gap(s.palette.Gutter())"), go);
});

test("gpuikit reads the gutter of its palette", () => {
  const rust = write("gpuikit", "rust")(read(GUTTER));
  assert.ok(rust.includes(".gap(self.look.palette.gutter())"), rust);
  assert.ok(rust.includes(".pt(self.look.palette.gutter())"), rust);
});

test("settingsPreview is the box of the look preview of the spec, the gutter apart and inside its edge", () => {
  const preview = SETTINGS.components.find((each) => each.name === "settingsPreview");
  assert.ok(preview !== undefined, "settings.json has no settingsPreview");
  assert.equal(preview.targets.page.class, "set-preview");
  assert.equal(preview.look.gap, "gutter");
  assert.deepEqual(preview.look.padding, ["gutter"]);
  assert.equal(preview.role, "group");
});
