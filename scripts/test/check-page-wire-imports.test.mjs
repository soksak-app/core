// The check of the imports of the page-wire tests (scripts/check-page-wire-imports.mjs): a page test that selects a page-wire case imports
// no module statically that reaches host.js, as such a module reads host before the case is selected.
import assert from "node:assert/strict";
import test from "node:test";
import { chainTo, findings, repositoryFindings, staticImports } from "../check-page-wire-imports.mjs";

const HOST = "packages/workbench/host.js";
const files = {
  "packages/workbench/test/a.test.mjs": 'import { selectPageWire } from "@soksak/runtime";\nimport { markup } from "./support/markup.mjs";\nselectPageWire("a");\n',
  "packages/workbench/test/b.test.mjs": 'import { selectPageWire } from "@soksak/runtime";\nselectPageWire("b");\nconst { markup } = await import("./support/markup.mjs");\n',
  "packages/workbench/test/c.test.mjs": 'import { markup } from "./support/markup.mjs";\n',
  "packages/workbench/test/support/markup.mjs": 'import { shell } from "../../shell.js";\n',
  "packages/workbench/shell.js": 'import { log } from "./host.js";\n',
  [HOST]: "export const log = () => {};\n",
};
const read = (path) => files[path];

test("a static import is a relative module of the repository, and a dynamic import is none", () => {
  assert.deepEqual(staticImports("packages/workbench/test/a.test.mjs", files["packages/workbench/test/a.test.mjs"]), ["packages/workbench/test/support/markup.mjs"]);
  assert.deepEqual(staticImports("packages/workbench/test/b.test.mjs", files["packages/workbench/test/b.test.mjs"]), []);
  assert.deepEqual(chainTo("packages/workbench/test/support/markup.mjs", HOST, read),
    ["packages/workbench/test/support/markup.mjs", "packages/workbench/shell.js", HOST]);
});

test("a page-wire test that imports a module reaching host before it selects its case is a finding", () => {
  assert.deepEqual(findings(Object.keys(files).filter((path) => path.endsWith(".test.mjs")), read, HOST), [
    "packages/workbench/test/a.test.mjs: imports packages/workbench/test/support/markup.mjs before it selects its case, and "
      + `packages/workbench/test/support/markup.mjs -> packages/workbench/shell.js -> ${HOST} reads host`,
  ]);
});

test("no page-wire test of the repository imports a module that reads host before it selects its case", () => {
  assert.deepEqual(repositoryFindings(), []);
});
