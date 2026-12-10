// A font of a theme token (F1987-61.03, docs/spec/settings.md#theme-tokens): a text look takes fontToken, a theme token of a font that
// the settings set on the root from the font setting (font, font-mono and set-preview-font), as the head of a sample card of the look
// preview takes the mono font of the font setting. The page writes the token; a row of mygo gives it to its texts as its font, as a
// surface gives its font, from fontToken of the shell; gpuikit reads it from font_token of the palette of the look. The scale card-tab-at-base is a
// text scale of the size setting, as the card tab takes it.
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

const TEXT = { fontToken: "set-preview-font", scale: "card-tab-at-base", color: "fg2" };
const head = (text) => ({
  name: "sampleHead",
  family: "settings",
  summary: "a sample head",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { align: "center", text },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-head" } },
});
const read = (text) => readSpec({ components: [head(text)] }, DECLARATION)[0];

test("the reader takes a font theme token and the scale card-tab-at-base, and refuses another token or both fonts", () => {
  assert.doesNotThrow(() => read(TEXT));
  assert.throws(() => read({ ...TEXT, fontToken: "bg0" }), /fontToken bg0 is no font theme token/);
  assert.throws(() => read({ ...TEXT, font: "ui-font" }), /both font and fontToken/);
});

test("the page writes the token and the scale of the size setting", () => {
  const css = write("page", "css")(read(TEXT));
  assert.ok(css.includes("font-family:var(--set-preview-font)"), css);
  assert.ok(css.includes("font-size:calc(var(--size) * var(--card-tab-at-base) / var(--text-base))"), css);
});

test("mygo gives the row the font of the token, its size and its color", () => {
  const go = write("mygo", "go")(read(TEXT));
  assert.ok(go.includes('.Font(s.fontToken("set-preview-font")).FontSize(s.textAt(s.metrics.cardTabAtBase)).TextColor(s.palette.Fg2)'), go);
});

test("gpuikit gives the row the font of the token on its palette, the size and the color of the text", () => {
  const rust = write("gpuikit", "rust")(read(TEXT));
  assert.ok(rust.includes('.stack_font(&self.look.palette.font_token("set-preview-font"))'), rust);
  assert.ok(rust.includes('.text_size(self.look.text("card-tab-at-base"))'), rust);
  assert.ok(rust.includes(".text_color(p.fg2)"), rust);
});

test("settingsPreviewHead is the head of a sample card in the mono font of the font setting", () => {
  const preview = SETTINGS.components.find((each) => each.name === "settingsPreviewHead");
  assert.ok(preview !== undefined, "settings.json has no settingsPreviewHead");
  assert.equal(preview.targets.page.class, "set-preview__head");
  assert.deepEqual(preview.look.text, TEXT);
});
