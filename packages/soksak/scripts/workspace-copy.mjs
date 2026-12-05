/**
 * A copy of what the suite reads, in the workspace layout.
 *
 * Break and mutation runs write defects into a copy. The suite reads the
 * package and, through the same relative paths, files at the workspace root:
 * the toolchain declarations and the shared layout cases. A part missing here
 * fails every run of the copy before any defect is written.
 */
import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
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
 * Removes the copies of the prefix whose process has ended. A run that is killed cannot remove its copy, so the next copy of the
 * prefix removes it; a copy whose process still runs is kept, and a folder without an owner file is not a copy. Runs of several
 * worktrees share the temporary folder, so another sweep may remove a copy between the listing and the read of its owner.
 */
export function removeEndedCopies(prefix) {
  for (const name of readdirSync(tmpdir())) {
    if (!name.startsWith(prefix)) continue;
    const copy = join(tmpdir(), name);
    const owner = ownerOf(copy);
    if (owner === null || processRuns(owner)) continue;
    rmSync(copy, { recursive: true, force: true });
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
