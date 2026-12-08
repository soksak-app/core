// The build scripts of the fixture sidecars of e2e/fixtures/sidecars, which the os of each package.json declares for macOS and Linux and
// which are commands of sh. Its folder declares this test for macOS and Linux.
import assert from "node:assert/strict";
import test from "node:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, relative } from "node:path";

import { nodeProgramCommand } from "@soksak/window-check/platform/platform.mjs";
import { currentSystem } from "../../../platform/platform.js";
import { FIXTURES, fixtureSources } from "../../../fixture-registry.mjs";

/** The file and arguments of `pnpm run build` in `dir` (docs/spec/verification.md#node-programs). */
function pnpmBuild(dir) {
  const pnpm = nodeProgramCommand("pnpm", ["--dir", dir, "run", "build"]);
  return [pnpm.file, pnpm.args];
}

/** The fixture sidecars whose package.json names the system that runs the tests (docs/spec/plugin-processes.md#verification-boundaries). */
const systemSidecars = () => fixtureSources().sidecars.filter((dir) => JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).os.includes(currentSystem()));

// A fixture sidecar that is a Go module outside go.work is built by its own build script, which make build-fixture-registry runs in the
// folder of the sidecar; inside this repository the go command then reads go.work and refuses a module that the workspace does not list.
test("the build script of each Go fixture sidecar outside go.work builds the executable that its sidecar.json declares", { timeout: 300000 }, () => {
  const goWork = readFileSync(join(FIXTURES, "..", "..", "go.work"), "utf8");
  const goSidecars = systemSidecars().filter((dir) => existsSync(join(dir, "go.mod")) && !goWork.includes(`./${relative(join(FIXTURES, "..", ".."), dir)}`));
  assert.ok(goSidecars.length > 0, "e2e/fixtures/sidecars holds no Go module");
  for (const dir of goSidecars) {
    const run = spawnSync(...pnpmBuild(dir), { encoding: "utf8" });
    assert.equal(run.status, 0, `${relative(FIXTURES, dir)}: the build script failed: ${run.stderr.trim()}`);
    const { executable } = JSON.parse(readFileSync(join(dir, "sidecar.json"), "utf8"));
    assert.ok(existsSync(join(dir, executable)), `${relative(FIXTURES, dir)}: the build made no ${executable}`);
  }
});

// cargo writes the executable into the target folder that CARGO_TARGET_DIR or the cargo configuration names, and only without them
// into target/ of the workspace, so the build script of a Rust fixture sidecar copies it from the folder that cargo metadata reports.
test("the build script of each Rust fixture sidecar of this system copies the executable from the target folder that cargo reports", { timeout: 600000 }, (t) => {
  const system = currentSystem();
  const rustSidecars = systemSidecars().filter((dir) => existsSync(join(dir, "Cargo.toml")));
  assert.ok(rustSidecars.length > 0, `e2e/fixtures/sidecars holds no Rust sidecar for ${system}`);
  // A run that declares its target folder builds there; any other run builds in a disposable folder outside every fixture folder.
  let targetDir = process.env.CARGO_TARGET_DIR;
  if (!targetDir) {
    targetDir = mkdtempSync(join(tmpdir(), "fixture-sidecar-target-"));
    t.after(() => rmSync(targetDir, { recursive: true, force: true }));
  }
  for (const dir of rustSidecars) {
    const { executable } = JSON.parse(readFileSync(join(dir, "sidecar.json"), "utf8"));
    rmSync(join(dir, executable), { force: true });
    const run = spawnSync(...pnpmBuild(dir), { encoding: "utf8", env: { ...process.env, CARGO_TARGET_DIR: targetDir } });
    assert.equal(run.status, 0, `${relative(FIXTURES, dir)}: the build script failed: ${run.stderr.trim()}`);
    const built = join(targetDir, "release", basename(executable));
    assert.ok(readFileSync(join(dir, executable)).equals(readFileSync(built)), `${relative(FIXTURES, dir)}: ${executable} differs from ${built}`);
  }
});
