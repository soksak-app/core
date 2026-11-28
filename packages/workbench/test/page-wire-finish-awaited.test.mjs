// The finish of a page wire is async: it waits for the log flush of the page before the case ends, so a call of finish that is not awaited
// lets the page batch of the flush arrive after the test. This test refuses a finish call that is not awaited or returned.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

// The receivers of finish that are not page wires: a view wire keeps its synchronous finish.
const NOT_PAGE_WIRES = new Set(["imports", "importing", "keys", "gate", "released"]);
const FINISH = /([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\s*\.finish\(\)/g;

// The lines of a source text that call the finish of a page wire without awaiting or returning its promise.
export function unawaitedFinishes(text) {
  const found = [];
  text.split("\n").forEach((line, index) => {
    for (const match of line.matchAll(FINISH)) {
      const receiver = match[1].split(".").pop();
      if (NOT_PAGE_WIRES.has(receiver)) continue;
      const before = line.slice(0, match.index);
      if (/\b(await|return)\s*$/.test(before)) continue;
      if (/=>\s*$/.test(before)) found.push(index + 1);
      else if (!/\b(await|return)\b/.test(before)) found.push(index + 1);
    }
  });
  return found;
}

test("a finish that is not awaited is refused", () => {
  assert.deepEqual(unawaitedFinishes("  wire.finish();\n"), [1]);
  assert.deepEqual(unawaitedFinishes("  await wire.finish();\n"), []);
  assert.deepEqual(unawaitedFinishes("  return wire.finish();\n"), []);
  assert.deepEqual(unawaitedFinishes("t.after(async () => await wire.finish());\n"), []);
  assert.deepEqual(unawaitedFinishes("t.after(() => wire.finish());\n"), [1]);
  assert.deepEqual(unawaitedFinishes("  imports.finish();\n"), []);
});

test("every page-wire finish in the workbench tests is awaited or returned", () => {
  const root = dirname(fileURLToPath(import.meta.url));
  const offenders = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) {
        if (name !== "node_modules") walk(path);
      } else if (/\.m?js$/.test(name) && name !== "page-wire-finish-awaited.test.mjs") {
        for (const line of unawaitedFinishes(readFileSync(path, "utf8"))) offenders.push(`${path}:${line}`);
      }
    }
  };
  walk(root);
  assert.deepEqual(offenders, [], `finish of a page wire is not awaited: ${offenders.join(", ")}`);
});
