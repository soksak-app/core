// A component may write its page, css, mygo or gpuikit block into a file of its family's directory that the family does not own: its files
// map names the file of a host by base name (F1987-22, docs/spec/host-parity.md#components-from-one-spec). The test reads the generator
// only and spawns nothing.
import assert from "node:assert/strict";
import test from "node:test";
import { componentFile } from "../generate-components.mjs";

test("a component without a files map writes the file of its family", () => {
  assert.equal(componentFile({ family: "status" }, "page"), "packages/workbench/components-bars.js");
  assert.equal(componentFile({ family: "status" }, "css"), "packages/workbench/app.css");
  assert.equal(componentFile({ family: "status" }, "gpuikit"), "packages/workbench-gpuikit/src/components_bars.rs");
});

test("a files map names the file of a host in the directory of the family", () => {
  const component = { name: "workPlaceholder", family: "status",
    files: { page: "components-card.js", mygo: "components_work.go", gpuikit: "components_work.rs" } };
  assert.equal(componentFile(component, "page"), "packages/workbench/components-card.js");
  assert.equal(componentFile(component, "mygo"), "packages/workbench-mygo/src/components_work.go");
  assert.equal(componentFile(component, "gpuikit"), "packages/workbench-gpuikit/src/components_work.rs");
  assert.equal(componentFile(component, "css"), "packages/workbench/app.css");
});

test("a files map refuses a name that leaves the directory of the family", () => {
  const component = { name: "workPlaceholder", family: "status", files: { page: "../components-card.js" } };
  assert.throws(() => componentFile(component, "page"), /workPlaceholder: the file \.\.\/components-card\.js is no file name of the directory/);
});
