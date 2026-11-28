// Checks that each copy of workbench.json that a host embeds declares the values of the workbench declaration that the hosts draw:
// the notice panel width, the disabled look of the Button component and the category labels in the order of the case file.
// The copies are repository-level data, so the check reads them from the checkout root and not from a core package.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declarationOf = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const WORKBENCH = "../../packages/workbench/workbench.json";
const COPIES = [
  "../../packages/host/go/src/workbench.json",
  "../../packages/host/rust/src/workbench.json",
  "../../packages/sok/go/src/workbench.json",
  "../../packages/workbench-mygo/src/workbench.json",
];

function findValue(node, key) {
  if (node && typeof node === "object") {
    if (key in node && typeof node[key] === "string") return node[key];
    for (const child of Object.values(node)) {
      const found = findValue(child, key);
      if (found !== undefined) return found;
    }
  }
  return undefined;
}

test("the notice panel is 380 points wide in the declaration of the web workbench and in its mygo copy", () => {
  for (const path of [WORKBENCH, "../../packages/workbench-mygo/src/workbench.json"]) {
    const declaration = declarationOf(path);
    assert.equal(declaration.chrome?.["notice-center-w"] ?? declaration.metrics?.["notice-center-w"] ?? findValue(declaration, "notice-center-w"), "380px", path);
  }
});

test("read-all has a declared metric of .45 for the disabled button opacity on every host copy", () => {
  for (const path of [WORKBENCH, ...COPIES]) {
    assert.equal(declarationOf(path).chrome?.["button-disabled-opacity"], ".45", path);
  }
});

test("every copy of workbench.json declares the categoryLabels of the case file in the same order", () => {
  const cases = JSON.parse(readFileSync(new URL("../../docs/spec/cases/plugin-categories.json", import.meta.url), "utf8"));
  for (const copy of [WORKBENCH, ...COPIES]) {
    const declared = declarationOf(copy).categoryLabels;
    assert.deepEqual(Object.keys(declared), cases.categories, `${copy} declares the categories in another order`);
  }
});
