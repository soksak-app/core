// The built sok of the tests (testing/sok-build.js): the build runs when the module loads, before any test of the file starts, so a
// check with a short time limit that connects through sok does not spend its limit on the go build and the first start of sok.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { builtSok } from "@soksak/client/testing/sok-build";

test("the first test that asks for the built sok gets it without waiting for its build", { timeout: 5000 }, () => {
  const start = performance.now();
  const program = builtSok();
  const took = performance.now() - start;
  assert.ok(existsSync(program), `no built sok at ${program}`);
  assert.ok(took < 50, `the first builtSok() inside a test took ${took.toFixed(1)} ms, the time of a build`);
});
