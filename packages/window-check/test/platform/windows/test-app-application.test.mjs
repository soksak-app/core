// The application folder of the run on Windows: the release `soksak-<version>-windows-<arch>-<host>.zip`
// (docs/spec/installation.md#application-forms) is served on a local address, downloaded and extracted with yauzl. Each release of the
// test is a zip whose entries the test writes stored, without compression, so it can hold entries that a zip writer of files would not
// write. The owners of the options and the platform operations on recorded input are ../../test-app.test.mjs and ../../platform.test.mjs.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { crc32 } from "node:zlib";
import test from "node:test";
import { applicationRelease, cachedBundle } from "../../../test-app.mjs";
import { applicationExecutables } from "../../../platform/platform.mjs";

const windows = { platform: "win32", arch: "x64" };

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
 * Writes the zip `file` of `entries`, each `{path, text, unixMode, attributes, flags}`: for each entry a local header and its stored
 * text, then the central directory and its end record (APPNOTE.TXT of PKWARE, sections 4.3.7, 4.3.12 and 4.3.16). An entry with
 * `unixMode` is made on Unix and holds the mode in the upper half of its external attributes; another is made on Windows and holds
 * `attributes`. `flags` are the general purpose flags, 0x800 (a UTF-8 name) when the entry does not name them.
 */
function writeRelease(file, entries) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const { path, text = "", unixMode, attributes = String(path).endsWith("/") ? 0x10 : 0x20, flags = 0x800 } of entries) {
    const name = Buffer.isBuffer(path) ? path : Buffer.from(path);
    const data = Buffer.from(text);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(flags, 6);
    local.writeUInt16LE(0x21, 12);
    local.writeUInt32LE(crc32(data), 14);
    local.writeUInt32LE(data.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(name.length, 26);
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(unixMode === undefined ? 20 : (3 << 8) | 20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(flags, 8);
    central.writeUInt16LE(0x21, 14);
    central.writeUInt32LE(crc32(data), 16);
    central.writeUInt32LE(data.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(name.length, 28);
    central.writeUInt32LE(unixMode === undefined ? attributes : (unixMode << 16) >>> 0, 38);
    central.writeUInt32LE(offset, 42);
    locals.push(local, name, data);
    centrals.push(central, name);
    offset += local.length + name.length + data.length;
  }
  const directory = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  writeFileSync(file, Buffer.concat([...locals, directory, end]));
}

/** The entries of the Windows application folder of `host` (docs/spec/installation.md#application-forms). */
const applicationEntries = (host) => [
  { path: "soksak/" },
  { path: `soksak/sok-${host}.exe`, text: "application" },
  { path: "soksak/sok.exe", text: "command line" },
  { path: "soksak/frontend/" },
  { path: "soksak/frontend/index.html", text: "<!doctype html>" },
];

test("the application folder of a Windows release is downloaded and extracted once, with its files and folders", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const file = join(work, "application.zip");
  writeRelease(file, applicationEntries("gpuikit"));
  const { name } = await applicationRelease("0.0.41", "gpuikit", windows);
  assert.equal(name, "soksak-0.0.41-windows-x64-gpuikit.zip");
  const host = await release(t, { [name]: file });
  const cache = join(work, "cache");
  mkdirSync(cache);
  const application = await cachedBundle(cache, "0.0.41", "gpuikit", { ...windows, releases: host.releases });
  assert.equal(application, join(cache, "0.0.41", "gpuikit", "soksak"));
  assert.deepEqual(await applicationExecutables(application, "gpuikit", { platform: "win32" }),
    { application: join(application, "sok-gpuikit.exe"), sok: join(application, "sok.exe") });
  assert.deepEqual(readdirSync(application).sort(), ["frontend", "sok-gpuikit.exe", "sok.exe"]);
  assert.equal(readFileSync(join(application, "sok-gpuikit.exe"), "utf8"), "application");
  assert.equal(readFileSync(join(application, "frontend", "index.html"), "utf8"), "<!doctype html>");
  assert.equal(await cachedBundle(cache, "0.0.41", "gpuikit", { ...windows, releases: host.releases }), application);
  assert.deepEqual(host.requested, [`/v0.0.41/${name}`], "the second call downloaded again");
});

test("a Windows release that holds no folder soksak is an error that names the release", { timeout: 60000 }, async (t) => {
  const work = folder(t);
  const file = join(work, "other.zip");
  writeRelease(file, [{ path: "other/" }, { path: "other/readme.txt", text: "other" }]);
  const { name } = await applicationRelease("0.0.41", "wailsv3", windows);
  const host = await release(t, { [name]: file });
  const cache = join(work, "cache");
  mkdirSync(cache);
  await assert.rejects(cachedBundle(cache, "0.0.41", "wailsv3", { ...windows, releases: host.releases }),
    /soksak-0\.0\.41-windows-x64-wailsv3\.zip holds no soksak$/);
  assert.equal(existsSync(join(cache, "0.0.41", "wailsv3")), false);
});

test("a Windows release with an entry that leaves the folder or that is no regular file or folder writes nothing and names the entry", { timeout: 60000 }, async (t) => {
  const cases = [
    [{ path: "soksak/../escape", text: "x" }, "release entry soksak/../escape leaves the folder"],
    [{ path: "/soksak/absolute", text: "x" }, "release entry /soksak/absolute leaves the folder"],
    [{ path: "soksak\\..\\escape", text: "x" }, "release entry soksak\\..\\escape leaves the folder"],
    [{ path: "C:/soksak/drive", text: "x" }, "release entry C:/soksak/drive leaves the folder"],
    [{ path: "soksak/sok.exe:stream", text: "x" }, "release entry soksak/sok.exe:stream leaves the folder"],
    [{ path: "soksak/link", text: "/etc/passwd", unixMode: 0o120777 }, "release entry soksak/link is neither a regular file nor a folder"],
    [{ path: "soksak/junction/", attributes: 0x410 }, "release entry soksak/junction/ is neither a regular file nor a folder"],
    [{ path: Buffer.from("soksak/caf\xe9", "latin1"), flags: 0, text: "x" }, "release entry soksak/caf\xe9 is named outside ASCII without the UTF-8 flag"],
  ];
  for (const [entry, message] of cases) {
    const work = folder(t);
    const file = join(work, "refused.zip");
    writeRelease(file, [...applicationEntries("mygo"), entry]);
    const { name } = await applicationRelease("0.0.41", "mygo", windows);
    const host = await release(t, { [name]: file });
    const cache = join(work, "cache");
    mkdirSync(cache);
    await assert.rejects(cachedBundle(cache, "0.0.41", "mygo", { ...windows, releases: host.releases }),
      { message: `${join(cache, "0.0.41", name)}: ${message}` });
    assert.deepEqual(readdirSync(join(cache, "0.0.41")), [name], `${entry.path}: the extraction wrote no file`);
    assert.equal(existsSync(join(work, "escape")), false);
  }
});
