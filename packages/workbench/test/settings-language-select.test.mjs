// The language choice is the Select of the four declared choices, which names the automatic choice as the system language
// (docs/spec/settings.md#behavior: the row language is a Select of the values auto, ko, en and ja).
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>");
Object.assign(globalThis, { window: dom.window, document: dom.window.document });
const { installExposure } = await import("../exposure.js");
installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
const { choice } = await import("./../settings-controls.js");
const { choicesOf } = await import("./../settings-rows.js");

test("the language choice draws a select of the four declared choices with their labels", () => {
  const el = choice("language", choicesOf("language"), "auto", { scope: "common" });
  document.body.append(el);
  const control = el.querySelector("button.set-select");
  assert.ok(control, "the language choice is not the Select of the component set");
  assert.equal(control.value, "auto");
  control.click();
  assert.deepEqual([...el.querySelectorAll(".set-opt")].map((option) => option.children[1].textContent), ["자동 (시스템)", "한국어", "English", "日本語"]);
  el.remove();
});

test("the automatic choice takes its label from the declared item of the rows labels", () => {
  const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
  assert.equal(declaration.rows.labels.language.auto, "자동 (시스템)");
  assert.equal(choicesOf("language")[0][1], declaration.rows.labels.language.auto);
});
