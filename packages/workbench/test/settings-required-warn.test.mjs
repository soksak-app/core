// The warning line of a plugin row that lacks a dependency is drawn in the warn color with the warn icon before its text
// (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null, { connect: false });
const { plugWarn } = await import("../components-plugins.js");

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

test("the warn line takes the warn color of the design", () => {
  const rule = css.match(/(?:^|\})\s*\.set-help__text--warn\s*\{([^}]*)\}/m)?.[1];
  assert.ok(rule, "settings.css has no rule .set-help__text--warn");
  assert.match(rule, /color:\s*var\(--warn\)\s*;?/, "the warn line is not in the warn color");
});

test("the warn line holds the warn icon before its text", () => {
  const el = plugWarn("필요한 db(db) 플러그인이 설치되어 있지 않다.");
  assert.equal(el.className, "set-help", "the warn line has the wrong classes");
  assert.ok(el.firstElementChild?.classList.contains("set-help__icon") && el.querySelector(".set-help__icon svg"), "the warn line has no icon before its text");
  assert.ok(el.lastElementChild?.classList.contains("set-help__text--warn"), "the warn line text is not in the warn color");
  assert.equal(el.textContent, "필요한 db(db) 플러그인이 설치되어 있지 않다.", "the warn line has the wrong text");
});
