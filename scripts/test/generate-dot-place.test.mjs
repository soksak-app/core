// A placed dot (F1987-42.04, docs/spec/notifications.md#notice-center): the unread dot of an entry of the notice center stands at
// notice-dot-left and notice-dot-top of its entry, a place of its look, as a placed text or button stands, on the page, mygo and gpuikit
// alike. The test reads the spec and runs the writers only; it spawns nothing.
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
const dot = {
  name: "sampleDot",
  family: "notice",
  summary: "a sample dot",
  element: null,
  role: null,
  params: [{ name: "kind", kind: "tone", tones: { error: "no" }, default: "rail" }],
  parts: { kind: "dot" },
  look: { diameter: "u-3", fill: "kind", place: { anchor: "top-left", x: "notice-dot-left", y: "notice-dot-top" } },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-dot" } },
};

test("a dot of a place stands at its place on every host", () => {
  const [component] = readSpec({ components: [dot] }, DECLARATION);
  assert.match(writerOf("page", 1)(component), /\.sample-dot\{[^}]*position:absolute;top:var\(--notice-dot-top\);left:var\(--notice-dot-left\)/);
  assert.match(writerOf("mygo")(component), /return ui\.Box\(c\)\.Size\(diameter, diameter\)\.Radius\(diameter \/ 2\)\.Shrink\(0\)\.Background\(fill\)\.Absolute\(\)\.Top\(s\.metrics\.noticeDotTop\)\.Left\(s\.metrics\.noticeDotLeft\)/);
  const rust = writerOf("gpuikit")(component);
  assert.match(rust, /\.absolute\(\)/);
  assert.match(rust, /\.top\(declarations\(\)\.length\("notice-dot-top"\)\)/);
  assert.match(rust, /\.left\(declarations\(\)\.length\("notice-dot-left"\)\)/);
});
