// The projects-switch cases run one test per process. A page of the workbench is one module realm, so module state of a page start
// (the settings of the window, the policy of the event log, the trace report) lasts for the realm: the cases of one file would start
// the second test on the state of the first. Each test runs in its own realm, which is the realm of a new page; the cases are in
// projects-switch.cases.mjs and each child process selects one of them by its exact name.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const cases = new URL("./projects-switch.cases.mjs", import.meta.url);
// The names of the tests of the cases file, in its order: each test declaration starts its line with the name in double quotes.
const names = [...readFileSync(cases, "utf8").matchAll(/^test\("((?:[^"\\]|\\.)*)"/gm)].map((match) => JSON.parse(`"${match[1]}"`));
assert.ok(names.length > 0, "projects-switch.cases.mjs declares no tests");
// The child is a test run of its own: the variable that marks this run as a test run of the parent is removed, or the child skips its file.
const childEnvironment = () => {
  const { NODE_TEST_CONTEXT, ...rest } = process.env;
  return rest;
};
const escape = (name) => name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

for (const name of names) {
  test(name, { timeout: 120000 }, () => {
    const child = spawnSync(process.execPath, ["--test", "--test-timeout=120000", `--test-name-pattern=^${escape(name)}$`, cases.pathname], { encoding: "utf8", env: childEnvironment() });
    const output = `${child.stdout}${child.stderr}`;
    assert.equal(child.status, 0, `${name} failed in its own realm:\n${output.slice(-4000)}`);
    // A pattern that selects no test passes with no test run, so the child must report exactly one passing test.
    assert.match(output, /^(?:ℹ|#) pass 1$/m, `${name} selected no test in its own realm`);
  });
}
