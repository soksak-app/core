// Checks that the files of the workbench package declare every file that its pages reach through relative imports, so that staging
// copies each one (copy-frontend.mjs, the files array of package.json). A file that a page reaches and the declaration omits makes the
// staged frontend fail at run time, so this test reads the package itself and not a fixture.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { importSpecifiers } from "@soksak/plugin-api";
import { STAGED } from "../staged.js";

const workbench = new URL("../", import.meta.url);
const workbenchPath = workbench.pathname;
const read = (name) => readFileSync(new URL(name, workbench), "utf8");
const declared = JSON.parse(read("package.json")).files;

/** Whether the files array declares name, by its own entry or by a directory entry that holds it. */
function isDeclared(name) {
  return declared.some((entry) => entry === name || (entry.endsWith("/") && name.startsWith(entry)));
}

/** The specifiers that a module source names: its static imports and its dynamic imports with a literal specifier. */
function specifiersOf(source) {
  const dynamic = [...source.matchAll(/\bimport\(\s*["']([^"']+)["']\s*\)/g)].map(([, specifier]) => specifier);
  return [...importSpecifiers(source), ...dynamic];
}

/** The module sources of a page: the bodies of its module scripts and the files of their src attributes. */
function pageSpecifiers(html) {
  const text = html.replace(/<!--[\s\S]*?-->/g, "");
  return [...text.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)]
    .filter(([, attributes]) => attributes.includes('type="module"'))
    .flatMap(([, attributes, body]) => {
      const source = attributes.match(/\bsrc="([^"]+)"/);
      return source ? [source[1]] : specifiersOf(body);
    });
}

/** The workbench file that a relative specifier of importer names, relative to the package, or undefined for any other specifier. */
function fileOf(specifier, importer) {
  if (!specifier.startsWith("./") && !specifier.startsWith("../")) return undefined;
  const url = new URL(specifier, new URL(importer, workbench));
  return url.pathname.slice(workbenchPath.length);
}

test("every workbench file that a page reaches through relative imports exists and is declared in files", () => {
  const undeclared = [];
  const pending = [];
  for (const page of STAGED.pages) {
    for (const specifier of pageSpecifiers(read(page))) {
      const name = fileOf(specifier, page);
      if (name !== undefined) pending.push({ importer: page, name });
    }
  }
  // The files that copy-frontend.mjs creates in the publish root are declared by staged.js, not by this package, and the runtime
  // directory is copied whole from its own source, so neither is a file of this package.
  const produced = new Set([...STAGED.always, ...STAGED.view, ...STAGED.diagnostics, ...STAGED.served]);
  const seen = new Set();
  while (pending.length > 0) {
    const { importer, name } = pending.shift();
    if (seen.has(name) || produced.has(name) || name.startsWith("runtime/")) continue;
    seen.add(name);
    if (!existsSync(new URL(name, workbench))) {
      undeclared.push(`${importer} imports ${name}, which is not a file of the package`);
      continue;
    }
    if (!isDeclared(name)) undeclared.push(`${importer} reaches ${name}, which the files array of package.json does not declare`);
    if (name.endsWith(".js")) {
      for (const specifier of specifiersOf(read(name))) {
        const next = fileOf(specifier, name);
        if (next !== undefined) pending.push({ importer: name, name: next });
      }
    }
  }
  assert.deepEqual(undeclared, []);
});
