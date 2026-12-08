// The variables of an environment object on Windows (docs/spec/verification.md#node-programs): Windows reads the name of a variable
// without regard to case, and a plain object made from process.env holds the search path under the key Path.
import assert from "node:assert/strict";
import test from "node:test";
import { environmentValue } from "../../../platform/windows/node-programs.mjs";

test("on Windows a variable of an environment object is read without regard to the case of its name", () => {
  assert.equal(environmentValue({ Path: "C:\\bin" }, "PATH"), "C:\\bin");
  assert.equal(environmentValue({ PATHEXT: ".EXE" }, "PathExt"), ".EXE");
  assert.equal(environmentValue({ Path: "C:\\bin", PATH: "C:\\bin" }, "PATH"), "C:\\bin");
  assert.equal(environmentValue({ Other: "x" }, "PATH"), undefined);
});

test("on Windows two names of one variable with different values are an error that names both", () => {
  assert.throws(() => environmentValue({ Path: "C:\\bin", PATH: "D:\\bin" }, "PATH"),
    /^Error: the environment holds the variable PATH as Path and as PATH with different values$/);
});
