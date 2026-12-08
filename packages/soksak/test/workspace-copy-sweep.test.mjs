import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test, { after, before } from "node:test";

const MODULE = new URL("../scripts/workspace-copy.mjs", import.meta.url).href;
const PREFIX = "soksak-ended-";
const COPIES = 2000;
const SWEEPERS = 16;
const CHURNERS = 2;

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
// The folder of the owner program, and the owner while it runs; the owner ends when its standard input closes.
const build = mkdtempSync(join(tmpdir(), "soksak-ended-owner-"));
let owner = null;
after(async () => {
  if (owner !== null) {
    owner.stdin.end();
    if (owner.exitCode === null && owner.signalCode === null) await once(owner, "close");
  }
  rmSync(build, { recursive: true, force: true });
});

// Other processes start and end from the end of the owner to the end of the sweeps, as the other tests of a run do, so the system
// hands out new process IDs; Windows gives the ID of an ended process to a new process soon after.
let starting = true;
let churn = [];
after(async () => {
  starting = false;
  await Promise.all(churn);
});

// The copies are the input of the test, written before it: the time that the system takes to write 8000 new files, which varies with
// the load of the machine and is longest on Windows, is no part of the time of the sweeps.
before(async () => {
  // The pid of a process that has ended: the owner of every copy, so every sweep removes every copy. The fixture program
  // test/fixtures/ended-owner prints it and keeps it from a new process until its standard input closes, so the sweeps judge the copies
  // of an ended process and no copy of another process that took the same ID.
  const program = join(build, `ended-owner${execFileSync("go", ["env", "GOEXE"], { encoding: "utf8" }).trim()}`);
  execFileSync("go", ["build", "-o", program, "."], { cwd: fileURLToPath(new URL("fixtures/ended-owner/", import.meta.url)),
    env: { ...process.env, GOWORK: "off", CGO_ENABLED: "0" }, stdio: ["ignore", "ignore", "inherit"] });
  owner = spawn(program, [], { stdio: ["pipe", "pipe", "inherit"] });
  let ended = "";
  for await (const chunk of owner.stdout) {
    ended += chunk;
    if (ended.endsWith("\n")) break;
  }
  ended = ended.trim();
  if (!/^[1-9][0-9]*$/.test(ended)) throw new Error(`the ended-owner program printed ${JSON.stringify(ended)}, no process ID`);
  churn = Array.from({ length: CHURNERS }, async () => {
    while (starting) await new Promise((resolve) => spawn(process.execPath, ["-e", ""], { stdio: "ignore" }).on("close", resolve));
  });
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
