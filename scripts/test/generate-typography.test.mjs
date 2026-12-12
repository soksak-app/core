// The typography of every text part (F1987-73, docs/spec/host-parity.md#components-from-one-spec): each text part of the spec has one
// resolved record of font family, size, weight, line height and letter spacing, which textTypography of the generator computes from the
// look and, where the look omits a value, from the declared defaults of the body: the font token font (mono-system for mono), the size
// setting, weight-regular, the line step line-<text> of a text step or the chrome ratio line-height, and the chrome tracking
// letter-spacing. The page, mygo and gpuikit write all five values on the part, so no target fills a gap with its framework default.
// The test reads the spec and runs the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { scaleOf } from "../../packages/workbench/scale.js";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const COMPONENTS = generator.repositorySpec(REPOSITORY);
const writersOf = (target) => generator.TARGETS.filter((entry) => entry.target === target && entry.comment !== "js").map((entry) => entry.write);

/** The text parts of a component with the text look that a row holder gives them, as [path, look, held]. */
function textParts(component) {
  const out = [];
  const walk = (node, path, held) => {
    if (node === null || typeof node !== "object") return;
    if (Array.isArray(node)) return node.forEach((each, at) => walk(each, `${path}[${at}]`, held));
    const look = node.look ?? (path === "parts" ? component.look : undefined) ?? {};
    if (node.kind === "text") out.push([path, look, held]);
    const holds = node.kind === "row" && look.text !== undefined ? look.text : held;
    for (const key of ["children", "parts"]) if (node[key] !== undefined) walk(node[key], `${path}.${key}`, holds);
  };
  walk(component.parts, "parts", component.look?.text);
  return out;
}

/** The text parts that resolve their typography: a part placed at an anchor takes the font of that anchor (the caret mirror). */
const resolved = COMPONENTS.flatMap((component) => (component.place?.anchor === true ? [] : textParts(component).map((part) => [component, ...part])))
  .filter(([component]) => generator.FAMILIES[component.family].mygo !== null);

test("textTypography resolves all five values of every text part of the repository spec", () => {
  assert.equal(typeof generator.textTypography, "function", "the generator exports textTypography");
  assert.ok(resolved.length > 100, `${resolved.length} text parts`);
  const missing = [];
  for (const [component, path, look, held] of resolved) {
    const record = generator.textTypography({ ...(held ?? {}), ...look });
    for (const key of ["family", "size", "weight", "line", "tracking"]) if (record[key] === undefined) missing.push(`${component.name} ${path} ${key}`);
  }
  assert.deepEqual(missing, []);
});

test("sidebarNoSet resolves its line from the scale rule line-<text>: 11px size-small has the line 16", () => {
  const component = COMPONENTS.find((each) => each.name === "sidebarNoSet");
  assert.deepEqual(generator.textTypography(component.look), {
    family: { mono: true }, size: "size-small", weight: "weight-regular", line: "line-small", tracking: "letter-spacing",
  });
  const steps = scaleOf({ size: 13, radius: 10 }, DECLARATION.scale);
  assert.equal(steps["size-small"], 11);
  assert.equal(steps["line-small"], Math.ceil((11 * DECLARATION.scale.line) / DECLARATION.scale.unit) * DECLARATION.scale.unit);
  assert.equal(steps["line-small"], 16);
  const page = writersOf("page").map((write) => write(component)).join("\n");
  assert.match(page, /\.sidebar-none\{[^}]*font-family:var\(--font-mono\)/);
  for (const declaration of ["font-size:var(--size-small)", "font-weight:var(--weight-regular)", "line-height:var(--line-small)", "letter-spacing:var(--letter-spacing)"]) {
    assert.match(page, new RegExp(`\\.sidebar-none\\{[^}]*${declaration.replace(/[()]/g, "\\$&")}`), declaration);
  }
  const mygo = writersOf("mygo")[0](component);
  for (const call of ['.Font(s.fontStack("mono-system"))', '.FontSize(s.step("size-small"))', '.FixedLineHeight(s.step("line-small"))', '.FontWeight(s.weight("weight-regular"))',
    '.LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em")))']) assert.ok(mygo.includes(call), call);
  const gpuikit = writersOf("gpuikit")[0](component).replace(/\s+/g, "");
  for (const call of ['.stack_font(&FontStack::declared(declarations().font_stack("mono-system"),))', '.text_size(self.look.step("size-small"))', '.line_height(self.look.step("line-small"))',
    '.font_weight(self.look.weight("weight-regular"))']) assert.ok(gpuikit.includes(call), call);
  // rustfmt breaks the product of the tracking onto a line of its own, which ends in a comma, as it breaks the font stack above.
  assert.match(gpuikit, /\.letter_spacing\(self\.look\.step\("size-small"\)\*declarations\(\)\.unit\("letter-spacing","em"\),?\)/);
});

