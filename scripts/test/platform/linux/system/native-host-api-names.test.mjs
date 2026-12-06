// The native Makefile writes the names of the host API declaration, which the export test of the Linux library reads
// (host_api_symbols_test), through the reader of scripts/host-api-declaration.mjs, so a declaration of another form fails the
// build and leaves no names file. The Linux rules of the Makefile run only on Linux, where pkg-config finds the packages of the
// Linux layer.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../../../../", import.meta.url));

// A checkout with the Makefile of the package and its make files of each system, the make file that selects them, the declaration
// of the test and the scripts of the repository.
function writeNames(t, declaration) {
  const checkout = realpathSync(mkdtempSync(join(tmpdir(), "soksak-host-api-names-")));
  t.after(() => rmSync(checkout, { recursive: true, force: true }));
  const folder = join(checkout, "packages/native");
  mkdirSync(folder, { recursive: true });
  copyFileSync(join(REPOSITORY, "Makefile"), join(checkout, "Makefile"));
  copyFileSync(join(REPOSITORY, "packages/native/Makefile"), join(folder, "Makefile"));
  cpSync(join(REPOSITORY, "packages/native/make"), join(folder, "make"), { recursive: true });
  cpSync(join(REPOSITORY, "make/platform/platform.mk"), join(checkout, "make/platform/platform.mk"));
  symlinkSync(join(REPOSITORY, "scripts"), join(checkout, "scripts"));
  writeFileSync(join(folder, "host_api.json"), JSON.stringify(declaration));
  const names = join(folder, "build/linux/host_api_names.txt");
  const result = spawnSync("make", ["-C", folder, names], { encoding: "utf8" });
  return { folder, names, result };
}

test("the names file holds the functions of the host API declaration", { timeout: 30000 }, (t) => {
  const { names, result } = writeNames(t, { core: ["sp_a"], diagnostics: ["sp_b"], records: ["sp_record"], constants: ["SP_C"], linux: ["sp_d"] });
  assert.equal(result.status, 0, `${result.stdout}${result.stderr}`);
  assert.equal(readFileSync(names, "utf8"), "sp_a\nsp_b\nsp_d\n");
});

test("a host API declaration of another form fails the names file", { timeout: 30000 }, (t) => {
  const declaration = { core: ["sp_a"], diagnostics: [], records: [], constants: [], linux: ["sp_d"] };
  const cases = [
    [{ ...declaration, darwin: [] }, "the host API declaration holds the lists core, diagnostics, records, constants, linux, darwin, where it holds exactly core, diagnostics, records, constants, linux"],
    [{ ...declaration, linux: [7] }, "the list linux is no list of names"],
    [{ ...declaration, linux: ["sp_a"] }, "sp_a is in the list core and in the list linux"],
  ];
  for (const [value, message] of cases) {
    const { folder, names, result } = writeNames(t, value);
    assert.notEqual(result.status, 0, `${JSON.stringify(value)}: ${result.stdout}${result.stderr}`);
    assert.ok(result.stderr.includes(`${join(folder, "host_api.json")}: ${message}\n`), result.stderr);
    assert.equal(existsSync(names), false, `${names} remains after a refused declaration`);
  }
});
