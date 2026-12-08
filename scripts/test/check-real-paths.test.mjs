// Tests of scripts/check-real-paths.mjs: a Rust source of packages/ that resolves a real path through the canonicalize of the
// standard library is a finding.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { realPathFindings } from "../check-real-paths.mjs";

const name = "canonicalize";
const advice = "which gives \\\\?\\ paths on Windows; use dunce::canonicalize";

test("each canonicalize of the standard library is a finding with its line, also across lines", { timeout: 1000 }, () => {
  const source = [
    `let a = std::fs::${name}(path)?;`,
    `let b = fs::${name}(&path)?;`,
    `let c = path.${name}()?;`,
    `let d = held\n    .path()\n    .${name}()?;`,
    `let e = std::env::current_exe().and_then(std::path::Path::${name});`,
    `use std::fs::{self, ${name}};`,
    `let f = dunce::${name}(path)?;`,
  ].join("\n");
  assert.deepEqual(realPathFindings("packages/x/src/a.rs", source), [
    `packages/x/src/a.rs:1: calls std::fs::${name}, ${advice}`,
    `packages/x/src/a.rs:2: calls fs::${name}, ${advice}`,
    `packages/x/src/a.rs:3: calls .${name}(), ${advice}`,
    `packages/x/src/a.rs:6: calls .${name}(), ${advice}`,
    `packages/x/src/a.rs:7: calls Path::${name}, ${advice}`,
    `packages/x/src/a.rs:8: calls std::fs::${name}, ${advice}`,
  ]);
});

test("dunce::canonicalize is no finding", { timeout: 1000 }, () => {
  const source = `let real = dunce::${name}(&path).map_err(|error| error.to_string())?;\n.and_then(dunce::${name})`;
  assert.deepEqual(realPathFindings("packages/x/src/a.rs", source), []);
});

test("the Rust sources of packages/ resolve real paths through dunce", { timeout: 60_000 }, () => {
  const root = fileURLToPath(new URL("../../", import.meta.url));
  const run = spawnSync(process.execPath, ["scripts/check-real-paths.mjs"], { cwd: root, encoding: "utf8" });
  assert.equal(run.status, 0, `${run.stdout}${run.stderr}`);
  assert.match(run.stdout, /^Real path check passed: \d+ Rust sources\n$/);
});
