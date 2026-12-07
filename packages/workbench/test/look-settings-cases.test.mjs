// The shared cases of the effective look (docs/spec/cases/look-settings.json, docs/spec/settings.md#values) run against the settings of
// the page: each case begins the settings of the first screen with its stored common settings, and the theme tokens that the settings set
// on the root give the radius of a card, the half gap, the font of the window and the base text size of the case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/look-settings.json", import.meta.url), "utf8"));

/** The number of a length token in px, such as 10px. */
function pixels(name, text) {
  const match = /^(-?\d+(?:\.\d+)?)px$/.exec(text ?? "");
  if (match === null) throw new Error(`the theme token ${name} is ${text}, not a length in px`);
  return Number(match[1]);
}

// contract: settings.look.sets-the-measures
test("every case of look-settings.json gives the look of its stored settings", async (t) => {
  // The start of the settings applies the values to the document root, which this test gives as a minimal root.
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  t.after(() => { globalThis.document = realDocument; });
  const settings = await import("../settings.js?test=look-settings-cases");
  for (const { name, settings: common, look } of file.cases) {
    settings.beginSettings({ common: structuredClone(common), projects: [] }, null);
    const tokens = new Map();
    settings.installTokens({ style: { setProperty: (token, value) => tokens.set(token, value) } });
    const font = settings.FONTS.find((item) => item.stack === tokens.get("--font"));
    assert.deepEqual({
      radius: pixels("--r", tokens.get("--r")),
      halfGap: pixels("--half-gap", tokens.get("--half-gap")),
      font: font?.id ?? `no font of the stack ${tokens.get("--font")}`,
      size: pixels("--size", tokens.get("--size")),
    }, look, name);
  }
});
