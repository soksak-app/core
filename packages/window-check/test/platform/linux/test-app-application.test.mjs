// The application folder of the run on Linux with live zip and unzip of Info-ZIP: zip builds the application zip of the Linux form, the
// release address is a server on a local address, and unzip extracts it. The owners of the options and the platform operations on
// recorded input are ../../test-app.test.mjs and ../../platform.test.mjs.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { applicationZip, cachedBundle } from "../../../test-app.mjs";
import { applicationExecutables } from "../../../platform/platform.mjs";

const linux = { platform: "linux", arch: "x64" };

/** A server whose `/v0.0.41/<file>` answers the bytes of the files in `files`, `{ [file]: path }`, and the paths that it was asked for. */
async function release(t, files) {
  const requested = [];
  const server = createServer((request, response) => {
    requested.push(request.url);
    const file = files[request.url.split("/").pop()];
    if (file) response.end(readFileSync(file));
    else response.writeHead(404).end();
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(() => new Promise((resolve) => { server.close(resolve); server.closeAllConnections(); }));
  return { releases: `http://127.0.0.1:${server.address().port}`, requested };
}

const folder = (t) => {
  const path = mkdtempSync(join(tmpdir(), "window-check-application-"));
  t.after(() => rmSync(path, { recursive: true, force: true }));
  return path;
};

/** The zip `zip` of the folder `name` of `work`, which holds `files` (`{ [path]: mode }`), built by zip with the folder itself. */
function zipOf(work, name, files, zip) {
  for (const [path, mode] of Object.entries(files)) {
    mkdirSync(join(work, name), { recursive: true });
    writeFileSync(join(work, name, path), path, { mode });
  }
  execFileSync("zip", ["-q", "-r", zip, name], { cwd: work });
}

test("the application folder of a Linux zip is downloaded and extracted by unzip once, and its executables keep their execute bits", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const zip = join(work, "application.zip");
  zipOf(work, "soksak", { "sok-mygo": 0o755, sok: 0o755 }, zip);
  const { name } = applicationZip("0.0.41", "mygo", linux);
  assert.equal(name, "soksak-0.0.41-linux-x64-mygo.zip");
  const host = await release(t, { [name]: zip });
  const cache = join(work, "cache");
  mkdirSync(cache);
  const application = await cachedBundle(cache, "0.0.41", "mygo", { ...linux, releases: host.releases });
  assert.equal(application, join(cache, "0.0.41", "mygo", "soksak"));
  const executables = await applicationExecutables(application, "mygo", { platform: "linux" });
  for (const path of Object.values(executables)) {
    assert.equal(statSync(path).mode & 0o111, 0o111, `${path} keeps the execute bits that the zip holds`);
  }
  assert.equal(await cachedBundle(cache, "0.0.41", "mygo", { ...linux, releases: host.releases }), application);
  assert.deepEqual(host.requested, [`/v0.0.41/${name}`], "the second call downloaded again");
});

test("a Linux zip that holds no folder soksak is an error that names the zip", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const zip = join(work, "other.zip");
  zipOf(work, "other", { "readme.txt": 0o644 }, zip);
  const { name } = applicationZip("0.0.41", "wailsv3", linux);
  const host = await release(t, { [name]: zip });
  const cache = join(work, "cache");
  mkdirSync(cache);
  await assert.rejects(cachedBundle(cache, "0.0.41", "wailsv3", { ...linux, releases: host.releases }),
    /soksak-0\.0\.41-linux-x64-wailsv3\.zip holds no soksak$/);
  assert.equal(existsSync(join(cache, "0.0.41", "wailsv3")), false);
});
