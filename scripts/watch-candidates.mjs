#!/usr/bin/env node
// Runs the contract cases of the file watch library (docs/spec/file-watch.md#backends) against every candidate backend of a platform
// and against the Go and Rust libraries, and writes the result table of the platform.
//
//   node scripts/watch-candidates.mjs <platform>   (make measure-watch-candidates)
//
// <platform> is darwin or linux, the name that `uname -s` gives in lower case. The runs and the table go to
// build/watch-candidates/<platform>/: one run file per build and table-<platform>.md. The candidates are the projects of
// packages/watch/candidates, whose go.sum, go.fork.sum and Cargo.lock pin their dependencies; each is judged by the runner of the
// cases of its language (packages/watch/go/cases, packages/watch/rust/cases).

import { spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isProgram } from "./program.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// The builds of the Rust candidates of each platform: notify builds its FSEvents watcher only without macos_kqueue, so the kqueue
// watchers of macOS are a build of their own.
const RUST_BUILDS = {
  darwin: [{ name: "default", args: [] }, { name: "kqueue", args: ["--features", "kqueue"] }],
  linux: [{ name: "default", args: [] }],
};

// Reads the case ids of the case file, in its order.
export function caseIds(text) {
  return JSON.parse(text).cases.map((each) => each.id);
}

// Reads the result of each case from the verbose output of a Go run of the runner: `--- PASS|FAIL: <test>/<case>`, and for a
// failure the last line that the runner logged under the case.
export function goResults(text) {
  const results = new Map();
  const reasons = new Map();
  let current = null;
  for (const line of text.split("\n")) {
    let match = line.match(/^=== RUN\s+\w+\/(\S+)/);
    if (match) {
      current = match[1];
      reasons.set(current, "");
    }
    match = line.match(/runner\.go:\d+: (.*)/);
    if (match && current && !match[1].startsWith("file-watch case")) reasons.set(current, match[1]);
    match = line.match(/^\s+--- (PASS|FAIL): \w+\/(\S+)/);
    if (match) results.set(match[2], match[1] === "PASS" ? ["pass", ""] : ["fail", reasons.get(match[2]) ?? ""]);
  }
  return results;
}

// Reads the lines `<candidate>\t<case>\tpass` and `<candidate>\t<case>\tfail: <reason>` of a run of the Rust candidates, by
// candidate in the order of their first line.
export function rustCandidateResults(text, ids) {
  const columns = new Map();
  for (const line of text.split("\n")) {
    const parts = line.split("\t");
    if (parts.length !== 3 || !ids.includes(parts[1])) continue;
    if (!columns.has(parts[0])) columns.set(parts[0], new Map());
    columns.get(parts[0]).set(parts[1], parts[2] === "pass" ? ["pass", ""] : ["fail", parts[2].replace(/^fail: /, "")]);
  }
  return columns;
}

// Reads the lines `file-watch case <case>: pass...` and `file-watch case <case>: fail: <reason>` of a run of the Rust library.
export function rustLibraryResults(text) {
  const results = new Map();
  for (const line of text.split("\n")) {
    const match = line.match(/^file-watch case (\S+): (pass|fail)(?:: (.*))?/);
    if (match) results.set(match[1], [match[2], match[3] ?? ""]);
  }
  return results;
}

