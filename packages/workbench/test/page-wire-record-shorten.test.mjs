// A recording never shortens a case that the same run already recorded. The tests of one file that select the same case each write it, so
// a later test that records fewer calls would overwrite the calls of an earlier one (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const CASE = "host-chrome-presentation";

// The child is a separate run: the test context of this run is not passed on, so the child runs its own tests.
const childEnvironment = () => {
  const { NODE_TEST_CONTEXT, ...rest } = process.env;
  return rest;
};
const file = fileURLToPath(new URL(`../../../docs/spec/cases/page-wire/${CASE}.json`, import.meta.url));

test("a recording of a case selected by several tests of one file keeps every step that the run recorded", () => {
  const before = readFileSync(file, "utf8");
  try {
    // The child run records the case from each test that selects it; a refused shortening fails that test, and the run ends with a failure.
    try {
      execFileSync(process.execPath, ["--test", "--test-timeout=60000", "test/host-chrome.test.mjs"], {
        cwd: fileURLToPath(new URL("..", import.meta.url)),
        env: { ...childEnvironment(), PAGE_WIRE_RECORD: CASE },
        stdio: "pipe",
      });
    } catch {
      // A failed test of the child run is reported through the refused shortening below.
    }
    const after = JSON.parse(readFileSync(file, "utf8"));
    assert.equal(after.steps.length >= JSON.parse(before).steps.length, true,
      `${CASE} was shortened from ${JSON.parse(before).steps.length} to ${after.steps.length} steps by one recording run`);
  } finally {
    writeFileSync(file, before);
  }
});
