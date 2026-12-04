// Checks that no Rust source or test of packages/ resolves a real path through the canonicalize of the standard library.
//
// On Windows std::fs::canonicalize and Path::canonicalize give the extended-length form `\\?\D:\...`, while the Go host
// (filepath.EvalSymlinks), the window checks and a person name the same file `D:\...`, so a path that a Rust host or sok
// records, shows, sends to a page or compares with a path from elsewhere differs from the path of the same file on the other
// side. dunce::canonicalize gives the ordinary form on Windows wherever one names the file, and is std::fs::canonicalize on
// every other system (docs/spec/hosts.md#real-paths).
//
//   node scripts/check-real-paths.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { urlPath } from "./url-path.mjs";

// A call of the function of std::fs (also through `use std::fs` or another fs module), the function path of Path or PathBuf,
// the method of Path and PathBuf, and an import of the function from std::fs.
const CALLS = [
  { pattern: /\b(?:std::)?fs::canonicalize\b/g, name: (match) => match[0] },
  { pattern: /\b(?:Path|PathBuf)::canonicalize\b/g, name: (match) => match[0] },
  { pattern: /\.\s*canonicalize\s*\(/g, name: () => ".canonicalize()" },
  { pattern: /\buse\s+std::fs::\{[^}]*\bcanonicalize\b/g, name: () => "std::fs::canonicalize" },
];

/** Returns the findings of one Rust source: `<path>:<line>: calls <form>; ...`, in the order of the source. */
export function realPathFindings(path, source) {
  const found = [];
  for (const { pattern, name } of CALLS) {
    for (const match of source.matchAll(pattern)) {
      const index = match.index + match[0].lastIndexOf("canonicalize");
      found.push({ index, form: name(match) });
    }
  }
  return found.sort((a, b) => a.index - b.index).map(({ index, form }) =>
    `${path}:${source.slice(0, index).split("\n").length}: calls ${form}, which gives \\\\?\\ paths on Windows; use dunce::canonicalize`);
}

function main() {
  const root = urlPath(new URL("../", import.meta.url));
  const paths = execFileSync("git", ["ls-files", "-z", "--", "packages/**/*.rs"], { cwd: root, encoding: "utf8" })
    .split("\0").filter(Boolean);
  const findings = [];
  for (const path of paths) findings.push(...realPathFindings(path, readFileSync(root + path, "utf8")));
  if (findings.length > 0) {
    console.error(`Real path check failed: ${findings.length} findings\n${findings.join("\n")}`);
    process.exit(1);
  }
  console.log(`Real path check passed: ${paths.length} Rust sources`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) main();
