// A nested row may shrink below its content (F1987-27): look.shrink width, height or both, as a row of a component does, drawn alike by
// the page (min-width/min-height 0), mygo (MinWidth/MinHeight 0) and gpuikit (min_w_0/min_h_0).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const sample = (shrink) => ({
  name: "sampleShrink",
  family: "settings",
  summary: "a sample of a nested row that shrinks",
  element: null,
  role: null,
  params: [{ name: "title", kind: "text" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: [{ kind: "row", key: "body", look: { shrink }, children: [{ kind: "text", text: "title", look: {} }] }, { kind: "slot", children: "children" }] },
  look: { gap: "u-2" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-shrink" } },
});

const write = (target, component) => generator.TARGETS.filter((entry) => entry.target === target).map((entry) => entry.write(component)).join("\n");

test("the reader takes shrink width, height or both of a nested row and refuses another", () => {
  for (const shrink of ["width", "height", "both"]) generator.readSpec({ components: [sample(shrink)] }, DECLARATION);
  assert.throws(() => generator.readSpec({ components: [sample("all")] }, DECLARATION), /look shrink all is not width, height or both/);
});

test("every host draws the shrink of a nested row", () => {
  const [component] = generator.readSpec({ components: [sample("both")] }, DECLARATION);
  const text = (target) => write(target, component);
  assert.match(text("page"), /sample-shrink__body\{display:flex;min-width:0;min-height:0\}/);
  assert.match(text("mygo"), /ui\.Row\([^)]*\)\.MinWidth\(0\)\.MinHeight\(0\)/);
  assert.match(text("gpuikit"), /\.min_w_0\(\)\s*\.min_h_0\(\)/);
});
