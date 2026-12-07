// The shared cases of the inset of the stage (docs/spec/cases/stage-inset.json, docs/spec/settings.md#values) run against the stylesheet
// of the page: each case begins the settings of the first screen with its stored common settings, and the border and the padding that
// app.css declares for the stage, at the seam with its seam rule, give the inset on each side with the theme tokens that the settings set
// on the root. jsdom has no layout engine and computes no var() or calc(), so the test resolves the variables of the declarations and
// computes their sums itself, as picker-columns.test.mjs does; the window checks of the hosts measure the drawn stage.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/stage-inset.json", import.meta.url), "utf8"));
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

/** The declarations of the rule of selector in app.css. */
function rule(selector) {
  const dom = new JSDOM(`<style>${css}</style>`);
  try {
    const found = [...dom.window.document.styleSheets[0].cssRules].filter((item) => item.selectorText === selector);
    assert.ok(found.length > 0, `app.css has no rule ${selector}`);
    const declared = new Map();
    for (const { style } of found) {
      for (let i = 0; i < style.length; i += 1) declared.set(style[i], style.getPropertyValue(style[i]));
      for (const name of ["padding", "border"]) if (style.getPropertyValue(name) !== "") declared.set(name, style.getPropertyValue(name));
    }
    return declared;
  } finally {
    dom.window.close();
  }
}

/** The px length of value with each var() resolved from vars; an undefined variable and an expression of another form are errors. */
function px(value, vars) {
  let text = value;
  for (let i = 0; i < 8 && /var\(/.test(text); i += 1) {
    text = text.replace(/var\(\s*(--[\w-]+)\s*\)/g, (_, name) => {
      if (!vars.has(name)) throw new Error(`undefined variable ${name} in ${value}`);
      return vars.get(name);
    });
  }
  const expr = text.replaceAll("calc(", "(").replace(/(\d+(?:\.\d+)?)px/g, "$1");
  if (!/^[\d\s+*().-]+$/.test(expr)) throw new Error(`cannot compute ${value}`);
  return Function(`return (${expr})`)();
}

/** The parts of a shorthand value, split at the spaces outside parentheses. */
function parts(value) {
  const found = [""];
  let depth = 0;
  for (const character of value.trim()) {
    if (/\s/.test(character) && depth === 0) {
      if (found.at(-1) !== "") found.push("");
      continue;
    }
    if (character === "(") depth += 1;
    if (character === ")") depth -= 1;
    found[found.length - 1] += character;
  }
  return found;
}

// contract: settings.look.stage-inset
test("every case of stage-inset.json gives the inset of the stage of its stored settings", async (t) => {
  // The start of the settings applies the values to the document root, which this test gives as a minimal root.
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  t.after(() => { globalThis.document = realDocument; });
  const settings = await import("../settings.js?test=stage-inset-cases");
  const stage = rule(".stage");
  const seamStage = rule(":root[data-seam=line] .stage");
  for (const { name, settings: common, inset } of file.cases) {
    settings.beginSettings({ common: structuredClone(common), projects: [] }, null);
    const tokens = new Map();
    settings.installTokens({ style: { setProperty: (token, value) => tokens.set(token, value) } });
    const declared = new Map(stage);
    if (settings.seam() === "line") for (const [key, value] of seamStage) declared.set(key, value);
    // The insets that put the plane on the device pixel grid are left out of the inset of the case, so each is the 0px of app.css.
    const vars = new Map([...tokens, ...[...declared].filter(([key]) => key.startsWith("--"))]);
    const border = px(parts(declared.get("border"))[0], vars);
    const padding = parts(declared.get("padding")).map((side) => px(side, vars));
    assert.equal(padding.length, 4, `${name}: the padding of the stage names its four sides`);
    assert.deepEqual(padding.map((side) => border + side), [inset, inset, inset, inset], name);
  }
});
