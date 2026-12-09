// The title of a section of a settings page is controlsSectionTitle of docs/spec/components/controls.json: the heading of level 3
// core.settings-tab.section-title on one line; its description is the paragraph controlsSectionDescription (docs/spec/settings.md#controls,
// F1987-7.30).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { section } = await import("../settings-components.js");
const { formSection } = await import("../components-form.js");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");

test("the title of a section is the heading core.settings-tab.section-title and its description one paragraph", () => {
  const el = section({ label: "테마", description: "보이는 값.", rows: [] });
  const titles = el.querySelectorAll("[data-expose='core.settings-tab.section-title']");
  assert.equal(titles.length, 1, "the section holds one title element");
  assert.equal(titles[0].tagName, "H3");
  assert.equal(titles[0].className, "set-group__name");
  assert.equal(titles[0].textContent, "테마");
  const description = el.querySelector(":scope > .set-group__desc");
  assert.equal(description.tagName, "P");
  assert.equal(description.dataset.expose, undefined, "the description is no element");
});

test("a Section of the kit names no title element", () => {
  const { el } = formSection(document, { label: "Tree", description: "the files" });
  const title = el.querySelector(".set-group__name");
  assert.equal(title.tagName, "H3");
  assert.equal(title.dataset.expose, undefined);
});

test("the rules of the title and the description are the generated blocks of controlsSectionTitle and controlsSectionDescription", () => {
  for (const [name, selector] of [["controlsSectionTitle", ".set-group__name"], ["controlsSectionDescription", ".set-group__desc"]]) {
    const start = css.findIndex((line) => line.includes(`generated:begin ${name} `));
    const end = css.findIndex((line) => line.includes(`generated:end ${name} `));
    assert.ok(start >= 0 && end > start, `settings.css holds the generated block ${name}`);
    const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => line.startsWith(`${selector}{`) || line.startsWith(`${selector} {`));
    assert.equal(rules.length, 1, `one rule draws ${selector}`);
    assert.ok(rules[0].index > start && rules[0].index < end, `the rule ${selector} lies in the generated block`);
  }
});
