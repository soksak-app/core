// Runs the preparation and the installation of a Windows application folder against a disposable folder, with a process that the
// test starts from it and ends. The platform is passed to each operation, so the owner runs on any system that has a process table.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { RELEASE } from "../../../check-versions.mjs";
import { installFolder, prepareFolder, stagingFolder } from "../../../platform/windows/prepare-app-folder.mjs";

const prepare = (folder, application, options = {}) => prepareFolder(folder, application, { ...options, platform: "win32" });
const install = (folder) => installFolder(folder, { platform: "win32" });

/** A new folder that the test removes when it ends, with the folder `pages` that stands for the pages of an application. */
function workFolder(t) {
  const temporary = realpathSync.native(mkdtempSync(join(tmpdir(), "soksak-windows-folder-preparation-")));
  t.after(() => rmSync(temporary, { recursive: true, force: true }));
  const pages = join(temporary, "pages");
  mkdirSync(join(pages, "page"), { recursive: true });
  writeFileSync(join(pages, "page", "index.html"), "<!doctype html>\n");
  return { temporary, pages, folder: join(temporary, "tauriv2", "soksak") };
}

test("Windows folder preparation refuses a folder that a process executes from and changes nothing", { timeout: 10000 }, async (t) => {
  const { folder } = workFolder(t);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "sok.exe"), "earlier\n");
  // A copy of the Node executable that waits, as the folder preparation test of Linux starts. Windows removes no file of a running
  // executable, so the test ends the process before the folder is removed.
  const running = join(folder, "sok-tauriv2.exe");
  copyFileSync(process.execPath, running);
  const child = spawn(running, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
  const exited = once(child, "exit");
  try {
    await once(child, "spawn");
    for (const operation of [() => prepare(folder, "tauriv2"), () => install(folder)]) {
      assert.throws(operation, (error) => {
        assert.equal(error.message, `refusing to replace the application folder ${folder}: process PID ${child.pid} is executing from it`);
        return true;
      });
    }
    assert.equal(readFileSync(join(folder, "sok.exe"), "utf8"), "earlier\n");
    assert.ok(!existsSync(stagingFolder(folder)), "a refused preparation created the staging folder");
  } finally {
    child.kill();
    await exited;
  }
});

test("Windows folder preparation writes the staging folder anew with the version and the pages, and installation replaces the folder", { timeout: 10000 }, (t) => {
  const { pages, folder } = workFolder(t);
  const staging = stagingFolder(folder);
  assert.equal(staging, join(dirname(folder), ".staging", "soksak"));
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "earlier"), "the earlier folder\n");
  mkdirSync(staging, { recursive: true });
  writeFileSync(join(staging, "stale"), "an earlier staging folder\n");
  assert.equal(prepare(folder, "tauriv2"), staging);
  assert.deepEqual(readdirSync(staging), ["version"]);
  assert.equal(readFileSync(join(staging, "version"), "utf8"), `${RELEASE}\n`);
  // A version file without the version and one newline does not verify, and the folder stays.
  writeFileSync(join(staging, "version"), "0.0.1");
  assert.throws(() => install(folder), (error) => {
    assert.equal(error.message, `refusing to install ${staging} at ${folder}: the application folder ${staging} does not verify: `
      + `${join(staging, "version")}: the version file must hold the version and one newline, found "0.0.1"`);
    return true;
  });
  writeFileSync(join(staging, "version"), `${RELEASE}\n`);
  assert.deepEqual(readdirSync(folder), ["earlier"]);
  // A staging folder without the executables does not verify, and the folder stays.
  assert.throws(() => install(folder), (error) => {
    assert.equal(error.message, `refusing to install ${staging} at ${folder}: the application folder ${staging} does not verify: `
      + "the application folder holds [], not one executable sok-<host>.exe");
    return true;
  });
  assert.deepEqual(readdirSync(folder), ["earlier"]);
  // An executable without the suffix of Windows does not verify, and neither does a folder without sok.exe.
  writeFileSync(join(staging, "sok-tauriv2"), "executable\n");
  assert.throws(() => install(folder), /the application folder holds \["sok-tauriv2"\], not one executable sok-<host>\.exe$/);
  rmSync(join(staging, "sok-tauriv2"));
  writeFileSync(join(staging, "sok-tauriv2.exe"), "executable\n");
  assert.throws(() => install(folder), /sok\.exe is not a regular file$/);
  writeFileSync(join(staging, "sok.exe"), "command line\n");
  install(folder);
  assert.deepEqual(readdirSync(folder).sort(), ["sok-tauriv2.exe", "sok.exe", "version"]);
  assert.deepEqual(readdirSync(dirname(staging)), []);
  // A folder that does not exist yet is installed as well, with the pages of an application that reads them beside its executable.
  const other = join(dirname(dirname(folder)), "gpuikit", "soksak");
  prepare(other, "gpuikit", { frontend: pages });
  writeFileSync(join(stagingFolder(other), "sok-gpuikit.exe"), "executable\n");
  writeFileSync(join(stagingFolder(other), "sok.exe"), "command line\n");
  install(other);
  assert.deepEqual(readdirSync(other).sort(), ["frontend", "sok-gpuikit.exe", "sok.exe", "version"]);
  assert.equal(readFileSync(join(other, "frontend", "page", "index.html"), "utf8"), "<!doctype html>\n");
});

test("Windows folder preparation names an unknown application, a missing pages folder and another platform", { timeout: 10000 }, (t) => {
  const { temporary, folder } = workFolder(t);
  assert.throws(() => prepare(folder, "other"), /^Error: unknown application "other"$/);
  const missing = join(temporary, "missing");
  assert.throws(() => prepare(folder, "gpuikit", { frontend: missing }), (error) => {
    assert.equal(error.message, `the pages folder ${missing} is no folder`);
    return true;
  });
  assert.throws(() => prepareFolder(folder, "tauriv2", { platform: "linux" }),
    /^Error: Windows application folder preparation is not implemented on linux$/);
  assert.throws(() => installFolder(folder, { platform: "linux" }),
    /^Error: Windows application folder installation is not implemented on linux$/);
  assert.ok(!existsSync(stagingFolder(folder)), "a refused preparation created the staging folder");
});
