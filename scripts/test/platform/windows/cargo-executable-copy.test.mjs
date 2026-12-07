// Runs the copy of an executable that cargo built with the cargo of the toolchain, whose metadata names a target folder outside the
// checkout through CARGO_TARGET_DIR, as a recipe of the make file of Windows copies it (make/platform/windows/windows.mk).
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { cargoTargetFolder, copyCargoExecutable } from "../../../platform/windows/copy-cargo-executable.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../../..");

test("the copy takes the executable from the target folder that cargo metadata reports", { timeout: 60000 }, (t) => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-cargo-executable-copy-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const target = join(folder, "elsewhere");
  mkdirSync(join(target, "debug"), { recursive: true });
  writeFileSync(join(target, "debug", "sok-probe.exe"), "built by cargo\n");
  const env = { ...process.env, CARGO_TARGET_DIR: target };
  assert.equal(cargoTargetFolder({ cwd: ROOT, env }), target);
  const copied = join(folder, "copied.exe");
  copyCargoExecutable("sok-probe.exe", "debug", copied, { cwd: ROOT, env });
  assert.equal(readFileSync(copied, "utf8"), "built by cargo\n");
  // An executable that cargo did not build is an error, and the copy writes nothing.
  const absent = join(folder, "absent.exe");
  assert.throws(() => copyCargoExecutable("sok-absent.exe", "debug", absent, { cwd: ROOT, env }), { code: "ENOENT" });
  assert.ok(!existsSync(absent), "a failed copy wrote the destination");
});
