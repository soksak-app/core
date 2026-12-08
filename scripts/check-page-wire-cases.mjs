// Checks that each page-wire case name is selected by one test scope only: a test, or the module scope of one test file
// (docs/spec/cases/page-wire/README.md). A case that two tests select records and replays the calls of both, so the failure of one
// test is a failure of the case of the other. The scope of a call is the title of the nearest test( call above it in its file.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

// The first argument names the repository to check; the default is this repository.
const root = process.argv[2] ?? fileURLToPath(new URL("..", import.meta.url));
const files = [];
const walk = (directory) => {
  for (const entry of readdirSync(directory)) {
    const path = join(directory, entry);
    if (entry === "node_modules") continue;
    if (statSync(path).isDirectory()) walk(path);
    else if (/\.test\.mjs$/.test(entry)) files.push(path);
  }
};
walk(join(root, "packages"));

const scopes = new Map();
for (const file of files) {
  // The repository path of the file, with / between its folders on every system.
  const name = relative(root, file).split(sep).join("/");
  let scope = `${name} (module)`;
  readFileSync(file, "utf8").split("\n").forEach((line) => {
    const title = line.match(/^\s*test\("((?:[^"\\]|\\.)*)"/);
    if (title) scope = `${name} :: ${title[1]}`;
    for (const match of line.matchAll(/selectPageWire\("([^"]+)"\)/g)) {
      if (!scopes.has(match[1])) scopes.set(match[1], new Set());
      scopes.get(match[1]).add(scope);
    }
  });
}

const shared = [...scopes].filter(([, names]) => names.size > 1);
if (shared.length > 0) {
  const lines = shared.map(([name, names]) => `${name} is selected by ${names.size} scopes:\n${[...names].map((item) => `    ${item}`).join("\n")}`);
  console.error(`Page-wire case checks failed: ${shared.length} case names are selected by more than one test:\n${lines.join("\n")}`);
  process.exit(1);
}
console.log(`Page-wire case checks passed: ${scopes.size} case names, each selected by one test scope.`);
