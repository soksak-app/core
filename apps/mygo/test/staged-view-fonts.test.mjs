// Checks that the view build of the mygo application stages the bundled fonts that the mygo host registers at start. The host reads
// frontend/fonts/*.ttf from the staged view root and registers no font when none is staged, so a build without them starts silently
// with the system fonts (packages/host/mygo/src/host.go RegisterBundledFonts).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const STAGE = join(dirname(require.resolve("@soksak/workbench/package.json")), "copy-frontend.mjs");
const APP = fileURLToPath(new URL("..", import.meta.url));

test("the view build of the mygo application stages the two bundled fonts that the host registers", () => {
  const out = mkdtempSync(join(tmpdir(), "soksak-mygo-view-"));
  try {
    execFileSync(process.execPath, [STAGE, join(out, "view"), "--no-main-page"], { cwd: APP, encoding: "utf8" });
    const fonts = readdirSync(join(out, "view", "fonts")).filter((name) => name.endsWith(".ttf")).sort();
    assert.deepEqual(fonts, ["D2Coding-Regular.ttf", "JetBrainsMono-Regular.ttf"]);
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
});
