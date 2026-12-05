// Tests of the reader of the host API declarations (scripts/host-api-declaration.mjs), which the darwin binding generator, the
// Linux audits of the host structure check and the native Makefile read packages/native/host_api.json through.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { hostApiDeclaration, hostApiFunctions } from "../host-api-declaration.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));

test("the host API declaration holds exactly its lists and names each function once", { timeout: 1000 }, () => {
  const declaration = { core: ["main_sp_a"], diagnostics: ["countWhen"], records: ["sp_record"], constants: ["SP_A"], linux: ["main_sp_b"] };
  assert.deepEqual(hostApiFunctions(JSON.stringify(declaration)), ["main_sp_a", "countWhen", "main_sp_b"]);
  const tracked = hostApiFunctions(readFileSync(join(root, "packages/native/host_api.json"), "utf8"));
  assert.ok(tracked.includes("main_sp_window_observe_occlusion"), "the tracked declaration declares the functions of the Linux hosts");
  const { linux, ...earlier } = declaration;
  assert.throws(() => hostApiFunctions(JSON.stringify(earlier)), {
    message: "packages/native/host_api.json: the host API declaration holds the lists core, diagnostics, records, constants, where it holds exactly core, diagnostics, records, constants, linux",
  });
  assert.throws(() => hostApiFunctions(JSON.stringify({ ...declaration, darwin: [] })), {
    message: "packages/native/host_api.json: the host API declaration holds the lists core, diagnostics, records, constants, linux, darwin, where it holds exactly core, diagnostics, records, constants, linux",
  });
  assert.throws(() => hostApiFunctions(JSON.stringify({ ...declaration, linux: "main_sp_b" })),
    { message: "packages/native/host_api.json: the list linux is no list of names" });
  assert.throws(() => hostApiFunctions(JSON.stringify({ ...declaration, linux: [...linux, "main_sp_a"] })),
    { message: "packages/native/host_api.json: main_sp_a is in the list core and in the list linux" });
  assert.throws(() => hostApiFunctions("[]"), { message: "packages/native/host_api.json: the host API declaration is no object" });
});

test("a host API declaration is read whole with the lists that its reader names", { timeout: 1000 }, () => {
  const lists = ["core", "diagnostics", "records", "constants"];
  const declaration = { core: ["sp_host_test_read"], diagnostics: [], records: ["sp_test_counts"], constants: ["SP_TEST_A"] };
  const path = "packages/native/tests/platform/darwin/support/host_test_api.json";
  assert.deepEqual(hostApiDeclaration(JSON.stringify(declaration), path, lists), declaration);
  const tracked = JSON.parse(readFileSync(join(root, path), "utf8"));
  assert.deepEqual(hostApiDeclaration(JSON.stringify(tracked), path, lists), tracked);
  assert.ok(hostApiDeclaration(readFileSync(join(root, "packages/native/host_api.json"), "utf8")).linux.includes("main_sp_window_observe_scale"),
    "the reader takes the lists of host_api.json when it names none");
  assert.throws(() => hostApiDeclaration(JSON.stringify({ ...declaration, linux: [] }), path, lists), {
    message: `${path}: the host API declaration holds the lists core, diagnostics, records, constants, linux, where it holds exactly core, diagnostics, records, constants`,
  });
  assert.throws(() => hostApiDeclaration(JSON.stringify({ ...declaration, records: [{ name: "sp_test_counts" }] }), path, lists),
    { message: `${path}: the list records is no list of names` });
  assert.throws(() => hostApiDeclaration(JSON.stringify({ ...declaration, constants: ["SP_TEST_A", "SP_TEST_A"] }), path, lists),
    { message: `${path}: SP_TEST_A is twice in the list constants` });
  assert.throws(() => hostApiDeclaration("{", path, lists), { message: /^packages\/native\/tests\/platform\/darwin\/support\/host_test_api\.json: the host API declaration is no JSON: / });
});
