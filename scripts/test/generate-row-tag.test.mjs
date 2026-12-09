// A row of a page tag (F1987-6.76, docs/spec/host-parity.md#components-from-one-spec): the page factory of a row that names its tag
// creates that element in the document it takes, so the module that draws the row creates no element by hand; a row without a tag
// keeps the root that its caller gives. The test reads the spec and runs the page writer only; it spawns nothing.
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
const pageWriter = generator.TARGETS.filter((entry) => entry.target === "page")[0].write;

/** A row of no element name and the page target page. */
const row = (page) => ({
  name: "sampleRow",
  family: "home",
  summary: "a sample row",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { gap: "u-2" },
  states: [],
  behaviors: [],
  targets: { page: page },
});

test("a row of a page tag creates its element in the document it takes", () => {
  const text = pageWriter(read(row({ class: "sample-row", tag: "span" })));
  assert.match(text, /export function sampleRowElement\(doc\) \{\n {2}const root = doc\.createElement\("span"\);\n {2}root\.className = "sample-row";/);
});

test("a row without a page tag keeps the root of its caller", () => {
  assert.match(pageWriter(read(row({ class: "sample-row" }))), /export function sampleRowElement\(root\) \{\n {2}root\.className = "sample-row";/);
});

test("the reader refuses a row tag outside the page tags", () => {
  assert.throws(() => read(row({ class: "sample-row", tag: "section" })), /has the tag section/);
});
