// The mechanical tie of the installed format number: every spec, test and fixture mention of the format of
// plugins/installed.json matches the number the reader requires (docs/spec/installation.md#stored-data-formats).
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { urlPath } from "../url-path.mjs";

const ROOT = urlPath(new URL("../..", import.meta.url));

const installedFormat = Number(/const InstalledFormat = (\d+)/.exec(readFileSync(join(ROOT, "packages/sok/go/src/install.go"), "utf8"))[1]);
const projectsFormat = Number(/\tprojectsFormat = (\d+)/.exec(readFileSync(join(ROOT, "packages/host/go/src/workspace.go"), "utf8"))[1]);
const registryFormat = Number(/const RegistryIndexFormat = (\d+)/.exec(readFileSync(join(ROOT, "packages/sok/go/src/install.go"), "utf8"))[1]);
const installedFormatRust = Number(/pub const INSTALLED_FORMAT: u64 = (\d+)/.exec(readFileSync(join(ROOT, "packages/sok/rust/src/install.rs"), "utf8"))[1]);

test("both command lines require the same installed format number", () => {
  assert.equal(installedFormatRust, installedFormat);
});

test("every spec mention of the installed format number matches the reader", () => {
  const findings = [];
  for (const dir of ["docs/spec", "docs/operations", "docs/plans"]) {
    for (const name of readdirSync(join(ROOT, dir))) {
      if (!name.endsWith(".md") && !name.endsWith(".ko.md")) continue;
      const text = readFileSync(join(ROOT, dir, name), "utf8");
      for (const match of text.matchAll(/format must be (\d)|`format` (?:is not|이 아닌) (\d)|has `format` (\d)|`format` (\d+)과|format` (\d+)은/g)) {
        const found = Number(match.slice(1).find((group) => group !== undefined));
        // The legitimate mentions are the refused format 1 and format 2 forms, the current form of the installation state and
        // of projects.json, and the form one below each (docs/spec/installation.md#stored-data-formats).
        const allowed = new Set([1, 2, installedFormat - 1, installedFormat, projectsFormat - 1, projectsFormat]);
        if (!allowed.has(found)) findings.push(`${dir}/${name}: format ${found}`);
      }
    }
  }
  assert.deepEqual(findings, []);
});

test("the stored fixtures of the tests name the current form or the released form one below", () => {
  const findings = [];
  const files = [
    "packages/sok/go/tests/install_test.go",
    "packages/sok/go/tests/plugins_test.go",
    "packages/sok/go/tests/plugin_catalog_test.go",
    "packages/sok/go/tests/replay_test.go",
    "packages/sok/rust/tests/install_test.rs",
    "packages/sok/rust/tests/plugins_test.rs",
    "packages/sok/rust/tests/plugin_catalog_test.rs",
    "packages/sok/rust/tests/replay_test.rs",
  ];
  for (const file of files) {
    const text = readFileSync(join(ROOT, file), "utf8");
    for (const [, line, number] of text.matchAll(/^(.*"format":\s*(\d+).*)$/gm)) {
      // The refused forms 1 and 2, the current form of the installed state, the form one below it, the current form of the registry
      // index (RegistryIndexFormat) and the above-chain form 9 are the forms the tests may store.
      const allowed = new Set([1, 2, installedFormat - 1, installedFormat, registryFormat, 9]);
      if (!allowed.has(Number(number))) findings.push(`${file}: format ${number}`);
    }
  }
  assert.deepEqual(findings, []);
});
