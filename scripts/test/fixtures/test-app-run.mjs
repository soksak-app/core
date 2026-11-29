// The parts of a run of the end-to-end checks that the tests of scripts/test-app.mjs share: the folder of a run, the recorder of its report
// lines, the application menu that host.menu reports, and the quit limit of a test.
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** A new folder for the run of the test `t`, which the test removes when it ends. */
export function workspace(t) {
  const root = mkdtempSync(join(tmpdir(), "soksak-e2e-run-test-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

/** A report writer that keeps each line of the run. */
export function recorder() {
  const lines = [];
  return { lines, write: (line) => lines.push(line) };
}

/** The application menu that host.menu reports, with the Quit item in the application submenu. */
export const MENUS = { language: "en", menus: [
  { title: "soksak", items: [{ title: "About soksak", key: "" }, { title: "Quit soksak", key: "cmd+q" }] },
  { title: "File", items: [{ title: "Close Window", key: "cmd+w" }] },
] };

// The quit limit is a declared parameter of quitApplication, so the expiry is reached in 1 s of real time.
export const QUIT_TEST_LIMIT_MS = 1000;
