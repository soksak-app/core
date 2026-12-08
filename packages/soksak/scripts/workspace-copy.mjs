/**
 * A copy of what the suite reads, in the workspace layout.
 *
 * Break and mutation runs write defects into a copy. The suite reads the
 * package and, through the same relative paths, files at the workspace root:
 * the toolchain declarations and the shared layout cases. A part missing here
 * fails every run of the copy before any defect is written.
 */
import { cpSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = fileURLToPath(new URL("../", import.meta.url)).replaceAll("\\", "/");
const ROOT = fileURLToPath(new URL("../../../", import.meta.url)).replaceAll("\\", "/");

/** The package parts the suite reads. */
export const PACKAGE_PARTS = ["dist", "test", "scripts", "src", "docs", "package.json", "tsconfig.json"];
/**
 * The workspace root parts the suite reads: the execution evidence reader with its reporter, which judge each run of the copy.
 * Every file of the package parts that a module imports from outside the package and outside its declared dependencies, which
 * the linked node_modules holds, is one of these parts.
 */
export const ROOT_PARTS = ["package.json", "Makefile", ".node-version", "docs/spec/cases/layout", "scripts/node-test-evidence.mjs", "scripts/test-event-reporter.mjs"];
/** The file of a copy that names the process which made it. */
const OWNER_FILE = "owner.pid";

/**
 * Whether a process of the pid runs. Signal 0 only tests the process: EPERM means it runs under another user, and any other
 * error than ESRCH is an error of the test, which the caller receives.
 */
function processRuns(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    if (error.code === "ESRCH") return false;
    if (error.code === "EPERM") return true;
    throw error;
  }
}

/** The pid in the owner file of copy, or null when the folder holds no owner file: it is no copy, or another sweep removed it. */
function ownerOf(copy) {
  try {
    return Number(readFileSync(join(copy, OWNER_FILE), "utf8"));
  } catch (error) {
    if (error.code === "ENOENT") return null;
    throw error;
  }
}

/**
 * The codes of a rename of a folder that Windows refuses while another process has a file of it open, as a sweep that reads the owner
 * file has, only for that read.
 */
const HELD = new Set(["EPERM", "EACCES", "EBUSY"]);
/** How long a sweep retries the rename of a copy that others hold, in milliseconds: far longer than the read of an owner file. */
const HELD_LIMIT = 10_000;

/**
 * Renames copy to claimed. Returns false when another sweep renamed it first (ENOENT). A rename that another process holds is retried
 * every 10 ms; one still held after HELD_LIMIT is an error of the caller.
 */
function claim(copy, claimed) {
  const deadline = Date.now() + HELD_LIMIT;
  for (;;) {
    try {
      renameSync(copy, claimed);
      return true;
    } catch (error) {
      if (error.code === "ENOENT") return false;
      if (!HELD.has(error.code) || Date.now() > deadline) throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 10);
    }
  }
}

/**
 * Removes the copies of the prefix whose process has ended. A run that is killed cannot remove its copy, so the next copy of the
 * prefix removes it; a copy whose process still runs is kept, and a folder without an owner file is not a copy. Runs of several
 * worktrees share the temporary folder, so another sweep may remove a copy between the listing and the read of its owner. A sweep
 * claims an ended copy by renaming it to a name of its own outside the prefix, which one sweep alone achieves, and removes only what it
 * claimed: no sweep reads or removes a file of a folder that another removes, which Windows refuses while the removal is pending.
 */
export function removeEndedCopies(prefix) {
  for (const name of readdirSync(tmpdir())) {
    if (!name.startsWith(prefix)) continue;
    const copy = join(tmpdir(), name);
    const owner = ownerOf(copy);
    if (owner === null || processRuns(owner)) continue;
    const claimed = join(tmpdir(), `.removing-${process.pid}-${name}`);
    if (!claim(copy, claimed)) continue;
    // Windows refuses the removal of a file while another process still closes it, as a sweep that read the owner file just before
    // the rename does; Node retries such a removal (EPERM, EBUSY) with a growing wait, 5.5 s at most.
    rmSync(claimed, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  }
}

/**
 * Copies the parts into a new directory named with prefix; returns the copy's root and its package directory.
 * The parts come from the workspace, or from an earlier copy given as from: a run that measures several
 * defects copies its snapshot for each one, so an edit of the workspace during the run reaches none of them.
 * The copy records the pid of this process, so a later copy of the prefix removes it once this process has ended.
 */
export function copyWorkspace(prefix, from = { top: ROOT, root: REPO }) {
  removeEndedCopies(prefix);
  const top = `${mkdtempSync(join(tmpdir(), prefix))}/`;
  writeFileSync(`${top}${OWNER_FILE}`, String(process.pid));
  const root = `${top}packages/soksak/`;
  for (const part of PACKAGE_PARTS) cpSync(`${from.root}${part}`, `${root}${part}`, { recursive: true });
  for (const part of ROOT_PARTS) cpSync(`${from.top}${part}`, `${top}${part}`, { recursive: true });
  // jsdom is what the view is rendered into. Link the tree rather than copy it — the run only reads it.
  symlinkSync(`${REPO}node_modules`, `${root}node_modules`);
  return { top, root };
}
