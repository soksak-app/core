// The built sok of the tests (testing/sok-build.js): the build runs when the module loads, before any test of the file starts, so a
// check with a short time limit that connects through sok does not spend its limit on the go build and the first start of sok.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { basename } from "node:path";
import { builtSok } from "@soksak/client/testing/sok-build";

test("the first test that asks for the built sok gets it without waiting for its build", { timeout: 5000 }, () => {
  const start = performance.now();
  const program = builtSok();
  const took = performance.now() - start;
  assert.ok(existsSync(program), `no built sok at ${program}`);
  assert.ok(took < 50, `the first builtSok() inside a test took ${took.toFixed(1)} ms, the time of a build`);
});

// Windows runs a file only by an extension of PATHEXT, and go build -o writes the name that it gets, so the built sok carries the
// suffix of executables that Go names for the system (go env GOEXE): `.exe` on Windows and none on macOS and Linux.
test("the built sok has the name sok with the executable suffix of Go on the system", { timeout: 5000 }, () => {
  const suffix = execFileSync("go", ["env", "GOEXE"], { encoding: "utf8" }).trim();
  assert.equal(basename(builtSok()), `sok${suffix}`);
});
