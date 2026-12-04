// Runs the preparation and the installation of a Linux application folder against a disposable folder, with a process that the
// test starts from it and ends. The platform is passed to each operation, so the owner runs on any system that has a process table.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { RELEASE } from "../../../check-versions.mjs";
import { installFolder, prepareFolder, stagingFolder } from "../../../platform/linux/prepare-app-folder.mjs";

const prepare = (folder, application, library) => prepareFolder(folder, application, library, { platform: "linux" });
const install = (folder) => installFolder(folder, { platform: "linux" });

/**
 * A new folder that the test removes when it ends, with a file that stands for the shared object of packages/native and one that
 * stands for its web process extension in the folder web-process/ beside it.
 */
function workFolder(t) {
  const temporary = realpathSync(mkdtempSync(join(tmpdir(), "soksak-folder-preparation-")));
  t.after(() => rmSync(temporary, { recursive: true, force: true }));
  const library = join(temporary, "libsoksak-linux.so");
  writeFileSync(library, "shared object\n");
  mkdirSync(join(temporary, "web-process"));
  writeFileSync(join(temporary, "web-process", "libsoksak-linux-web-process.so"), "web process extension\n");
  return { temporary, library, folder: join(temporary, "tauriv2", "soksak") };
}

/** Writes an executable script `name` into `folder`. */
function executable(folder, name) {
  writeFileSync(join(folder, name), "#!/bin/sh\n");
  chmodSync(join(folder, name), 0o755);
}

test("folder preparation refuses a folder that a process executes from and changes nothing", { timeout: 10000 }, async (t) => {
  const { library, folder } = workFolder(t);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "version"), "0.0.1\n");
  // A copy of the Node executable that waits, as the bundle preparation test of macOS starts.
  const running = join(folder, "sok-tauriv2");
  copyFileSync(process.execPath, running);
  const child = spawn(running, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
  t.after(() => child.kill("SIGKILL"));
  await once(child, "spawn");
  for (const operation of [() => prepare(folder, "tauriv2", library), () => install(folder)]) {
    await assert.rejects(async () => operation(), (error) => {
      assert.equal(error.message, `refusing to replace the application folder ${folder}: process PID ${child.pid} is executing from it`);
      return true;
    });
  }
  assert.equal(readFileSync(join(folder, "version"), "utf8"), "0.0.1\n");
  assert.ok(!existsSync(stagingFolder(folder)), "a refused preparation created the staging folder");
});

test("folder preparation writes the staging folder anew with the version, the shared object and its web process extension, and installation replaces the folder", { timeout: 10000 }, async (t) => {
  const { library, folder } = workFolder(t);
  const staging = stagingFolder(folder);
  assert.equal(staging, join(dirname(folder), ".staging", "soksak"));
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "earlier"), "the earlier folder\n");
  mkdirSync(staging, { recursive: true });
  writeFileSync(join(staging, "stale"), "an earlier staging folder\n");
  assert.equal(prepare(folder, "tauriv2", library), staging);
  assert.deepEqual(readdirSync(staging).sort(), ["libsoksak-linux.so", "version", "web-process"]);
  assert.equal(readFileSync(join(staging, "version"), "utf8"), `${RELEASE}\n`);
  assert.equal(readFileSync(join(staging, "libsoksak-linux.so"), "utf8"), "shared object\n");
  assert.equal(readFileSync(join(staging, "web-process", "libsoksak-linux-web-process.so"), "utf8"), "web process extension\n");
  assert.deepEqual(readdirSync(folder), ["earlier"]);
  // A staging folder without the executables does not verify, and the folder stays.
  await assert.rejects(() => install(folder), (error) => {
    assert.equal(error.message, `refusing to install ${staging} at ${folder}: the application folder ${staging} does not verify: `
      + "the application folder holds 0 executables sok-<host>, not one");
    return true;
  });
  assert.deepEqual(readdirSync(folder), ["earlier"]);
  executable(staging, "sok-tauriv2");
  executable(staging, "sok");
  await install(folder);
  assert.deepEqual(readdirSync(folder).sort(), ["libsoksak-linux.so", "sok", "sok-tauriv2", "version", "web-process"]);
  assert.deepEqual(readdirSync(dirname(staging)), []);
  // A folder that does not exist yet is installed as well.
  const other = join(dirname(dirname(folder)), "mygo", "soksak");
  prepare(other, "mygo", library);
  executable(stagingFolder(other), "sok-mygo");
  executable(stagingFolder(other), "sok");
  await install(other);
  assert.deepEqual(readdirSync(other).sort(), ["libsoksak-linux.so", "sok", "sok-mygo", "version", "web-process"]);
});

test("folder preparation names an unknown application, a missing shared object and another platform", { timeout: 10000 }, (t) => {
  const { library, folder } = workFolder(t);
  assert.throws(() => prepare(folder, "other", library), /^Error: unknown application "other"$/);
  assert.throws(() => prepare(folder, "tauriv2", ""), /^Error: the application folder needs the path of the shared object of packages\/native$/);
  assert.throws(() => prepareFolder(folder, "tauriv2", library, { platform: "darwin" }),
    /^Error: Linux application folder preparation is not implemented on darwin$/);
});
