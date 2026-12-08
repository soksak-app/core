// This repository test scans the test sources of the workbench, of plugin-api and of the scripts for a page-wire finish that is not awaited.
// The finish of a page wire is async: it waits for the log flush of the page before the case ends, so a call of finish that is not awaited
// lets the page batch of the flush arrive after the test. This test refuses a finish call that is not awaited or returned.
// A receiver is a page wire when its name is bound in the same file to openPageWire, selectPageWire or startPage, whatever the name is.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

// A name is bound to a page wire by `name = fn(`, `name: fn(` or `const name = await fn(`, where fn is one of the page-wire functions,
// optionally reached through a namespace such as `runtime.selectPageWire(`.
const BOUND = /([A-Za-z_$][\w$]*)\s*[:=]\s*(?:await\s+)?\(?\s*(?:[\w$]+\.)*(?:openPageWire|selectPageWire|startPage)\s*\(/g;
// A finish call; its receiver is the last name of the path, so `f.wire.finish(` has the receiver `wire`.
const FINISH = /((?:[A-Za-z_$][\w$]*\.)*[A-Za-z_$][\w$]*)\s*\.finish\(/g;

// The lines of a source text that call the finish of a page wire without awaiting or returning its promise.
export function unawaitedFinishes(text) {
  const bound = new Set([...text.matchAll(BOUND)].map((match) => match[1]));
  const found = [];
  text.split("\n").forEach((line, index) => {
    for (const match of line.matchAll(FINISH)) {
      const receiver = match[1].split(".").pop();
      if (!bound.has(receiver)) continue;
      const before = line.slice(0, match.index);
      // A finish is awaited only when it is the operand of await or return, or the promise argument of rejects on an awaited line:
      // rejects awaits the promise it is given. A finish inside any other argument list, such as assert.deepEqual, is not awaited.
      if (/\b(await|return)\s*$/.test(before)) continue;
      if (/\brejects\(\s*$/.test(before) && /^\s*await\b/.test(line)) continue;
      found.push(index + 1);
    }
  });
  return found;
}

test("a finish that is not awaited is refused", () => {
  const bind = "const wire = openPageWire('case');\n";
  assert.deepEqual(unawaitedFinishes(`${bind}  wire.finish();\n`), [2]);
  assert.deepEqual(unawaitedFinishes(`${bind}  await wire.finish();\n`), []);
  assert.deepEqual(unawaitedFinishes(`${bind}  return wire.finish();\n`), []);
  assert.deepEqual(unawaitedFinishes(`${bind}t.after(async () => await wire.finish());\n`), []);
  assert.deepEqual(unawaitedFinishes(`${bind}t.after(() => wire.finish());\n`), [2]);
  assert.deepEqual(unawaitedFinishes(`${bind}  assert.deepEqual(wire.finish(), []);\n`), [2]);
  assert.deepEqual(unawaitedFinishes(`${bind}  await assert.deepEqual(wire.finish(), []);\n`), [2]);
  assert.deepEqual(unawaitedFinishes(`${bind}  assert.equal(await wire.finish(), null);\n`), []);
  assert.deepEqual(unawaitedFinishes(`${bind}  await assert.rejects(wire.finish());\n`), []);
  assert.deepEqual(unawaitedFinishes(`${bind}  assert.rejects(wire.finish());\n`), [2]);
});

test("the receiver is judged by its binding, whatever its name", () => {
  assert.deepEqual(unawaitedFinishes("const importing = selectPageWire('log-import');\nimporting.finish();\n"), [2]);
  assert.deepEqual(unawaitedFinishes("const keys = selectPageWire('keys');\n  keys.finish();\n"), [2]);
  assert.deepEqual(unawaitedFinishes("const released = await startPage('x');\nreleased.finish();\n"), [2]);
  assert.deepEqual(unawaitedFinishes("const view = { wire: runtime.openPageWire('a') };\nf.wire.finish();\n"), [2]);
  assert.deepEqual(unawaitedFinishes("const gate = createLogGate();\ngate.finish();\n"), []);
  assert.deepEqual(unawaitedFinishes("const text = read('x');\ntext.finish();\n"), []);
});

test("every page-wire finish in the workbench, plugin-api and script tests is awaited or returned", () => {
  const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
  const roots = ["packages/workbench/test", "packages/plugin-api/test", "scripts/test"].map((dir) => join(repo, dir));
  const self = "scripts/test/page-wire-finish-awaited.test.mjs";
  const offenders = [];
  // The repository path of a source, with / between its folders on every system.
  const named = (path) => relative(repo, path).split(sep).join("/");
  let scanned = 0;
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) {
        if (name !== "node_modules") walk(path);
      } else if (/\.m?js$/.test(name) && named(path) !== self) {
        scanned += 1;
        for (const line of unawaitedFinishes(readFileSync(path, "utf8"))) offenders.push(`${named(path)}:${line}`);
      }
    }
  };
  roots.forEach(walk);
  assert.ok(scanned > 0, "no test source was scanned");
  assert.deepEqual(offenders, [], `finish of a page wire is not awaited: ${offenders.join(", ")}`);
});
