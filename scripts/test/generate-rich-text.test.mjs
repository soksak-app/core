// The text of runs (F1987-6.95, F1987-6.96, F1987-6.97, docs/spec/host-parity.md#components-from-one-spec): a part `rich` draws the
// blocks of a parameter of the kind blocks, each {block?, runs}: a paragraph, an item of a list after a bullet or a block of code, whose
// runs {text, bold?, italic?, code?, mention?, href?} stand inline, as a room bubble shows a message with its mentions, its links and its
// code. A modifier of a context flag colors the runs over the look, as on the accent fill of a bubble of the owner. This test runs only the
// page, mygo and gpuikit writers of scripts/generate-components.mjs on sample components and reads the declaration; it starts no process.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

const ACCENT = { modifier: "onAccent", look: { color: "acc-fg", mention: { color: "acc-fg" }, link: { color: "acc-fg" }, code: { background: "acc-soft" } } };
const rich = (change = {}) => ({
  name: "sampleRich",
  family: "controls",
  summary: "a sample text of runs",
  element: null,
  role: null,
  params: [{ name: "blocks", kind: "blocks" }, { name: "onAccent", kind: "flag", context: "accent" }],
  parts: { kind: "rich", blocks: "blocks" },
  look: { scale: "text-small-at-base", color: "fg", gap: "u-2", mention: { color: "rail", weight: "weight-strong" },
    code: { background: "bg4", radius: "r-1", padding: "u-2" }, link: { color: "rail" } },
  states: [],
  modifiers: [ACCENT],
  behaviors: [],
  targets: { page: { class: "sample-rich" } },
  ...change,
});

test("the reader takes a text of blocks and refuses a part of no blocks parameter, an element, a look out of its tokens and no gap", () => {
  assert.doesNotThrow(() => one(rich()));
  assert.doesNotThrow(() => one(rich({ modifiers: [], params: [{ name: "blocks", kind: "blocks" }] })));
  for (const [component, refusal] of [
    [rich({ params: [{ name: "blocks", kind: "text" }, { name: "onAccent", kind: "flag" }] }), /its text draws blocks, which is no blocks parameter/],
    [rich({ element: "name", params: [{ name: "name", kind: "element" }, ...rich().params] }), /a paragraph of runs has no element name/],
    [rich({ look: { ...rich().look, mention: { color: "nope" } } }), /the look mention color nope is no color parameter and no theme token/],
    [rich({ look: { ...rich().look, quote: {} } }), /unknown field quote/],
    [rich({ look: { ...rich().look, gap: undefined } }), /the look gap is no space step u-/],
    [rich({ params: [...rich().params, { name: "more", kind: "blocks" }] }), /the blocks parameter more is read by no text of runs/],
  ]) {
    assert.throws(() => one(component), refusal);
  }
});

test("a modifier of a text of runs names a flag and colors only the text, the mention, the link and the code", () => {
  for (const [modifiers, refusal] of [
    [[{ modifier: "blocks", look: { color: "fg" } }], /names no flag parameter/],
    [[{ modifier: "onAccent", look: { size: "u-2" } }], /unknown field size/],
    [[{ modifier: "onAccent", look: { mention: { weight: "weight-strong" } } }], /unknown field weight/],
    [[{ modifier: "onAccent", look: { link: { color: "nope" } } }], /nope is no color parameter and no theme token/],
    [[{ modifier: "onAccent", look: { code: { background: "nope" } } }], /code background nope is no theme token/],
  ]) {
    assert.throws(() => one(rich({ modifiers })), refusal);
  }
});

test("a context flag is true or a context name, and only a generic kind provides a context", () => {
  assert.throws(() => one(rich({ params: [{ name: "blocks", kind: "blocks" }, { name: "onAccent", kind: "flag", context: "Not a name" }] })),
    /neither true nor a context name/);
  assert.throws(() => one(rich({ provides: [{ param: "onAccent", value: "end", context: "accent" }] })), /only a generic kind provides a context/);
});