// Writes the table of the columns: the result of each case per candidate, the count of passed cases, and the reason of each
// failure, with the temporary case folder named `<case folder>` and the checkout that the run ran in `<checkout>`.
export function table(platform, ids, columns, checkout = root) {
  const names = [...columns.keys()];
  const out = [`# File watch cases on ${platform}`, "", `| case | ${names.join(" | ")} |`, `| --- |${" --- |".repeat(names.length)}`];
  for (const id of ids) out.push(`| ${id} | ${names.map((name) => columns.get(name).get(id)?.[0] ?? "not run").join(" | ")} |`);
  out.push("", "| candidate | passed |", "| --- | --- |");
  for (const name of names) {
    const passed = ids.filter((id) => columns.get(name).get(id)?.[0] === "pass").length;
    out.push(`| ${name} | ${passed} of ${ids.length} |`);
  }
  out.push("", "## Failures", "");
  for (const name of names) {
    for (const id of ids) {
      const result = columns.get(name).get(id);
      if (result?.[0] !== "fail") continue;
      const reason = result[1]
        .replaceAll(checkout, "<checkout>")
        .replace(/(?:\/private)?\/(?:var\/folders|tmp)\/[^ "]*/g, "<case folder>")
        .slice(0, 300);
      out.push(`- ${name} / ${id}: ${reason}`);
    }
  }
  return `${out.join("\n")}\n`;
}

// Runs a command in a folder and writes its output to a run file. A candidate that fails a case ends its test with a failure, so
// the status is not the result: the result is the case lines of the output, which the columns check.
function run(file, command, args, cwd, env) {
  console.log(`${command} ${args.join(" ")}  (${cwd.slice(root.length + 1) || "."}) -> ${file.slice(root.length + 1)}`);
  const result = spawnSync(command, args, { cwd, env: { ...process.env, ...env }, encoding: "utf8", maxBuffer: 1 << 28 });
  if (result.error) throw result.error;
  const text = `${result.stdout}${result.stderr}`;
  writeFileSync(file, text);
  return text;
}

// Checks that a column holds a result for every case: a build that failed or a run that stopped leaves cases without one.
function complete(name, column, ids, file) {
  const missing = ids.filter((id) => !column.has(id));
  if (missing.length > 0) throw new Error(`${name}: no result of ${missing.join(", ")}; see ${file}`);
  return column;
}

function main(platform) {
  const builds = RUST_BUILDS[platform];
  if (!builds) throw new Error(`usage: node scripts/watch-candidates.mjs <${Object.keys(RUST_BUILDS).join("|")}>`);
  const out = join(root, "build", "watch-candidates", platform);
  mkdirSync(out, { recursive: true });
  const target = join(root, "build", "watch-candidates", "target");
  const ids = caseIds(readFileSync(join(root, "docs", "spec", "cases", "file-watch", "cases.json"), "utf8"));
  const columns = new Map();

  const goCandidates = join(root, "packages", "watch", "candidates", "go");
  for (const [modfile, name, label] of [
    ["go.mod", "Go fsnotify 1.10.1 upstream", "upstream"],
    ["go.fork.mod", "Go fsnotify 1.10.1-soksak.1 fork", "fork"],
  ]) {
    const file = join(out, `go-fsnotify-${label}-${platform}.txt`);
    const text = run(file, "go", ["test", `-modfile=${modfile}`, "-count=1", "-run", "TestFsnotifyCandidate$", "-v", "."], goCandidates, { GOWORK: "off" });
    columns.set(name, complete(name, goResults(text), ids, file));
  }

  for (const build of builds) {
    const file = join(out, `rust-${build.name}-${platform}.txt`);
    const args = ["test", "--locked", ...build.args, "--test", "candidates", "--", "--nocapture"];
    const text = run(file, "cargo", args, join(root, "packages", "watch", "candidates", "rust"), { CARGO_TARGET_DIR: target });
    const found = rustCandidateResults(text, ids);
    if (found.size === 0) throw new Error(`no Rust candidate ran in the build ${build.name}; see ${file}`);
    for (const [name, column] of found) columns.set(name, complete(name, column, ids, file));
  }

  const goLibrary = join(out, `go-library-${platform}.txt`);
  const goText = run(goLibrary, "go", ["test", "-count=1", "-v", "./tests/"], join(root, "packages", "watch", "go"), {});
  columns.set("Go library (fork)", complete("Go library", goResults(goText), ids, goLibrary));

  const rustLibrary = join(out, `rust-library-${platform}.txt`);
  const rustText = run(rustLibrary, "cargo", ["test", "--locked", "-p", "soksak-watch", "--test", "cases", "--", "--nocapture"], root, {
    CARGO_TARGET_DIR: target,
  });
  columns.set("Rust library", complete("Rust library", rustLibraryResults(rustText), ids, rustLibrary));

  const written = join(out, `table-${platform}.md`);
  writeFileSync(written, table(platform, ids, columns));
  console.log(`wrote ${written.slice(root.length + 1)}`);
  // The build of the candidates is large and serves no later run of the table.
  rmSync(target, { recursive: true, force: true });
}

if (isProgram(import.meta.url)) main(process.argv[2]);
