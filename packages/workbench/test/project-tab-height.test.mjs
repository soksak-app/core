// A project tab of the top bar is the design tab of 22px high (settings-36 11.html, .ptab), declared as the chrome metric project-chip-h.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the project tab of the top bar is 22px high, the design height", () => {
  assert.equal(declared["project-chip-h"], "22px");
});
