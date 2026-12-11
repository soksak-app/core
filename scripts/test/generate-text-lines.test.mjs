// A row of text lines (F1987-61.05, docs/spec/settings.md#look): the row look text takes wrap lines, a block of runs that keeps each line
// break and breaks no line, clipped by the row, as the body of a sample card of the look preview draws its sample text. The page writes
// the row as a block of white-space pre, whose runs stand inline; mygo and gpuikit draw the lines that the caller gives in a column. The
// text size of the row may be size, the size setting, a theme token that no scale holds. A span of a body is a text of a tone choice:
// plain in fg2, bold in fg at weight-strong and accent in rail.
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

const TEXT = { fontToken: "font", size: "size", line: "set-preview-line-height", color: "fg2", wrap: "lines" };
const body = (text) => ({
  name: "sampleBody",
  family: "settings",
  summary: "a sample body",
  element: null,
  role: null,
  params: [{ name: "lines", kind: "children" }],
  parts: { kind: "row", children: "lines" },
  look: { direction: "column", clip: true, padding: ["set-preview-pad-y", "u-6"], text },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-body" } },
});
const read = (text) => readSpec({ components: [body(text)] }, DECLARATION)[0];

test("the reader takes wrap lines and the text size size on a row and refuses them elsewhere", () => {
  assert.doesNotThrow(() => read(TEXT));
  assert.throws(() => read({ ...TEXT, size: "gutter" }), /look size names gutter/);
  assert.throws(() => readSpec({ components: [{ ...body(TEXT), look: { gap: "size" } }] }, DECLARATION), /look gap names size|gap size/);
});

test("the page writes the row as a block of white-space pre in the font, the size and the line of its text", () => {
  const css = write("page", "css")(read(TEXT));
  const rule = css.split("\n").find((line) => line.startsWith(".sample-body{"));
  assert.ok(rule.includes("display:block") && !rule.includes("display:flex") && !rule.includes("flex-direction"), rule);
  for (const part of ["white-space:pre", "overflow:hidden", "font-family:var(--font)", "font-size:var(--size)", "line-height:var(--set-preview-line-height)", "color:var(--fg2)"]) {
    assert.ok(rule.includes(part), `${part} in ${rule}`);
  }
});

test("mygo draws the lines in a column in the font, the size setting and the line of its text", () => {
  const go = write("mygo", "go")(read(TEXT));
  assert.ok(go.includes('ui.Column(c)'), go);
  assert.ok(go.includes('.Font(s.fontToken("font")).FontSize(float32(s.settings.Value("size").(float64))).LineHeight(float32(s.options.Declared.ChromeNumber("set-preview-line-height", ""))).TextColor(s.palette.Fg2)'), go);
});

test("gpuikit draws the lines in a column in the font, the size of its look and the line of its text", () => {
  const rust = write("gpuikit", "rust")(read(TEXT));
  assert.ok(rust.includes(".flex_col()"), rust);
  assert.ok(rust.includes('.stack_font(&self.look.palette.font_token("font"))'), rust);
  assert.ok(rust.includes(".text_size(px(self.look.size))"), rust);
  // rustfmt breaks the call of the line over lines when the chain is long.
  assert.match(rust, /\.line_height\(gpui_kit::relative\(\s*declarations\(\)\.number\("set-preview-line-height"\),?\s*\)\)/);
});

test("the body and the span of a sample card are components of the spec", () => {
  const preview = SETTINGS.components.find((each) => each.name === "settingsPreviewBody");
  assert.ok(preview !== undefined, "settings.json has no settingsPreviewBody");
  assert.equal(preview.targets.page.class, "set-preview__body");
  assert.deepEqual(preview.look.text, TEXT);
  const span = SETTINGS.components.find((each) => each.name === "settingsPreviewSpan");
  assert.ok(span !== undefined, "settings.json has no settingsPreviewSpan");
  assert.deepEqual(span.params.find((param) => param.name === "tone").values, ["plain", "bold", "accent"]);
  assert.deepEqual(span.modifiers.map((each) => [each.value, each.look]), [["bold", { color: "fg", weight: "weight-strong" }], ["accent", { color: "rail" }]]);
});
