// Counts how often a child process that reads a large standard input is never given its end, for the two ways to give it (F2196):
//   node scripts/measure-child-input.mjs <socket|file> <runs> <at once>
// `socket` is the option `input` of spawnSync and `file` is scripts/child-input.mjs. Each run is a Node process of its own that gives the
// Go sources of workbench-mygo to scripts/go-syntax.go, as readGo of scripts/check-components.mjs does, and counts the facts. A run hangs when the CPU time of its process and of its descendants stands still for
// 20 seconds while it lives; the run is then ended and counted. The limit only ends the measurement of a run and is no remedy.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { spawnWithInput } from "./child-input.mjs";
import { isProgram } from "./program.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const SOURCES = `${ROOT}packages/workbench-mygo/src/`;
const STILL = 20_000;
const WAYS = { socket: spawnSync, file: spawnWithInput };

/** The CPU time of the process group `group` as ps writes it. */
function cpu(group) {
  return execFileSync("ps", ["-axo", "pgid=,pid=,time="], { encoding: "utf8", maxBuffer: 1 << 24 }).split("\n").map((line) => line.trim().split(/\s+/))
    .filter(([own]) => Number(own) === group).map(([, pid, time]) => `${pid} ${time}`).join(",");
}

/** Runs one child with the way `way` in a process of its own, and gives "done", "hang" or the text of its failure. */
function one(way) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [new URL(import.meta.url).pathname, "--one", way], { stdio: ["ignore", "ignore", "pipe"], detached: true });
    let errors = "", seen = "", since = Date.now(), hang = false;
    child.stderr.on("data", (data) => { errors += data; });
    const watch = setInterval(() => {
      const now = cpu(child.pid);
      if (now !== seen) { seen = now; since = Date.now(); } else if (Date.now() - since >= STILL) { hang = true; process.kill(-child.pid, "SIGKILL"); }
    }, 2_000);
    child.on("close", (status) => { clearInterval(watch); resolve(hang ? "hang" : status === 0 ? "done" : `failed: ${errors.trim()}`); });
  });
}

async function measure(way, runs, atOnce) {
  const results = new Map();
  let next = 0;
  const started = Date.now();
  await Promise.all(Array.from({ length: atOnce }, async () => {
    while (next < runs) { next += 1; const result = await one(way); results.set(result, (results.get(result) ?? 0) + 1); }
  }));
  return { way, runs, atOnce, seconds: Math.round((Date.now() - started) / 1000), node: process.version, results: Object.fromEntries(results) };
}

if (isProgram(import.meta.url)) {
  const [first, ...rest] = process.argv.slice(2);
  const way = first === "--one" ? rest[0] : first;
  const [runs, atOnce] = (first === "--one" ? [1, 1] : rest).map(Number);
  if (!Object.hasOwn(WAYS, way) || !(runs > 0) || !(atOnce > 0)) {
    process.stderr.write("usage: node scripts/measure-child-input.mjs <socket|file> <runs> <at once>\n");
    process.exitCode = 2;
  } else if (first === "--one") {
    const sources = readdirSync(SOURCES).filter((name) => name.endsWith(".go")).map((file) => ({ file, text: readFileSync(`${SOURCES}${file}`, "utf8") }));
    const result = WAYS[way]("go", ["run", `${ROOT}scripts/go-syntax.go`], { cwd: ROOT, input: JSON.stringify(sources), encoding: "utf8", maxBuffer: 1 << 28 });
    if (result.status !== 0) throw new Error(`go-syntax ended with ${result.error?.message ?? result.status}: ${result.stderr}`);
    const facts = JSON.parse(result.stdout).length;
    if (facts !== sources.length) throw new Error(`go-syntax gave ${facts} facts of ${sources.length} sources`);
  } else {
    const counts = await measure(way, runs, atOnce);
    process.stdout.write(`${JSON.stringify(counts)}\n`);
    process.exitCode = Object.keys(counts.results).some((each) => each !== "done") ? 1 : 0;
  }
}
