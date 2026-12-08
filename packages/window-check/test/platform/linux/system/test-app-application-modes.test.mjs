// The modes of the Linux application folder that the run extracts (docs/spec/plugins.md#window-checks-of-a-plugin): each file 0755 when
// its entry has an execute bit and 0644 otherwise, and each folder 0755, whatever the modes of the entries. Only the file system of
// Linux keeps them, so this Linux system owner judges them; ../test-app-application.test.mjs judges the rest on every system.
import assert from "node:assert/strict";
import { mkdirSync, statSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { applicationRelease, cachedBundle } from "../../../../test-app.mjs";
import { applicationEntries, folder, linux, release, writeRelease } from "../release-files.mjs";

test("the application folder of a Linux release is extracted with mode 0755 for an entry with an execute bit and 0644 otherwise", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const file = join(work, "application.tar.gz");
  writeRelease(file, applicationEntries("gpuikit"));
  const { name } = await applicationRelease("0.0.41", "gpuikit", linux);
  const host = await release(t, { [name]: file });
  const cache = join(work, "cache");
  mkdirSync(cache);
  const application = await cachedBundle(cache, "0.0.41", "gpuikit", { ...linux, releases: host.releases });
  const modes = Object.fromEntries(["", "sok-gpuikit", "sok", "libsoksak-linux.so", "version", "frontend", "frontend/index.html"]
    .map((path) => [path, statSync(join(application, path)).mode & 0o777]));
  assert.deepEqual(modes, { "": 0o755, "sok-gpuikit": 0o755, sok: 0o755, "libsoksak-linux.so": 0o644, version: 0o644, frontend: 0o755,
    "frontend/index.html": 0o644 });
});
