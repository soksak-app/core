// A dot of a chrome metric (F1987-33.07, docs/spec/host-parity.md#the-scale): a dot takes a chrome metric of one length as its diameter, here
// notice-dot-size, 7px, which no space step gives, and each writer reads it as it reads any metric. The dots of the spec take a space step.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

const sampleDot = (diameter) => ({
  name: "sampleDot",
  family: "notice",
  summary: "a sample dot of a line",
  element: null,
  role: null,
  params: [{ name: "kind", kind: "tone", tones: { error: "no" }, default: "focus" }],
  parts: { kind: "dot" },
  look: { diameter, fill: "kind" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-dot" } },
});

test("a dot takes a chrome metric of one length as its diameter", () => {
  const [component] = readSpec({ components: [sampleDot("notice-dot-size")] }, DECLARATION);
  assert.match(writerOf("page", 1)(component), /width:var\(--notice-dot-size\);height:var\(--notice-dot-size\)/);
  assert.match(writerOf("gpuikit")(component), /let diameter = self\.look\.length\("notice-dot-size"\);/);
  const declaration = { ...DECLARATION, chrome: { ...DECLARATION.chrome, "sample-box": "4px 7px" } };
  assert.throws(() => readSpec({ components: [sampleDot("sample-box")] }, declaration), /the look diameter sample-box is no step u- of the scale and no chrome metric of one length/);
});
