// The module name check (scripts/check-module-names.mjs) fails a shipped module that calls a name it neither declares nor imports, as a
// merge that drops an import leaves it, and passes the modules of this repository.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { moduleNameFailures } from "../check-module-names.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));

test("the module name check fails a shipped module whose import list lost a name that it calls", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "module-names-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "packages/workbench"), { recursive: true });
  writeFileSync(join(root, "packages/workbench/package.json"), JSON.stringify({ files: ["parts.js", "view.js", "index.html"] }));
  writeFileSync(join(root, "packages/workbench/parts.js"), "export function stackElement(doc) { return doc.createElement(\"div\"); }\nexport function stackUpdate(el) { return el; }\n");
  writeFileSync(join(root, "packages/workbench/view.js"), "import { stackElement } from \"./parts.js\";\nexport function draw() { return stackUpdate(stackElement(document)); }\n");
  assert.deepEqual(await moduleNameFailures(root, ["packages/workbench"]), ["packages/workbench/view.js: stackUpdate"]);
});

test("every shipped module of the workbench and the plugin API declares or imports the names that it reads", async () => {
  assert.deepEqual(await moduleNameFailures(ROOT), []);
});
