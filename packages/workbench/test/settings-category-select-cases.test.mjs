// The shared cases of the select of a plugin setting with a category (docs/spec/cases/settings-category-select.json,
// docs/spec/settings.md#plugins) run against the row that the page draws for the key: a window that loaded the plugins of the file draws
// the row with the stored common settings of each case, and the choices of its select, their values and texts in
// order, and the text of its box are compared with the case.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.CSS = dom.window.CSS;
dom.window.Element.prototype.scrollIntoView = function scrollIntoView() {};

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-category-select.json", import.meta.url), "utf8"));
const { installEnvironment } = await import("../environment.js");
const settings = await import("../settings.js");
const { pluginKeyRow } = await import("../settings-declared.js");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);

assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: file.plugins.map((manifest) => ({ id: manifest.id, package: manifest.id, version: "1.0.0", folder: "/installed/plugin", manifest })) }),
[], "the plugins of the file were refused");

// contract: settings.plugins.category-select-lists-the-prompt
test("every case of settings-category-select.json lists the choices of the select and shows its text", () => {
  for (const { name, common, options, shown } of file.cases) {
    settings.beginSettings({ common: structuredClone(common), projects: [] }, null);
    const row = pluginKeyRow(file.key);
    assert.notEqual(row, null, `${name}: no row draws ${file.key}`);
    document.body.replaceChildren(row);
    const box = row.querySelector(".set-select");
    assert.equal(box.querySelector('[data-expose="core.settings-tab.select-value"]').textContent, shown, name);
    box.click();
    const texts = [...row.querySelectorAll(".set-opt")].map((item) => item.querySelector("span:not(.set-opt__check):not(.set-opt__hint)").textContent);
    assert.deepEqual(JSON.parse(box.dataset.options).map((value, index) => [value, texts[index]]), options, name);
    box.click();
  }
});
