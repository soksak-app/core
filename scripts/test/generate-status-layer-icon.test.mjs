import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const declaration = JSON.parse(readFileSync(join(ROOT, "packages/workbench/workbench.json"), "utf8"));
const spec = JSON.parse(readFileSync(join(ROOT, "docs/spec/components/status.json"), "utf8"));
const layerIcon = readSpec({ components: [spec.components.find((entry) => entry.name === "statusLayerIcon")] }, declaration)[0];
const writer = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

test("the layer status icon accepts the plugin SVG and activity for each tab", () => {
  assert.equal(layerIcon.parts.kind, "button");
  assert.equal(layerIcon.params.find((param) => param.name === "icon").kind, "svg");
  assert.equal(layerIcon.params.find((param) => param.name === "activity").kind, "text");
  assert.equal(layerIcon.params.find((param) => param.name === "item").kind, "item");
  assert.ok(layerIcon.parts.children.some((child) => child.kind === "svg" && child.svg === "icon"));
  assert.ok(layerIcon.modifiers.some((modifier) => modifier.value === "attention" && modifier.look.color === "focus"));
  assert.ok(layerIcon.modifiers.some((modifier) => modifier.value === "running" && modifier.look.color === "rail"));
  assert.ok(layerIcon.modifiers.some((modifier) => modifier.value === "failed" && modifier.look.color === "fail"));
});

test("page, mygo, and gpuikit write one item-keyed activity icon with a press", () => {
  for (const target of ["page", "mygo", "gpuikit"]) {
    const output = writer(target)(layerIcon);
    assert.match(output, /StatusLayerIcon|statusLayerIcon/);
    assert.match(output, /attention/);
    assert.match(output, /running/);
    assert.match(output, /failed/);
    assert.match(output, /activity/);
    assert.match(output, /item/);
  }
});