test("the page draws a paragraph, an item after a bullet and a pre of code, each run by its text and never by markup", () => {
  const factory = write("page", "js")(one(rich()));
  assert.match(factory, /export function sampleRichElement\(doc, \{ blocks = \[\], onAccent = false \} = \{\}\) \{/);
  assert.match(factory, /if \(onAccent\) el\.classList\.add\("sample-rich--on-accent"\);/);
  for (const fragment of ['doc.createElement("pre")', 'doc.createElement("p")', 'bullet.textContent = "•"', 'href !== null ? "a" : run.code ? "code" : "span"']) {
    assert.ok(factory.includes(fragment), fragment);
  }
  for (const name of ["sample-rich-b", "sample-rich-i", "sample-rich-code", "sample-rich-mention", "sample-rich-link", "sample-rich-item", "sample-rich-pre"]) {
    assert.ok(factory.includes(name), name);
  }
  assert.ok(factory.includes('["https://","http://","mailto:"]'), "the schemes of a link");
  assert.doesNotMatch(factory, /innerHTML/);
  const rules = write("page", "css")(one(rich()));
  for (const rule of [
    ".sample-rich{display:flex;flex-direction:column;min-width:0;gap:var(--u-2);font-size:var(--text-small);color:var(--fg)}",
    ".sample-rich-p{margin:0;min-width:0;white-space:pre-line;overflow-wrap:anywhere}",
    ".sample-rich-mention{color:var(--rail);font-weight:var(--weight-strong)}",
    ".sample-rich-link{color:var(--rail);text-decoration:underline}",
    ".sample-rich--on-accent{color:var(--acc-fg)}",
    ".sample-rich--on-accent .sample-rich-mention{color:var(--acc-fg)}",
    ".sample-rich--on-accent .sample-rich-code,.sample-rich--on-accent .sample-rich-pre{background:var(--acc-soft)}",
  ]) assert.ok(rules.includes(rule), `${rule}\n${rules}`);
});

test("mygo draws a column of blocks, a Link for a run of an allowed address, and the colors of the flag while it is set", () => {
  const method = write("mygo", "go")(one(rich()));
  assert.match(method, /^type sampleRichRun struct \{/m);
  assert.match(method, /^type sampleRichBlock struct \{/m);
  assert.match(method, /^func sampleRichBlocks\(value any\) \[\]sampleRichBlock \{/m);
  assert.match(method, /func \(s \*Shell\) sampleRich\(c \*ui\.Context, blocks \[\]sampleRichBlock, onAccent bool\) ui\.Element \{/);
  assert.match(method, /\tmention := s\.palette\.Rail\n\tif onAccent \{\n\t\tmention = s\.palette\.AccFg\n\t\}/);
  assert.match(method, /if sampleRichLinked\(run\.Href\) \{\n\t+ui\.Link\(c, run\.Text, run\.Href\)\.TextColor\(link\)/);
  assert.match(method, /case "code":/);
  assert.match(method, /case "item":/);
  assert.match(method, /ui\.RichText\(c, ui\.Span\{Text: "•"\}\)/);
});

test("gpuikit draws a column of blocks, an InteractiveText whose allowed link runs open their address, and the colors of the flag", () => {
  const code = write("gpuikit", "rust")(one(rich()));
  assert.match(code, /pub struct SampleRichRun \{/);
  assert.match(code, /pub struct SampleRichBlock \{/);
  assert.match(code, /pub fn sample_rich_blocks\(value: Option<&serde_json::Value>\) -> Vec<SampleRichBlock> \{/);
  assert.match(code, /let mention = if self\.on_accent \{\n +self\.look\.palette\.acc_fg\n +\} else \{\n +self\.look\.palette\.rail\n +\};/);
  assert.match(code, /StyledText::new\(text\)\.with_highlights\(highlights\)/);
  assert.match(code, /InteractiveText::new\(/);
  assert.match(code, /\["https:\/\/", "http:\/\/", "mailto:"\]/);
  assert.match(code, /cx\.open_url/);
});

// The code box on the accent fill (F1987-6.99): acc-soft over the accent fill of an owner bubble composites to the fill, so the box would
// not show; on the accent it is the text on the accent at the low alpha step, as acc-soft is the accent at a low alpha.
const CODE_ON_ACCENT = { alpha: "alpha-2", of: "acc-fg" };

test("the code background of a modifier is a token or a theme token at an alpha step, drawn on every host", () => {
  const accent = { ...ACCENT, look: { ...ACCENT.look, code: { background: CODE_ON_ACCENT } } };
  const component = one(rich({ modifiers: [accent] }));
  assert.throws(() => one(rich({ modifiers: [{ ...accent, look: { code: { background: { alpha: "alpha-2", of: "nope" } } } }] })), /nope is no theme token/);
  assert.throws(() => one(rich({ modifiers: [{ ...accent, look: { code: { background: { alpha: "nope", of: "acc-fg" } } } }] })), /alpha nope is no step alpha- of the scale/);
  const rules = write("page", "css")(component);
  assert.ok(rules.includes(".sample-rich--on-accent .sample-rich-code,.sample-rich--on-accent .sample-rich-pre{background:color-mix(in srgb, var(--acc-fg) var(--alpha-2), transparent)}"), rules);
  assert.match(write("mygo", "go")(component), /\tcode := s\.palette\.Bg4\n\tif onAccent \{\n\t\tcode = s\.alpha\(s\.palette\.AccFg, "alpha-2"\)\n\t\}/);
  assert.match(write("gpuikit", "rust")(component), /let code = if self\.on_accent \{\n +self\.look\.alpha\(self\.look\.palette\.acc_fg, "alpha-2"\)\n +\} else \{\n +self\.look\.palette\.bg4\n +\};/);
});

test("the generic RichText draws its code on the accent as acc-fg at the low alpha step", () => {
  const spec = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/generic.json"), "utf8"));
  const component = spec.components.find((each) => each.name === "genericRichText");
  const accent = component.modifiers.find((each) => each.modifier === "onAccent");
  assert.deepEqual(accent.look.code.background, CODE_ON_ACCENT);
});
