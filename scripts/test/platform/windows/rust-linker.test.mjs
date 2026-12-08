// The Rust builds of the repository link with rust-lld on Windows (docs/spec/verification.md#ci-and-release-ownership): link.exe of
// MSVC starts the telemetry server VCTIP.EXE whenever the Visual Studio setting of the machine allows it, which outlives the build.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";

const ROOT = fileURLToPath(new URL("../../../../", import.meta.url));
const FIXTURE = join(ROOT, "scripts/test/fixtures/host-contract-rust");

/** The rustc commands of a verbose cargo build of the fixture package in the folder, which link its binary. */
function linkCommands(t, cwd) {
  const target = mkdtempSync(join(tmpdir(), "rust-linker-target-"));
  t.after(() => rmSync(target, { recursive: true, force: true }));
  const build = spawnSync(cargoCommand(), ["build", "--locked", "-v", "--bin", "sok-probe"], {
    cwd, encoding: "utf8", env: { ...process.env, CARGO_TARGET_DIR: target },
  });
  assert.equal(build.status, 0, build.stderr);
  return build.stderr.split(/\r?\n/).filter((line) => line.includes("Running") && line.includes("--crate-name sok_probe"));
}

test("a Rust build of a package of the repository links with rust-lld", { timeout: 120_000 }, (t) => {
  const commands = linkCommands(t, FIXTURE);
  assert.equal(commands.length, 1, "the build compiled the binary sok-probe once");
  assert.match(commands[0], /-C linker=rust-lld/);
});
