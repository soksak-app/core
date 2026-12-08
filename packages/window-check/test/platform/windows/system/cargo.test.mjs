// The cargo that cargoCommand resolves on Windows (cargo.mjs): rustup installs cargo as the program file cargo.exe, and the command
// processor finds a program by a name with an extension of PATHEXT (F2008).
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { cargoCommand } from "../../../../cargo.mjs";

const PATHEXT = ".COM;.EXE;.BAT;.CMD";

/** A new folder that holds the empty files `files`, each a path in the folder. */
function folder(t, files) {
  const path = mkdtempSync(join(tmpdir(), "window-check-cargo-"));
  t.after(() => rmSync(path, { recursive: true, force: true }));
  for (const file of files) {
    mkdirSync(join(path, file, ".."), { recursive: true });
    writeFileSync(join(path, file), "");
  }
  return path;
}

test("on Windows the cargo of the cargo folder of rustup is cargo.exe of .cargo/bin of HOME", (t) => {
  const home = folder(t, [".cargo/bin/cargo.exe"]);
  assert.equal(cargoCommand({ HOME: home, PATH: "", PATHEXT }), join(home, ".cargo", "bin", "cargo.exe"));
});

test("on Windows the cargo of PATH is found in an environment object that names the search path Path, as process.env does", (t) => {
  const programs = folder(t, ["bin/cargo.exe"]);
  const home = folder(t, []);
  assert.equal(cargoCommand({ HOME: home, Path: join(programs, "bin"), PathExt: PATHEXT }), join(programs, "bin", "cargo.exe"));
});

test("on Windows the cargo of PATH is the first cargo with an extension of PATHEXT in a folder of PATH", (t) => {
  const programs = folder(t, ["first/cargo", "second/cargo.exe"]);
  const home = folder(t, []);
  assert.equal(cargoCommand({ HOME: home, PATH: `${join(programs, "first")};${join(programs, "second")}`, PATHEXT }),
    join(programs, "second", "cargo.exe"));
});
