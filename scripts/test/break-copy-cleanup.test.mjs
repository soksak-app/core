import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import test from "node:test";
import { groupStartOptions, joinGroup, killGroup } from "@soksak/window-check/process-group.mjs";

const packageRoot = fileURLToPath(new URL("../../packages/soksak/", import.meta.url));
const copyPrefix = "soksak-breaks-";
const copies = () => readdirSync(tmpdir()).filter((name) => name.startsWith(copyPrefix));

// A break run that is killed with SIGKILL cannot remove its copy, so the copy of a run that has ended must be removed by the next copy.
test("a break copy left by a killed run is removed by the next copy", { timeout: 60000 }, async () => {
  const before = new Set(copies());
  const run = spawn(process.execPath, [join(packageRoot, "scripts/check-breaks.mjs"), "state"], { ...groupStartOptions(), stdio: ["ignore", "pipe", "pipe"] });
  joinGroup(run);
  let output = "";
  run.stdout.on("data", (chunk) => { output += chunk; });
  run.stderr.on("data", (chunk) => { output += chunk; });
  try {
    // The run prints START after it has made its copy.
    while (!output.includes("START ")) {
      const [code] = await Promise.race([once(run, "exit"), new Promise((resolve) => run.stdout.once("data", () => resolve([null])))]);
      if (code !== null) assert.fail(`the break run ended before START: ${output}`);
    }
    const created = copies().filter((name) => !before.has(name));
    assert.equal(created.length, 1, `expected one copy of the run, found ${created.join(", ")}`);
    // The run ends with its process group, so the tests that it started end too.
    killGroup(run.pid);
    await once(run, "exit");
    // The next copy is made by another process, which removes the copy of the killed run.
    const next = spawnSync(process.execPath, ["--input-type=module", "-e",
      `const { copyWorkspace } = await import(${JSON.stringify(pathToFileURL(join(packageRoot, "scripts/workspace-copy.mjs")).href)});` +
      "copyWorkspace('soksak-breaks-');"], { encoding: "utf8" });
    assert.equal(next.status, 0, next.stderr);
    assert.equal(existsSync(join(tmpdir(), created[0])), false, `the copy ${created[0]} of the killed run remains`);
  } finally {
    // The copies of the killed run and of the next copy are the copies that the test found in the temporary folder, so no removal
    // takes a path from the output of a process.
    for (const name of copies().filter((name) => !before.has(name))) rmSync(join(tmpdir(), name), { recursive: true, force: true });
  }
});
