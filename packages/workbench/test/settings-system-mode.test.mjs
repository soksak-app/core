import test from "node:test";
import assert from "node:assert/strict";

// The mode control offers dark, light and system, and the mode system takes the appearance of the system
// (docs/spec/settings.md#controls). The mygo host takes the same appearance for it (effectiveScheme).
const withAppearance = (dark, check) => {
  const previous = globalThis.matchMedia;
  globalThis.matchMedia = (query) => ({ media: query, matches: dark, addEventListener() {}, removeEventListener() {} });
  try { check(); } finally { globalThis.matchMedia = previous; }
};

test("the mode control offers the choices of workbench.json, dark, light and system", async () => {
  const { CHOICES } = await import("../settings.js?test=system-mode-choices");
  assert.deepEqual(CHOICES.mode, ["dark", "light", "system"]);
});

test("the mode system takes the dark or light scheme of the system, and the other modes are their own scheme", async () => {
  const { effectiveMode } = await import("../settings.js?test=system-mode-scheme");
  withAppearance(true, () => assert.equal(effectiveMode("system"), "dark"));
  withAppearance(false, () => assert.equal(effectiveMode("system"), "light"));
  withAppearance(false, () => assert.equal(effectiveMode("dark"), "dark"));
  withAppearance(true, () => assert.equal(effectiveMode("light"), "light"));
});
