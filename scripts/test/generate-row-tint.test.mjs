// A row tinted by a modifier (F1987-33.20, docs/spec/notifications.md#card-status-line): a warning or an error status line of a card
// tints its background with the light tone of its kind, its theme color at the chrome share notice-tone-mix over the card. The
// background of a modifier of a row is a theme token or a color of a mix or an alpha, which each writer reads as it reads a color.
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

const sampleLine = (background) => ({
  name: "sampleLine",
  family: "notice",
  summary: "a sample line of a card",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }, { name: "tone", kind: "choice", values: ["plain", "warning"], default: "plain" }],
  parts: { kind: "row", children: "children" },
  look: { align: "center", height: "notice-line-h" },
  states: [],
  modifiers: [{ modifier: "tone", value: "warning", look: { background } }],
  behaviors: [],
  targets: { page: { class: "sample-line" } },
});

test("a modifier of a row tints its background with a theme color at a chrome share", () => {
  const [component] = readSpec({ components: [sampleLine({ alpha: "notice-tone-mix", of: "warn" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(component), /background:color-mix\(in srgb, var\(--warn\) var\(--notice-tone-mix\), transparent\)/);
  assert.match(writerOf("mygo")(component), /\.Background\(faded\(s\.palette\.Warn, s\.chromePercent\("notice-tone-mix"\)\)\)/);
  assert.match(writerOf("gpuikit")(component), /\.bg\(crate::components::mix\(\s*p\.warn,\s*declarations\(\)\.share\("notice-tone-mix"\),\s*crate::components::transparent\(\),?\s*\)\)/);
  assert.throws(() => readSpec({ components: [sampleLine({ alpha: "notice-line-h", of: "warn" })] }, DECLARATION),
    /the modifier tone background color alpha notice-line-h is no step alpha- of the scale and no chrome share/);
});
