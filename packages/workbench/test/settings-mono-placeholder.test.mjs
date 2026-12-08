// A mono Text field draws its value in the UI mono font and its placeholder, a hint and no code, in the UI font at the size of the
// field (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declared value of property in the rules whose selector list names exactly selector, the last one winning. */
function valueOf(selector, property) {
  let value = null;
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!rule[1].split(",").some((part) => part.trim() === selector)) continue;
    for (const declaration of rule[2].split(";")) {
      const [name, ...rest] = declaration.split(":");
      if (name.trim() === property) value = rest.join(":").trim();
    }
  }
  return value;
}

test("a mono Text field draws its value in the mono font and its placeholder in the UI font at the size of the field", () => {
  assert.equal(valueOf(".set-input--mono", "font-family"), "var(--ui-mono-font)");
  assert.equal(valueOf(".set-input--mono", "font-size"), "var(--set-text-sm)");
  assert.equal(valueOf(".set-input--mono::placeholder", "font-family"), "var(--ui-font)", "the placeholder of a mono field is not in the UI font");
  assert.equal(valueOf(".set-input--mono::placeholder", "font-size"), null, "the placeholder of a mono field changes the size of the field");
});
