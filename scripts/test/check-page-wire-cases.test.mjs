import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

const script = fileURLToPath(new URL("../check-page-wire-cases.mjs", import.meta.url));
const fixtures = fileURLToPath(new URL("./fixtures/page-wire-cases", import.meta.url));

const check = (repository) => spawnSync(process.execPath, [script, repository], { encoding: "utf8" });

test("a case name that two test scopes select fails and names both scopes", () => {
  const result = check(`${fixtures}/shared`);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /shared-case is selected by 2 scopes/);
  assert.match(result.stderr, /packages\/app\/test\/first\.test\.mjs :: the first test selects the case/);
  assert.match(result.stderr, /packages\/app\/test\/second\.test\.mjs :: the second test selects the same case/);
});

test("case names that each test scope selects once pass", () => {
  const result = check(`${fixtures}/distinct`);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /Page-wire case checks passed: 2 case names/);
});
