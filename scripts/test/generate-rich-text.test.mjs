// The text of runs (F1987-6.95, docs/spec/host-parity.md#components-from-one-spec): a part `rich` draws one paragraph of the runs of a
// parameter of the kind runs, each run {text, bold?, italic?, code?, mention?, href?} inline, as a room bubble shows a message with its
// mentions, its links and its code. This test runs only the page, mygo and gpuikit writers of scripts/generate-components.mjs on sample
// components and reads the declaration; it starts no process and does not reach the writer of the plugin binding.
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

const rich = (change = {}) => ({
  name: "sampleRich",
  family: "controls",
  summary: "a sample paragraph of runs",
  element: null,
  role: null,
  params: [{ name: "runs", kind: "runs" }],
  parts: { kind: "rich", runs: "runs" },
  look: { scale: "text-small-at-base", color: "fg", mention: { color: "rail", weight: "weight-strong" }, code: { background: "bg4", radius: "r-1" },
    link: { color: "rail" } },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-rich" } },
  ...change,
});

test("the reader takes a paragraph of runs and refuses a part of no runs parameter, an element and a look out of its tokens", () => {
  assert.doesNotThrow(() => one(rich()));
  for (const [component, refusal] of [
    [rich({ params: [{ name: "runs", kind: "text" }] }), /its paragraph draws runs, which is no runs parameter/],
    [rich({ element: "name", params: [{ name: "name", kind: "element" }, { name: "runs", kind: "runs" }] }), /a paragraph of runs has no element name/],
    [rich({ look: { ...rich().look, mention: { color: "nope" } } }), /the look mention color nope is no color parameter and no theme token/],
    [rich({ look: { ...rich().look, quote: {} } }), /unknown field quote/],
    [rich({ params: [{ name: "runs", kind: "runs" }, { name: "more", kind: "runs" }] }), /the runs parameter more is read by no paragraph/],
  ]) {
    assert.throws(() => one(component), refusal);
  }
});

test("the page draws each run as a span, a strong mention, a code or a link of its class, by its text and never by markup", () => {
  const factory = write("page", "js")(one(rich()));
  assert.match(factory, /export function sampleRichElement\(doc, \{ runs = \[\] \} = \{\}\) \{/);
  assert.match(factory, /doc\.createElement\("p"\)/);
  assert.match(factory, /run\.href \? "a" : run\.code \? "code" : "span"/);
  for (const name of ["sample-rich-b", "sample-rich-i", "sample-rich-code", "sample-rich-mention", "sample-rich-link"]) assert.ok(factory.includes(name), name);
  assert.match(factory, /\.textContent = run\.text/);
  assert.doesNotMatch(factory, /innerHTML/);
  const rules = write("page", "css")(one(rich()));
  assert.ok(rules.includes(".sample-rich{margin:0;font-size:var(--text-small);color:var(--fg);white-space:pre-line;overflow-wrap:anywhere}"), rules);
  assert.ok(rules.includes(".sample-rich-mention{color:var(--rail);font-weight:var(--weight-strong)}"), rules);
  assert.ok(rules.includes(".sample-rich-code{font-family:var(--font-mono);background:var(--bg4);border-radius:var(--r-1)}"), rules);
  assert.ok(rules.includes(".sample-rich-link{color:var(--rail);text-decoration:underline}"), rules);
});

test("mygo draws a RichText of spans and a Link for a run of an address", () => {
  const method = write("mygo", "go")(one(rich()));
  assert.match(method, /^type sampleRichRun struct \{/m);
  assert.match(method, /func \(s \*Shell\) sampleRich\(c \*ui\.Context, runs \[\]sampleRichRun\) ui\.Element \{/);
  assert.match(method, /ui\.RichText\(c\)/);
  assert.match(method, /ui\.Link\(c, run\.Text, run\.Href\)/);
  assert.match(method, /ui\.RichText\(c, span\)/);
  assert.match(method, /span\.Font = s\.fontStack\("mono-system"\)/);
  assert.match(method, /span\.Weight = s\.weight\("weight-strong"\)/);
});

test("gpuikit draws a StyledText of highlights and an InteractiveText whose link runs open their address", () => {
  const code = write("gpuikit", "rust")(one(rich()));
  assert.match(code, /pub struct SampleRichRun \{/);
  assert.match(code, /StyledText::new/);
  assert.match(code, /with_highlights/);
  assert.match(code, /InteractiveText::new/);
  assert.match(code, /cx\.open_url/);
});
