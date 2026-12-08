// No script of the checkout starts cargo by its bare name, so each start takes the cargo that cargoCommand resolves (cargo.mjs).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

/** The JavaScript files of the scripts, the packages and the e2e folder of the checkout, without installed dependencies. */
function scriptFiles(root) {
  const found = [];
  const walk = (folder) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      if (entry.name === "node_modules" || entry.name.startsWith(".")) continue;
      const path = join(folder, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (/\.(?:mjs|js|cjs)$/.test(entry.name)) found.push(path);
    }
  };
  for (const folder of ["scripts", "packages", "e2e"]) walk(join(root, folder));
  return found;
}

test("no script of the checkout starts cargo by its bare name", () => {
  const checkout = fileURLToPath(new URL("../../../", import.meta.url));
  const bare = /\b(?:spawnSync|spawn|execFileSync|execFile|execFileAsync)\(\s*["'`]cargo["'`]/;
  const starting = scriptFiles(checkout).filter((path) => bare.test(readFileSync(path, "utf8"))).map((path) => relative(checkout, path));
  assert.deepEqual(starting, [], "these files start cargo from PATH instead of the cargo that cargoCommand resolves");
});
