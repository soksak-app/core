// The release files of the tests of the Linux application folder (test-app-application.test.mjs and
// system/test-app-application-modes.test.mjs): gzip tars whose entries the tests write with the header encoder of node-tar, so a release
// can hold entries that a tar writer of files would not write, and a local server of the release files.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { Header } from "tar";

export const linux = { platform: "linux", arch: "x64" };

/** A server whose `/v0.0.41/<file>` answers the bytes of the files in `files`, `{ [file]: path }`, and the paths that it was asked for. */
export async function release(t, files) {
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

export const folder = (t) => {
  const path = mkdtempSync(join(tmpdir(), "window-check-application-"));
  t.after(() => rmSync(path, { recursive: true, force: true }));
  return path;
};

/**
 * Writes the gzip tar `file` of `entries`, each `{path, type, mode, text, target}`: a header block of 512 bytes, the text padded to a
 * whole block, and the two empty blocks of the end.
 */
export function writeRelease(file, entries) {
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
export const applicationEntries = (host) => [
  { path: "soksak/", type: "Directory", mode: 0o700 },
  { path: `soksak/sok-${host}`, mode: 0o700, text: "application" },
  { path: "soksak/sok", mode: 0o751, text: "command line" },
  { path: "soksak/libsoksak-linux.so", mode: 0o600, text: "shared object" },
  { path: "soksak/version", mode: 0o664, text: "0.0.41\n" },
  { path: "soksak/frontend/", type: "Directory", mode: 0o700 },
  { path: "soksak/frontend/index.html", mode: 0o600, text: "<!doctype html>" },
];
