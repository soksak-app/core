// The application folder of the run on Linux: the release `soksak-<version>-linux-<arch>-<host>.tar.gz` (docs/spec/installation.md#application-forms)
// is served on a local address, downloaded and extracted with node-tar. Each release of the test is a gzip tar whose entries the test
// writes with the header encoder of node-tar, so it can hold entries that a tar writer of files would not write. The owners of the
// options and the platform operations on recorded input are ../../test-app.test.mjs and ../../platform.test.mjs.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import test from "node:test";
import { Header } from "tar";
import { applicationRelease, cachedBundle } from "../../../test-app.mjs";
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

/**
 * Writes the gzip tar `file` of `entries`, each `{path, type, mode, text, target}`: a header block of 512 bytes, the text padded to a
 * whole block, and the two empty blocks of the end.
 */
function writeRelease(file, entries) {
  const blocks = [];
  for (const { path, type = "File", mode = 0o644, text = "", target } of entries) {
    const body = Buffer.from(text);
    const header = new Header({ path, type, mode, size: type === "File" ? body.length : 0, mtime: new Date(0), linkpath: target });
    const block = Buffer.alloc(512);
    header.encode(block, 0);
    blocks.push(block, body, Buffer.alloc((512 - (body.length % 512)) % 512));
  }
  blocks.push(Buffer.alloc(1024));
  writeFileSync(file, gzipSync(Buffer.concat(blocks)));
}

/** The entries of the Linux application folder of `host` (docs/spec/installation.md#application-forms). */
const applicationEntries = (host) => [
  { path: "soksak/", type: "Directory", mode: 0o700 },
  { path: `soksak/sok-${host}`, mode: 0o700, text: "application" },
  { path: "soksak/sok", mode: 0o751, text: "command line" },
  { path: "soksak/libsoksak-linux.so", mode: 0o600, text: "shared object" },
  { path: "soksak/version", mode: 0o664, text: "0.0.41\n" },
  { path: "soksak/frontend/", type: "Directory", mode: 0o700 },
  { path: "soksak/frontend/index.html", mode: 0o600, text: "<!doctype html>" },
];

// The file system of Windows keeps no mode of a file, so a run there cannot read the modes that the extraction gives.
const NO_MODES = process.platform === "win32" && "the file system of Windows keeps no mode of a file";

test("the application folder of a Linux release is downloaded and extracted once, with mode 0755 for an entry with an execute bit and 0644 otherwise", { timeout: 60000, skip: NO_MODES }, async (t) => {
  const work = folder(t);
  const file = join(work, "application.tar.gz");
  writeRelease(file, applicationEntries("gpuikit"));
  const { name } = await applicationRelease("0.0.41", "gpuikit", linux);
  assert.equal(name, "soksak-0.0.41-linux-x64-gpuikit.tar.gz");
  const host = await release(t, { [name]: file });
  const cache = join(work, "cache");
  mkdirSync(cache);
  const application = await cachedBundle(cache, "0.0.41", "gpuikit", { ...linux, releases: host.releases });
  assert.equal(application, join(cache, "0.0.41", "gpuikit", "soksak"));
  assert.deepEqual(await applicationExecutables(application, "gpuikit", { platform: "linux" }),
    { application: join(application, "sok-gpuikit"), sok: join(application, "sok") });
  const modes = Object.fromEntries(["", "sok-gpuikit", "sok", "libsoksak-linux.so", "version", "frontend", "frontend/index.html"]
    .map((path) => [path, statSync(join(application, path)).mode & 0o777]));
  assert.deepEqual(modes, { "": 0o755, "sok-gpuikit": 0o755, sok: 0o755, "libsoksak-linux.so": 0o644, version: 0o644, frontend: 0o755,
    "frontend/index.html": 0o644 });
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
