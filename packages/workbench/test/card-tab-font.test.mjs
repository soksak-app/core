// A tab of a card header draws its name in the system UI font at 11.5 points at the base text size: the room design v19 draws every card
// tab `.tab` in the board font (-apple-system, Apple SD Gothic Neo), and the system mono stack has no Hangul, so a Korean title such as
// `방 탭 1` came out spaced (F2177; it replaces the mono font of F1217-18-11-3).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("a tab of a card header draws its name in the declared UI font at the declared size", () => {
  assert.equal(declared["card-tab-at-base"], "11.5", "the card tab size at the base text size is not 11.5");
  assert.equal(declared["card-tab-font"], "sans-system", "the card tab font is not the system UI font id");
  const rule = css.match(/\n\.tab\{([^}]*)\}/)[1];
  assert.ok(rule.includes("font-family:var(--card-tab-font-stack)"), `the card tab does not read its font stack: ${rule}`);
  assert.ok(rule.includes("font-size:var(--card-tab-font-size)"), `the card tab does not read its font size: ${rule}`);
});
