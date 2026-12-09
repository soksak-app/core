#!/usr/bin/env node
// check-page-wire-imports.mjs: a page test that selects a page-wire case reads host only after it selects the case, so a module that it
// imports statically reaches no module that reads host (packages/workbench/host.js): such a module runs before the test body, while no
// case is selected, and host is then not the case (packages/workbench/test/runtime/index.js, selectPageWire). Each finding is the test, the
// module that it imports statically and the chain of static imports from that module to host.js.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, normalize, relative } from "node:path";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../", import.meta.url));
const TESTS = "packages/workbench/test";
const HOST = "packages/workbench/host.js";

/** The relative modules that the source of file imports statically, as paths of the repository. */
export function staticImports(file, source) {
  const out = [];
  for (const match of source.matchAll(/^import\s+(?:[^"';]*?\s+from\s+)?["'](\.{1,2}\/[^"']+)["']/gm)) out.push(normalize(join(dirname(file), match[1])));
  return out;
}

/** The chain of static imports from start to target, start first, or null when start does not reach it. */
export function chainTo(start, target, read) {
  const parent = new Map([[start, null]]);
  const queue = [start];
  while (queue.length > 0) {
    const file = queue.shift();
    if (file === target) {
      const chain = [];
      for (let at = file; at !== null; at = parent.get(at)) chain.unshift(at);
      return chain;
    }
    const source = read(file);
    if (source === undefined) continue;
    for (const next of staticImports(file, source)) {
      if (!parent.has(next)) {
        parent.set(next, file);
        queue.push(next);
      }
    }
  }
  return null;
}

/** The findings of the tests: each test that selects a page-wire case and imports statically a module that reaches host. */
export function findings(tests, read, host = HOST) {
  const out = [];
  for (const test of tests) {
    const source = read(test);
    if (source === undefined || !source.includes("selectPageWire(")) continue;
    for (const module of staticImports(test, source)) {
      const chain = chainTo(module, host, read);
      if (chain !== null) out.push(`${test}: imports ${module} before it selects its case, and ${chain.join(" -> ")} reads host`);
    }
  }
  return out;
}

const readRepository = (path) => {
  const full = join(REPOSITORY, path);
  return existsSync(full) ? readFileSync(full, "utf8") : undefined;
};

/** The page tests of the repository, as paths of the repository. */
export function pageTests() {
  return readdirSync(join(REPOSITORY, TESTS)).filter((name) => name.endsWith(".test.mjs")).map((name) => relative(REPOSITORY, join(REPOSITORY, TESTS, name)));
}

export const repositoryFindings = () => findings(pageTests(), readRepository);

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const found = repositoryFindings();
  for (const line of found) console.error(line);
  console.log(found.length === 0 ? "Page-wire import checks passed." : `${found.length} page-wire tests import a module that reads host before they select their case.`);
  process.exitCode = found.length === 0 ? 0 : 1;
}
