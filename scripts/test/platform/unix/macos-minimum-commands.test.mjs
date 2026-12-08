// Checks that every Go and Rust command of the make targets compiles and links for the one macOS minimum that `MACOS_MINIMUM` of the
// Makefile declares (docs/spec/hosts.md#packagesnative). The make file of macOS finds cargo with `command -v` of sh while make reads it,
// which the make of Windows does not run, so a Cargo command of macOS that make prints on Windows names no program. Its folder declares
// this test for macOS and Linux.
import assert from "node:assert/strict";
import test from "node:test";
import { cgoFreeTargets, commandsOf, makeTargets, missing, PROBE, recipeDeployment } from "../../support/macos-minimum-commands.mjs";

test("every Go and Rust command of a make target compiles and links for the declared macOS minimum", { timeout: 300000 }, () => {
  const targets = makeTargets();
  const failures = [];
  const seen = new Set();
  const exported = recipeDeployment([`MACOS_MINIMUM=${PROBE}`]);
  const cgoFree = cgoFreeTargets();
  for (const target of targets) {
    for (const line of commandsOf(target, targets, [`MACOS_MINIMUM=${PROBE}`])) {
      const { uses, absent } = missing(line, PROBE, { exported, cgoFree: cgoFree.has(target) });
      if (uses.go) seen.add(`${target} go`);
      if (uses.rust) seen.add(`${target} rust`);
      if (absent.length > 0) failures.push(`${target}: ${line.trim()}\n    lacks ${absent.join(", ")}`);
      // A Cargo command takes the exported deployment target and sets no variable before itself, which cmd.exe would not run.
      if (uses.rust && !uses.go && /(?:^|[\s;&|(@])MACOSX_DEPLOYMENT_TARGET=/.test(line)) {
        failures.push(`${target}: ${line.trim()}\n    sets MACOSX_DEPLOYMENT_TARGET before its command`);
      }
    }
  }
  // The expansion reads the commands: the application builds, the host contract run and the language cases run Go and Rust.
  for (const entry of ["build-wailsv3 go", "build-mygo go", "build-tauriv2 rust", "test-hosts go", "test-hosts rust", "test-mygo go", "repeat-go go", "repeat-rust rust", "test-language rust"]) {
    assert.ok(seen.has(entry), `the expansion found no command of ${entry}: ${[...seen].join(", ")}`);
  }
  assert.deepEqual(failures, [], `commands that do not apply MACOS_MINIMUM=${PROBE}:\n${failures.join("\n")}`);
});
