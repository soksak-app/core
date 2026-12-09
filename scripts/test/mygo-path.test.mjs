// MYGO_PATH builds the Go modules of this repository against a local checkout of the mygo fork without a change of a go.mod
// file: make writes a workspace file under target/ that uses the modules of go.work and replaces mygo with the checkout, and
// gives it to go as GOWORK. A release builds the mygo that the go.mod files name, so every release target refuses MYGO_PATH.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { mygoWork } from "../mygo-path.mjs";

const root = resolve(import.meta.dirname, "../..");

/** A folder that holds a checkout of the module of mygo, removed when the test ends. */
function fork(t) {
  const folder = mkdtempSync(join(tmpdir(), "mygo-fork-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  writeFileSync(join(folder, "go.mod"), "module github.com/egoist/mygo\n\ngo 1.27.3\n");
  return folder;
}

const make = (args) => spawnSync("make", ["-s", "--no-print-directory", ...args], { cwd: root, encoding: "utf8" });

test("the workspace of MYGO_PATH uses the modules of go.work by their absolute folders and replaces mygo with the checkout", () => {
  const work = mygoWork("go 1.27.3\n\nuse (\n\t./apps/mygo\n\t./packages/workbench-mygo\n)\n\n// A comment.\nreplace github.com/soksak-app/core/packages/host/go v0.0.0 => ./packages/host/go\n",
    "/repo", "/fork");
  assert.equal(work, [
    "go 1.27.3",
    "",
    "use (",
    "\t/repo/apps/mygo",
    "\t/repo/packages/workbench-mygo",
    ")",
    "",
    "// A comment.",
    "replace github.com/soksak-app/core/packages/host/go v0.0.0 => /repo/packages/host/go",
    "",
    "// MYGO_PATH: the local checkout of the mygo fork in place of the version that the go.mod files name.",
    "replace github.com/egoist/mygo => /fork",
    "",
  ].join("\n"));
});

test("the workspace of MYGO_PATH refuses a folder that holds no module of mygo", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "mygo-none-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  assert.throws(() => mygoWork("go 1.27.3\n", "/repo", folder, { check: true }), /MYGO_PATH .* holds no go.mod of the module github.com\/egoist\/mygo/);
});

test("make gives go the workspace of MYGO_PATH, which create-mygo-path shows", (t) => {
  const folder = fork(t);
  const shown = make(["create-mygo-path", `MYGO_PATH=${folder}`]);
  assert.equal(shown.status, 0, shown.stderr);
  const work = join(root, "target/mygo-path/go.work");
  assert.equal(shown.stdout, `GOWORK=${work}\nMYGO_PATH=${folder}\n`);
  assert.ok(readFileSync(work, "utf8").includes(`replace github.com/egoist/mygo => ${folder}\n`));
  const plain = make(["create-mygo-path"]);
  assert.equal(plain.stdout, "GOWORK=\nMYGO_PATH=\n");
});

test("every release target refuses MYGO_PATH before it builds", (t) => {
  const folder = fork(t);
  for (const target of ["build-mygo-release", "build-gpuikit-release", "build-wailsv3-release", "build-tauriv2-release", "check-release",
    "check-release-mygo", "check-release-gpuikit", "check-release-wailsv3", "check-release-tauriv2"]) {
    const run = make(["-n", target, `MYGO_PATH=${folder}`]);
    assert.notEqual(run.status, 0, `${target} runs with MYGO_PATH`);
    assert.match(run.stderr, /MYGO_PATH is set: a release builds the mygo that the go.mod files name/, target);
  }
});
