// The text of a generated text part is read in the tests of gpuikit the same way for every part (F1987-7.02,
// docs/spec/host-parity.md#components-from-one-spec): render draws the part through drawn and records the text of the part with the
// test_text of gpui-base, which a build without test-support leaves out, so no caller attaches the text by hand.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const rust = generator.TARGETS.find((entry) => entry.target === "gpuikit").write;

/** A text of the family status of no element name, in fg3 at the caption step. */
const sampleNote = {
  name: "sampleNote",
  family: "status",
  summary: "a sample note",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { scale: "text-caption-at-base", color: "fg3" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-note" } },
};

test("a generated text part of gpuikit renders through drawn and records its text with test_text", () => {
  const [component] = generator.readSpec({ components: [sampleNote] }, DECLARATION);
  const written = rust(component);
  assert.match(written, /impl SampleNote \{\n {4}fn drawn\(self, _: &mut Window, _: &mut App\) -> impl IntoElement \{/);
  assert.ok(written.endsWith([
    "impl RenderOnce for SampleNote {",
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let shown = self.text.clone();",
    "        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)",
    "    }",
    "}",
  ].join("\n")), written);
});

test("every text part of the spec records the text it shows, and no other part kind does", () => {
  for (const component of generator.repositorySpec()) {
    if (!component.behaviors.includes("press") && !["text", "button"].includes(component.parts.kind)) continue;
    const written = rust(component);
    const text = ["text", "button"].includes(component.parts.kind) && component.parts.icon === undefined ? component.parts.text : undefined;
    if (text === undefined) {
      assert.doesNotMatch(written, /TestTextExt::test_text\(self\.drawn/, component.name);
      continue;
    }
    // A button of children records the text on its text child of that text, where the text paints, and a button that hides its text on
    // the part (docs/spec/host-parity.md#components-from-one-spec, F1987-63.03).
    const child = component.parts.kind === "button" && (component.parts.children ?? []).some((each) => each.kind === "text" && each.name === undefined && each.text === text)
      && !(component.modifiers ?? []).some((modifier) => modifier.textAs !== undefined);
    if (child) {
      assert.doesNotMatch(written, /TestTextExt::test_text\(self\.drawn/, component.name);
      // The child records its text after it draws it, in one line or one character a line (writing vertical, F1987-42.20).
      assert.match(written, new RegExp(`(\\.child\\(self\\.${text}\\.clone\\(\\)\\)|text\\.child\\(self\\.${text}\\.clone\\(\\)\\)\\n\\s*\\}\\))\\s*\\.test_text\\(self\\.${text}\\.clone\\(\\)\\)`), component.name);
      continue;
    }
    assert.match(written, new RegExp(`let shown = self\\.${text}\\.clone\\(\\);\\n {8}gpui_kit::base::TestTextExt::test_text\\(self\\.drawn\\(window, cx\\), shown\\)`), component.name);
  }
});

// A text child of a row draws a text the same way, so it records its text too: the number and the name of a side row of the settings
// (settingsSideRow) are found by their texts, as the page finds their text nodes (F1987-58.09).
test("a text child of a gpuikit row records the text it shows", () => {
  const written = rust(generator.repositorySpec().find((component) => component.name === "settingsSideRow"));
  for (const text of ["number", "label"]) {
    assert.match(written, new RegExp(`\\.child\\(self\\.${text}\\.clone\\(\\)\\)\\s*\\.test_text\\(self\\.${text}\\.clone\\(\\)\\)`), written);
  }
});
