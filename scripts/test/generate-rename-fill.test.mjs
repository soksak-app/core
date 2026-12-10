// The rename field in a scope that it fills (F1987-34.32): a rename may name the class of a scope, as the column of the project tabs, in
// which the field is as wide as the scope, so the page draws no hand rule for its width there. The test reads the spec and runs the page
// writer only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const rules = generator.TARGETS.filter((entry) => entry.target === "page")[1].write;
const field = (page) => ({ name: "sampleRename", family: "card", summary: "a rename", element: "name", role: "textbox", behaviors: [],
  params: [{ name: "name", kind: "element" }, { name: "value", kind: "text" }], parts: { kind: "rename", value: "value" },
  look: { height: "bar-tab-root-h", width: "bar-tab-root-w", padX: "bar-tab-root-pad", border: "focus", radius: "r-2", background: "bg", color: "fg",
    text: "text-control", selection: "focus", selectionMix: "rename-selection-mix", grow: { start: "tab-pad-x", text: "text-small" } },
  states: [], targets: { page: { class: "sample-root", grow: "sample-grow", ...page } } });
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("a rename of a fill scope is as wide as that scope", () => {
  const css = rules(read(field({ fill: "sample-column" })));
  assert.match(css, /^\.sample-column \.sample-root\{width:var\(--fill\)\}$/m, css);
  assert.doesNotMatch(rules(read(field())), /var\(--fill\)/);
});

test("the reader refuses a fill scope that is no class name", () => {
  assert.throws(() => read(field({ fill: 3 })), /the page target fill of a rename is the class of its scope/);
});
