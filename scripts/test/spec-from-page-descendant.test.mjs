// A part that the page styles only through a descendant selector of its holder, as .notice-center__head button, has no class of its
// own (F1987-27): the converter reads the rules of that selector as the rules of the part under its own class, the kebab name of the
// part, and names in its todo that the page gives the element that class.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { convertPart } from "../spec-from-page.mjs";

const ROOT = join(fileURLToPath(new URL(".", import.meta.url)), "..", "..");
const INVENTORY = "docs/spec/component-inventory.json";
const SHEET = "packages/workbench/app.css";

/** The checkout with one part, sampleHeadButton, which app.css styles only as .sample__head button and as its disabled state. */
function readSample(path) {
  if (path === INVENTORY) {
    const inventory = JSON.parse(readFileSync(join(ROOT, INVENTORY), "utf8"));
    inventory.parts.push({ name: "sampleHeadButton", family: "notice", summary: "a square button of a sample head", spec: null, design: [],
      page: [{ file: SHEET, symbol: ".sample__head button" }] });
    return JSON.stringify(inventory);
  }
  const text = readFileSync(join(ROOT, path), "utf8");
  if (path !== SHEET) return text;
  return `${text}\n.sample__head button{display:flex;align-items:center;width:var(--notice-icon-box);height:var(--notice-icon-box);color:var(--fg2)}\n`
    + ".sample__head button:disabled{opacity:var(--set-disabled-opacity)}\n";
}

test("a part styled through a descendant selector takes its own class and the rules of that selector", () => {
  const { component, todo } = convertPart("sampleHeadButton", readSample);
  assert.equal(component.targets?.page?.class, "sample-head-button");
  assert.equal(component.parts?.kind, "button");
  assert.equal(component.look?.width, "notice-icon-box");
  assert.equal(component.look?.color, "fg2");
  assert.ok(todo.some((each) => each.kind === "source" && each.what === "own class" && each.where === ".sample__head button"), JSON.stringify(todo));
  assert.ok(!todo.some((each) => each.where === ".sample__head button" && each.what === "inner rule"), "the descendant selector is read as an inner rule");
});

/** The checkout with a part whose only CSS place is the modifier .tabs--sample of the shared row .tabs, as spaceRow is .tabs--space. */
function readModifier(path) {
  if (path === INVENTORY) {
    const inventory = JSON.parse(readFileSync(join(ROOT, INVENTORY), "utf8"));
    inventory.parts.push({ name: "sampleRow", family: "card", summary: "a sample row of tabs", spec: null, design: [],
      page: [{ file: SHEET, symbol: ".tabs--sample" }] });
    return JSON.stringify(inventory);
  }
  const text = readFileSync(join(ROOT, path), "utf8");
  return path === SHEET ? `${text}\n.tabs--sample{display:flex;gap:var(--u-2);background:var(--bg1)}\n` : text;
}

test("a part whose only class is a modifier of a shared class takes the modifier as its class", () => {
  const { component, todo } = convertPart("sampleRow", readModifier);
  assert.equal(component.targets?.page?.class, "tabs--sample", JSON.stringify(todo));
  assert.equal(component.look?.gap, "u-2");
});

/** The checkout with a part whose places are the functions of missing-plugins.js, which make the data of a notice and no element. */
function readData(path) {
  if (path !== INVENTORY) return readFileSync(join(ROOT, path), "utf8");
  const inventory = JSON.parse(readFileSync(join(ROOT, INVENTORY), "utf8"));
  inventory.parts.push({ name: "sampleNote", family: "sidebar", summary: "a sample note that a notice draws", spec: null, design: [],
    page: [{ file: "packages/workbench/missing-plugins.js", symbol: "missingText" }, { file: "packages/workbench/missing-plugins.js", symbol: "missingGroups" }] });
  return JSON.stringify(inventory);
}

test("a part whose page code makes no element is data that another part draws, and the todo says so", () => {
  const { todo } = convertPart("sampleNote", readData);
  assert.ok(todo.some((each) => each.kind === "source" && each.what === "no element"), JSON.stringify(todo));
});
