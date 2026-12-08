// Verifies that the make files of macOS and Linux find cargo: GNU Make 3.81, the make of macOS, runs a recipe line without shell
// characters itself and looks its program up in the PATH that make started with, so CARGO names cargo on the PATH or in the cargo
// folder of rustup ($CARGO_HOME/bin, ~/.cargo/bin when CARGO_HOME is not set). The cases start /usr/bin/make with the PATH /usr/bin:/bin
// and link cargo into a cargo folder of HOME, which a Windows computer does not have. Its folder declares this test for macOS and Linux.
import test from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { execFileSync, spawnSync } from "node:child_process";

const root = resolve(import.meta.dirname, "../../../..");
// The PATH of a shell that did not read the profile, which adds the cargo folder of rustup.
const BARE_PATH = "/usr/bin:/bin";

// The cargo of the toolchain that rustup selects. A test links this real executable into the cargo folder that it names.
// rustup is found as the Makefile finds cargo: on the PATH with $CARGO_HOME/bin (~/.cargo/bin when CARGO_HOME is not set) in
// front, because the rustup installer puts it in that folder, which a shell may leave off its PATH, and a package manager puts
// it in a folder of the PATH.
function realCargo() {
  const cargoBin = join(process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "bin");
  return execFileSync("rustup", ["which", "cargo"], { encoding: "utf8", env: { ...process.env, PATH: `${cargoBin}:${process.env.PATH}` } }).trim();
}

// Runs make with only HOME, the bare PATH and, when given, CARGO_HOME in its environment, so no variable of the environment of
// the test (CARGO, CARGO_HOME, MAKEFLAGS) reaches it.
function make({ home, cargoHome }, makefiles, target) {
  return spawnSync("/usr/bin/make", [...makefiles.flatMap((file) => ["-f", file]), target], {
    cwd: root, encoding: "utf8", timeout: 60000,
    env: { HOME: home, PATH: BARE_PATH, ...(cargoHome === undefined ? {} : { CARGO_HOME: cargoHome }) },
  });
}

// A make file that runs $(CARGO) --version on a recipe line without shell characters.
function cargoProbe(t) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-make-cargo-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const probe = join(folder, "probe.mk");
  writeFileSync(probe, "probe-cargo:\n\t$(CARGO) --version\n");
  return { folder, probe };
}

test("a recipe line without shell characters runs CARGO when the PATH of make holds no cargo folder", (t) => {
  // rustup installs cargo in $CARGO_HOME/bin, which is ~/.cargo/bin when CARGO_HOME is not set; the cargo folder of HOME holds
  // the real cargo of the toolchain.
  const { folder, probe } = cargoProbe(t);
  const home = join(folder, "home");
  mkdirSync(join(home, ".cargo", "bin"), { recursive: true });
  const cargo = realCargo();
  symlinkSync(cargo, join(home, ".cargo", "bin", "cargo"));
  const version = execFileSync(cargo, ["--version"], { encoding: "utf8" }).trim();
  const result = make({ home }, ["Makefile", probe], "probe-cargo");
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.ok(result.stdout.split("\n").includes(version), result.stdout + result.stderr);
});

test("a recipe line runs the cargo of CARGO_HOME when CARGO_HOME is not the cargo folder of HOME", (t) => {
  // A hosted runner sets CARGO_HOME to a folder outside HOME; the cargo folder there holds the real cargo of the toolchain.
  const { folder, probe } = cargoProbe(t);
  const cargoHome = join(folder, "cargo-home");
  mkdirSync(join(cargoHome, "bin"), { recursive: true });
  const cargo = realCargo();
  symlinkSync(cargo, join(cargoHome, "bin", "cargo"));
  const version = execFileSync(cargo, ["--version"], { encoding: "utf8" }).trim();
  const result = make({ home: "/nonexistent", cargoHome }, ["Makefile", probe], "probe-cargo");
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.ok(result.stdout.split("\n").includes(version), result.stdout + result.stderr);
});

test("check-cargo stops with a message when neither the PATH of make nor the cargo folder of HOME holds cargo", () => {
  const result = make({ home: "/nonexistent" }, ["Makefile"], "check-cargo");
  assert.notEqual(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stderr, /cargo is on neither PATH nor \/nonexistent\/\.cargo\/bin; rustup installs it there/, result.stderr);
});
