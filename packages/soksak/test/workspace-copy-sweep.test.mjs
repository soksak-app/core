import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test, { after, before } from "node:test";

const MODULE = new URL("../scripts/workspace-copy.mjs", import.meta.url).href;
const PREFIX = "soksak-ended-";
const COPIES = 2000;
const SWEEPERS = 16;

/** Runs one sweep of the ended copies of PREFIX in a process of its own, whose temporary folder is folder; resolves its exit code and its error output. */
const sweep = (folder) => new Promise((resolve) => {
  const child = spawn(process.execPath, ["--input-type=module", "-e", `import { removeEndedCopies } from ${JSON.stringify(MODULE)}; removeEndedCopies(${JSON.stringify(PREFIX)});`],
    // os.tmpdir() reads TMPDIR on macOS and Linux and TEMP or TMP on Windows, so the sweep names folder in each.
    { env: { ...process.env, TMPDIR: folder, TEMP: folder, TMP: folder }, stdio: ["ignore", "ignore", "pipe"] });
  let errors = "";
  child.stderr.on("data", (data) => { errors += data; });
  child.on("close", (code) => resolve({ code, errors }));
});

const folder = mkdtempSync(join(tmpdir(), "soksak-sweeps-"));
after(() => rmSync(folder, { recursive: true, force: true }));

// The copies are the input of the test, written before it: the time that the system takes to write 8000 new files, which varies with
// the load of the machine and is longest on Windows, is no part of the time of the sweeps.
before(async () => {
  // The pid of a process that has ended: the owner of every copy, so every sweep removes every copy.
  const ended = spawnSync(process.execPath, ["-e", "process.stdout.write(String(process.pid))"], { encoding: "utf8" }).stdout;
  // The copies are written at once: one write after another takes minutes on Windows, where each new file costs far more.
  await Promise.all(Array.from({ length: COPIES }, async (_, index) => {
    const copy = join(folder, `${PREFIX}${index}`);
    // A copy holds folders of files, as the parts of a workspace do, so the sweeps also remove the same tree at once.
    await mkdir(join(copy, "packages", "part"), { recursive: true });
    await Promise.all([...["a.js", "b.js", "c.js"].map((file) => writeFile(join(copy, "packages", "part", file), file)),
      writeFile(join(copy, "owner.pid"), ended)]);
  }));
}, { timeout: 600000 });

test("sweeps of the ended copies that run at once each remove what they find and fail on none that another removed", { timeout: 60000 }, async () => {
  const sweeps = await Promise.all(Array.from({ length: SWEEPERS }, () => sweep(folder)));
  assert.deepEqual(sweeps.filter(({ code }) => code !== 0).map(({ errors }) => errors.split("\n").find((line) => line.includes("Error")) ?? errors), []);
  assert.deepEqual(readdirSync(folder), []);
});
