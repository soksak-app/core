// Tests of the file system path of a file URL (scripts/url-path.mjs) and of the sources that take a path from a URL.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { urlPath } from "../url-path.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));

test("the path of a folder URL on Windows is its drive path with forward slashes and a final slash", () => {
  assert.equal(urlPath("file:///D:/Source/soksak/core/scripts/../", { windows: true }), "D:/Source/soksak/core/");
});

test("the path of a folder URL on a POSIX system is its path with a final slash", () => {
  assert.equal(urlPath("file:///home/user/core/scripts/../", { windows: false }), "/home/user/core/");
});

test("no source takes a file system path from the pathname of a module URL, which names no path on Windows", () => {
  // git grep exits with 1 when nothing matches; this file names the text and is left out.
  const pattern = ["import.meta.url)", "pathname"].join(".");
  const result = spawnSync("git", ["grep", "-n", "-F", "-e", pattern, "--", "*.mjs", "*.js"], { cwd: root, encoding: "utf8" });
  assert.equal(result.status, 1, result.stdout + result.stderr);
});
