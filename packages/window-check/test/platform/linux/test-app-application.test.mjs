// The application folder of the run on Linux: the release `soksak-<version>-linux-<arch>-<host>.tar.gz` (docs/spec/installation.md#application-forms)
// is served on a local address, downloaded and extracted with node-tar (release-files.mjs). The modes that the extraction gives, which
// only the file system of Linux keeps, are judged by system/test-app-application-modes.test.mjs. The owners of the options and the
// platform operations on recorded input are ../../test-app.test.mjs and ../../platform.test.mjs.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readdirSync, readFileSync } from "node:fs";
import { join, posix, sep } from "node:path";
import test from "node:test";
import { applicationRelease, cachedBundle } from "../../../test-app.mjs";
import { applicationExecutables } from "../../../platform/platform.mjs";
import { applicationEntries, folder, linux, release, writeRelease } from "./release-files.mjs";

test("the application folder of a Linux release is downloaded and extracted once", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const file = join(work, "application.tar.gz");
  writeRelease(file, applicationEntries("gpuikit"));
  const { name } = await applicationRelease("0.0.41", "gpuikit", linux);
  assert.equal(name, "soksak-0.0.41-linux-x64-gpuikit.tar.gz");
  const host = await release(t, { [name]: file });
  const cache = join(work, "cache");
  mkdirSync(cache);
  const application = await cachedBundle(cache, "0.0.41", "gpuikit", { ...linux, releases: host.releases });
  // The Linux module joins the application folder to the cache folder of the run with /, the separator of Linux, on every system.
  assert.equal(application, posix.join(join(cache, "0.0.41", "gpuikit"), "soksak"));
  assert.deepEqual(await applicationExecutables(application, "gpuikit", { platform: "linux" }),
    { application: posix.join(application, "sok-gpuikit"), sok: posix.join(application, "sok") });
  assert.deepEqual(readdirSync(application, { recursive: true }).map((path) => path.split(sep).join("/")).sort(),
    ["frontend", "frontend/index.html", "libsoksak-linux.so", "sok", "sok-gpuikit", "version"]);
  assert.equal(readFileSync(join(application, "version"), "utf8"), "0.0.41\n");
  assert.equal(await cachedBundle(cache, "0.0.41", "gpuikit", { ...linux, releases: host.releases }), application);
  assert.deepEqual(host.requested, [`/v0.0.41/${name}`], "the second call downloaded again");
});

test("a Linux release that holds no folder soksak is an error that names the release", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const file = join(work, "other.tar.gz");
  writeRelease(file, [{ path: "other/", type: "Directory", mode: 0o755 }, { path: "other/readme.txt", text: "other" }]);
  const { name } = await applicationRelease("0.0.41", "wailsv3", linux);
  const host = await release(t, { [name]: file });
  const cache = join(work, "cache");
  mkdirSync(cache);
  await assert.rejects(cachedBundle(cache, "0.0.41", "wailsv3", { ...linux, releases: host.releases }),
    /soksak-0\.0\.41-linux-x64-wailsv3\.tar\.gz holds no soksak$/);
  assert.equal(existsSync(join(cache, "0.0.41", "wailsv3")), false);
});

test("a Linux release with an entry that leaves the folder or that is no regular file or folder writes nothing and names the entry", { timeout: 60000 }, async (t) => {
  const cases = [
    [{ path: "soksak/../escape", text: "x" }, "release entry soksak/../escape leaves the folder"],
    [{ path: "/soksak/absolute", text: "x" }, "release entry /soksak/absolute leaves the folder"],
    [{ path: "soksak/link", type: "SymbolicLink", target: "/etc/passwd" }, "release entry soksak/link is neither a regular file nor a folder"],
  ];
  for (const [entry, message] of cases) {
    const work = folder(t);
    const file = join(work, "refused.tar.gz");
    writeRelease(file, [...applicationEntries("mygo"), entry]);
    const { name } = await applicationRelease("0.0.41", "mygo", linux);
    const host = await release(t, { [name]: file });
    const cache = join(work, "cache");
    mkdirSync(cache);
    await assert.rejects(cachedBundle(cache, "0.0.41", "mygo", { ...linux, releases: host.releases }),
      { message: `${join(cache, "0.0.41", name)}: ${message}` });
    assert.deepEqual(readdirSync(join(cache, "0.0.41")), [name], `${entry.path}: the extraction wrote no file`);
    assert.equal(existsSync(join(work, "escape")), false);
  }
});
