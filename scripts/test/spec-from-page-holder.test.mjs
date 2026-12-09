// The converter writes holder rules (F1987-12): a rule .holder<mark> > .part or .holder<mark> .part whose holder is a component of the
// spec, whose mark is a condition of that holder and whose declarations are over-look fields becomes a holder entry of the draft, which
// the generator reads on the three hosts. A holder without a spec, a mark the holder does not set or another declaration stays todo.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { convertPart } from "../spec-from-page.mjs";
import { DECLARATION } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));

const head = {
  name: "sampleHead",
  family: "debug",
  summary: "a sample head",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }, { name: "active", kind: "flag" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-base", color: "fg" },
  states: [{ state: "active", look: {} }],
  behaviors: [],
  targets: { page: { class: "sample-head" } },
};

const FILES = {
  "docs/spec/component-inventory.json": JSON.stringify({ parts: [{ name: "sampleLabel", family: "debug", summary: "a sample label",
    page: [{ file: "packages/workbench/app.css", symbol: ".sample-label" }] },
  { name: "otherBox", family: "debug", summary: "a box drawn by hand", page: [{ file: "packages/workbench/app.css", symbol: ".other-box" }] }] }),
  "packages/workbench/app.css": [
    ".sample-label{font-size:var(--size-base);color:var(--fg2)}",
    ".sample-head[data-active] > .sample-label{color:var(--fg);font-weight:600}",
    ".sample-head .sample-label{flex:1}",
    ".other-box .sample-label{color:var(--fg)}",
    ".other-box[data-kind=error] .sample-label{color:var(--no)}",
    ".sample-head:hover > .sample-label{background:var(--bg)}",
    ".stray-box .sample-label{color:var(--fg)}",
    ".sample-label[data-on] .sample-inner{color:var(--fg)}",
    ".sample-label svg{width:var(--fill)}",
  ].join("\n"),
  "docs/spec/components/debug.json": JSON.stringify({ family: "debug", components: [head] }),
};
const read = (path) => {
  if (Object.hasOwn(FILES, path)) return FILES[path];
  if (path === DECLARATION) return readFileSync(join(REPOSITORY, path), "utf8");
  throw new Error(`no file ${path}`);
};

test("a rule of a holder of the spec in its condition becomes a holder entry of the draft", () => {
  const { component, todo } = convertPart("sampleLabel", read);
  assert.deepEqual(component.holders, [
    { holder: "sampleHead", flag: "active", direct: true, look: { color: "fg", weight: "weight-strong" } },
    { holder: "otherBox", page: "other-box", look: { color: "fg" } },
    { holder: "otherBox", page: "other-box", flag: "kind", value: "error", look: { color: "no" } },
    { holder: "sampleHead", flag: "hover", direct: true, look: { background: "bg" } },
  ]);
  assert.ok(!todo.some((item) => item.what === "readSpec"), JSON.stringify(todo));
  assert.ok(!todo.some((item) => item.kind === "conditional" && item.where.includes("[data-active]")), JSON.stringify(todo));
});

test("a declaration that no over-look field holds and a holder that the inventory does not list stay todo", () => {
  const { todo } = convertPart("sampleLabel", read);
  assert.ok(todo.some((item) => item.kind === "conditional" && item.where.endsWith(".sample-head .sample-label") && item.what === "flex: 1"), JSON.stringify(todo));
  assert.ok(todo.some((item) => item.kind === "source" && item.where.endsWith(".stray-box .sample-label") && /no part of the inventory/.test(item.why)), JSON.stringify(todo));
});

test("a rule that the part holds over an inner class or a tag is a look of that inner part, not a holder rule of the part", () => {
  const { todo } = convertPart("sampleLabel", read);
  for (const selector of [".sample-label[data-on] .sample-inner", ".sample-label svg"]) {
    assert.ok(todo.some((item) => item.kind === "source" && item.what === "inner part" && item.where.endsWith(selector)), JSON.stringify(todo));
    assert.ok(!todo.some((item) => item.kind === "conditional" && item.where.endsWith(selector)), JSON.stringify(todo));
  }
});
