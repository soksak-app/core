// Verifies the reader of the workbench implementations table, through which every check of workbench conformance reads the
// workbenches (docs/spec/host-parity.md#workbench-conformance).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { workbenchImplementations } from "../workbench-implementations.mjs";

const table = (rows) => ["## Workbench implementations", "", "| Workbench | Packages | Language | Applications |", "| --- | --- | --- | --- |", ...rows, ""].join("\n");

test("the workbenches are the rows of the implementations table of the hosts specification", () => {
  const markdown = readFileSync(new URL("../../docs/spec/hosts.md", import.meta.url), "utf8");
  assert.deepEqual(workbenchImplementations(markdown).map(({ name, language }) => [name, language]), [["page", "JavaScript"], ["mygo", "Go"], ["gpuikit", "Rust"]]);
});

test("a row gives the packages and the applications that its code spans name", () => {
  assert.deepEqual(workbenchImplementations(table(["| bench | `packages/bench`, `packages/bench-page` | Rust | `one`, `two` |"])), [
    { name: "bench", packages: ["packages/bench", "packages/bench-page"], language: "Rust", applications: ["one", "two"] },
  ]);
});

test("a document without the table, a row without a package or an application, and an unknown language are errors that name the file", () => {
  assert.throws(() => workbenchImplementations("# Hosts\n", "hosts.md"), /^Error: hosts.md has no section Workbench implementations$/);
  assert.throws(() => workbenchImplementations("## Workbench implementations\n\n| Workbench | Packages | Language |\n| --- | --- | --- |\n", "hosts.md"),
    /^Error: hosts.md has no workbench implementations table with the columns Workbench, Packages, Language and Applications$/);
  assert.throws(() => workbenchImplementations(table([]), "hosts.md"), /^Error: hosts.md: the workbench implementations table has no row$/);
  assert.throws(() => workbenchImplementations(table(["| bench | none | Rust | `bench` |"]), "hosts.md"), /^Error: hosts.md: the workbench bench names no package$/);
  assert.throws(() => workbenchImplementations(table(["| bench | `packages/bench` | Rust | none |"]), "hosts.md"), /^Error: hosts.md: the workbench bench names no application$/);
  assert.throws(() => workbenchImplementations(table(["| bench | `packages/bench` | Kotlin | `bench` |"]), "hosts.md"),
    /^Error: hosts.md: the workbench bench has the language Kotlin, which no check reads \(JavaScript, Go, Rust\)$/);
});
