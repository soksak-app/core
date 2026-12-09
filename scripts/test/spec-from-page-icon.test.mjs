// A rule of a part over its svg, as .set-help svg, is the look of the icon that the part draws before its other parts (F1987-27): the
// converter reads it as an icon child of the part, of an icon parameter, at the size of the rule and the named stroke that the page code
// draws the icon at, not as an inner part that needs a component of its own.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { convertPart } from "../spec-from-page.mjs";

const ROOT = join(fileURLToPath(new URL(".", import.meta.url)), "..", "..");
const INVENTORY = "docs/spec/component-inventory.json";
const SHEET = "packages/workbench/settings.css";
const CODE = "packages/workbench/components-plugins.js";

/** The checkout with one part, sampleIconLine, a line of an icon and its children, whose page code draws the icon at the stroke design. */
function readSample(path) {
  if (path === INVENTORY) {
    const inventory = JSON.parse(readFileSync(join(ROOT, INVENTORY), "utf8"));
    inventory.parts.push({ name: "sampleIconLine", family: "controls", summary: "a sample line of an icon", spec: null, design: [],
      page: [{ file: SHEET, symbol: ".sample-icon-line" }] });
    return JSON.stringify(inventory);
  }
  const text = readFileSync(join(ROOT, path), "utf8");
  if (path === SHEET) {
    return `${text}\n.sample-icon-line{display:flex;align-items:center;gap:var(--u-2);color:var(--warn)}\n`
      + ".sample-icon-line svg{flex:none;width:var(--set-menu-icon);height:var(--set-menu-icon)}\n";
  }
  if (path === CODE) {
    return `${text}\nexport function sampleIconLine(text) {\n  const el = element("div", "sample-icon-line", text);\n`
      + '  el.insertAdjacentHTML("afterbegin", designIcon("badge-warn"));\n  return el;\n}\n';
  }
  return text;
}

test("a rule over the svg of a part is the look of an icon child of the part", () => {
  const { component, todo } = convertPart("sampleIconLine", readSample);
  assert.ok(!todo.some((each) => each.what === "inner part"), JSON.stringify(todo));
  assert.ok(component.params.some((param) => param.name === "icon" && param.kind === "icon"), JSON.stringify(component.params));
  const icon = (Array.isArray(component.parts.children) ? component.parts.children : []).find((child) => child.kind === "icon");
  assert.deepEqual(icon, { kind: "icon", icon: "icon", look: { size: "set-menu-icon", stroke: "design" } }, JSON.stringify(component.parts));
});