/** The name that each target writes for a value of a record: the token or metric name that the call or the declaration names. */
const familyName = (family) => (family.mono === true ? ["font-mono", "mono-system", "mono-system"] : family.font !== undefined ? [family.font, family.font, family.font]
  : [family.fontToken, family.fontToken, family.fontToken]);

test("every text part writes its resolved family, size, weight, line and tracking on the page, in mygo and in gpuikit", () => {
  const missing = [];
  for (const [component, path, look, held] of resolved) {
    const record = generator.textTypography({ ...(held ?? {}), ...look }, component.surfaceFont);
    const page = writersOf("page").map((write) => write(component)).join("\n");
    const mygo = writersOf("mygo").map((write) => write(component)).join("\n");
    const gpuikit = writersOf("gpuikit").map((write) => write(component)).join("\n");
    const [pageFont, goFont, rustFont] = familyName(record.family);
    const want = [
      ["page family", page, `font-family:var(--${pageFont})`], ["page weight", page, "font-weight:"], ["page line", page, "line-height:"],
      ["page tracking", page, `letter-spacing:var(--${record.tracking})`], ["page size", page, "font-size:"],
      ["mygo family", mygo, `"${goFont}"`], ["mygo size", mygo, ".FontSize("], ["mygo weight", mygo, ".FontWeight("], ["mygo line", mygo, "LineHeight("],
      ["mygo tracking", mygo, `ChromeNumber("${record.tracking}", "em")`],
      ["gpuikit family", gpuikit, `"${rustFont}"`], ["gpuikit size", gpuikit, ".text_size("], ["gpuikit weight", gpuikit, ".font_weight("],
      ["gpuikit line", gpuikit, ".line_height("], ["gpuikit tracking", gpuikit, `unit("${record.tracking}", "em")`],
    ];
    for (const [what, text, needle] of want) if (!text.includes(needle)) missing.push(`${component.name} ${path}: ${what} ${needle}`);
  }
  assert.deepEqual(missing, []);
});

// A text takes the family of its holder chain (F1987-73.03): the family of its own look, else the family that the root of its surface
// declares, the settings tab and the surface of the form components in the UI font ui-font, and only at the top the body font font.
// No host inherits it, so the page, mygo and gpuikit each write the family of the surface on the text.
test("a text of the settings family without a family of its own draws the ui-font of the settings tab on every target", () => {
  const settings = resolved.filter(([component, , look, held]) => component.family === "settings"
    && ["font", "fontToken", "mono"].every((key) => ({ ...(held ?? {}), ...look })[key] === undefined));
  assert.ok(settings.length > 10, `${settings.length} settings texts without a family of their own`);
  const wrong = [];
  for (const [component, path] of settings) {
    const page = writersOf("page").map((write) => write(component)).join("\n");
    const mygo = writersOf("mygo").map((write) => write(component)).join("\n");
    const gpuikit = writersOf("gpuikit").map((write) => write(component)).join("\n");
    if (!page.includes("font-family:var(--ui-font)") || page.includes("font-family:var(--font)")) wrong.push(`${component.name} ${path}: page`);
    if (!mygo.includes('ChromeValue("ui-font")') || mygo.includes('fontToken("font")')) wrong.push(`${component.name} ${path}: mygo`);
    if (!gpuikit.includes('token("ui-font")') || /font_token\("font"\)|fontToken|token\("font"\)/.test(gpuikit)) wrong.push(`${component.name} ${path}: gpuikit`);
  }
  assert.deepEqual(wrong, []);
});
