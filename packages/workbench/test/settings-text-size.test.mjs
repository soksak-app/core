// The settings tab and the project home are in no card and in no frame chrome (docs/spec/text-size.md#rendering): a text metric of them
// whose name ends in -at-base is the size setting times the metric over text-base, any other text metric is a length, and no text size
// factor scales either, as the case docs/spec/cases/settings-text-size.json gives them. mygo and gpuikit read the same case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const CASE = JSON.parse(read("../../../docs/spec/cases/settings-text-size.json"));
const declaration = JSON.parse(read("../workbench.json"));
const chrome = declaration.chrome;
const SCALE_TEXT = new Set(Object.keys(declaration.scale.text.steps).map((step) => `size-${step}`));
const sheets = { "app.css": read("../app.css"), "settings.css": read("../settings.css"), "home.css": read("../home.css") };

/** The custom property of the root that the page gives a text at the base size: --text-caption of text-caption-at-base. */
const atBaseProperty = (name) => `--${name.replace(/-at-base$/, "")}`;

/** The rules of css that declare property, as [selector, body] with the comments removed. */
function rulesWith(css, property) {
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  return [...plain.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .filter(([, , body]) => new RegExp(`(^|;|\\s)${property}\\s*:`).test(body))
    .map(([, selector, body]) => [selector.trim(), body]);
}

test("every case gives each text at its metric: a length, or the size setting times an -at-base metric over text-base", () => {
  assert.ok(CASE.cases.length > 0, "settings-text-size.json has no case");
  for (const { name, size, textSize, texts } of CASE.cases) {
    assert.ok(typeof textSize === "number", `${name}: the case has no text size factor`);
    for (const [metric, want] of Object.entries(texts)) {
      assert.ok(Object.hasOwn(chrome, metric), `${name}: ${metric} is no chrome metric`);
      const value = metric.endsWith("-at-base") ? size * Number(chrome[metric]) / Number(chrome["text-base"]) : parseFloat(chrome[metric]);
      assert.equal(want, Math.round(value * 1e4) / 1e4, `${name}: ${metric} at size ${size} and text size ${textSize}`);
    }
  }
});

test("the page writes a text at the base size as the size setting times its metric over text-base, and a length metric as it is", () => {
  const root = sheets["app.css"].replace(/\s+/g, "");
  const metrics = Object.keys(CASE.cases[0].texts);
  for (const metric of metrics.filter((name) => name.endsWith("-at-base") && name.startsWith("text-"))) {
    assert.ok(root.includes(`${atBaseProperty(metric)}:calc(var(--size)*var(--${metric})/var(--text-base))`),
      `app.css gives ${atBaseProperty(metric)} no size setting times ${metric} over text-base`);
  }
  // A length metric is a custom property of its chrome value (installChromeMetrics), which no stylesheet multiplies.
  for (const metric of metrics.filter((name) => !name.endsWith("-at-base"))) {
    for (const [file, css] of Object.entries(sheets)) {
      assert.doesNotMatch(css.replace(/\s+/g, ""), new RegExp(`var\\(--${metric}\\)[*/]|[*/]var\\(--${metric}\\)`),
        `${file} scales the length metric ${metric}`);
    }
  }
});

// The project bar is frame chrome, which zooms by the frame factor in each of its places (docs/spec/text-size.md#rendering), so its tabs
// are no text of the project home. Its parts are of the family home of the spec and their generated blocks stand in home.css.
const PROJECT_BAR = ["projectRow", "projectColumn", "projectTab", "projectTabClose", "projectColumnTab", "projectColumnTabClose"];

/** css without the generated blocks of names, which each must hold. */
function withoutBlocks(css, names) {
  let out = css;
  for (const name of names) {
    const begin = out.indexOf(`/* generated:begin ${name} `);
    const end = out.indexOf(`/* generated:end ${name} */`);
    assert.ok(begin >= 0 && end > begin, `home.css holds no generated block ${name}`);
    out = out.slice(0, begin) + out.slice(end);
  }
  return out;
}

test("every text size of the settings tab and of the project home is a metric of the case", () => {
  const metrics = new Set(Object.keys(CASE.cases[0].texts));
  for (const css of [sheets["settings.css"], withoutBlocks(sheets["home.css"], PROJECT_BAR)]) {
    for (const [selector, body] of rulesWith(css, "font-size")) {
      const value = body.match(/font-size\s*:\s*([^;]+)/)[1].trim();
      const named = value.match(/^var\(--([a-z0-9-]+)\)$/);
      if (named && named[1] === "size") continue; // the body of a preview card, the size setting itself (docs/spec/settings.md#look)
      // A text step of the scale, size-caption to size-heading, is the size setting times its ratio, which no text size factor scales
      // either (docs/spec/host-parity.md, the scale): the generated look of a part names it.
      if (named && SCALE_TEXT.has(named[1])) continue;
      const name = named ? named[1] : value.match(/var\(--([a-z0-9-]+-at-base)\)/)?.[1];
      assert.ok(name, `${selector}: the font size ${value} names no metric`);
      const metric = metrics.has(name) ? name : `${name}-at-base`;
      assert.ok(metrics.has(metric), `${selector}: the font size ${value} is no metric of settings-text-size.json`);
    }
  }
});

test("no zoom of the page scales the settings tab or the project home", () => {
  for (const [file, css] of Object.entries(sheets)) {
    for (const [selector] of rulesWith(css, "zoom")) {
      for (const one of selector.split(",")) {
        const last = one.trim().split(/\s*[\s>+~]\s*/).at(-1);
        assert.doesNotMatch(last, /settings-tab|settingsTab|#home\b|^\.workarea$|^body$|^html$|^:root(\[[^\]]*\])?$/,
          `${file}: the zoom of ${one.trim()} scales the settings tab or the project home`);
      }
    }
  }
});
