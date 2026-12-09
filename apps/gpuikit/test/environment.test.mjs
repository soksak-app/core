import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { validateEnvironment } from "@soksak/plugin-api";

const environment = JSON.parse(readFileSync(new URL("../environment.json", import.meta.url), "utf8"));
const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));

test("environment.json satisfies the environment format and names no runtime, because no page runs the workbench", () => {
  assert.equal(validateEnvironment(environment), environment);
  assert.equal(environment.runtime, undefined);
  assert.equal(existsSync(new URL("../runtime", import.meta.url)), false);
});

test("the environment lists no plugins; the configuration directory installs them", () => {
  assert.equal(environment.plugins, undefined);
  assert.deepEqual(Object.keys(pkg.dependencies).filter((name) => /^@soksak\/plugin-/.test(name)), []);
});
