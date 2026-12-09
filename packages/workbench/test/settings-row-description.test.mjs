// The description of a setting row is the .c-desc of the design, the help caption at set-text-help in the muted color of the design fg3, as the
// native tab draws it, and not the caption of the text-caption size (docs/spec/settings.md#rows).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { row } = await import("../settings-controls.js");

test("the description of a row is the help caption of the design", () => {
  const description = row({ label: "통로", description: "카드 사이 간격." }).querySelector(".set-row__label > p");
  assert.ok(description, "the row draws its description");
  assert.ok(description.classList.contains("set-caption--help"), `the description has the classes ${description.className}`);
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  // controlsCaption of the spec writes the rules: the help form sets the size, and the caption the muted color (F1987-9.24).
  const help = css.match(/\n\.set-caption--help ?\{([^}]*)\}/)?.[1] ?? "";
  assert.match(help, /font-size: ?var\(--set-text-help\)/);
  assert.match(css.match(/\n\.set-caption ?\{([^}]*)\}/)?.[1] ?? "", /color: ?var\(--muted\)/);
});
