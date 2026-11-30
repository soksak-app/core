// The workbench bundles no font: the UI font, the mono font and the font stacks of the settings are family names in an order of
// preference, which each host resolves against the fonts that the system has installed (docs/spec/settings.md#values).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { STAGED } from "../staged.js";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("the workbench ships no font file and declares no font face", () => {
  assert.equal(existsSync(new URL("../fonts", import.meta.url)), false, "packages/workbench/fonts exists");
  const files = JSON.parse(read("../package.json")).files.filter((file) => file.startsWith("fonts/"));
  assert.deepEqual(files, [], "the package files name font files");
  assert.doesNotMatch(read("../app.css"), /@font-face/, "app.css declares a font face");
  const staged = Object.values(STAGED).flat().filter((file) => typeof file === "string" && file.startsWith("fonts/"));
  assert.deepEqual(staged, [], "a build stages font files");
});
