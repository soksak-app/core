// Every button of the settings tab that the design draws as UI.button is the Button of the component set (settings-components.js
// button, .set-btn), 28 high at md and 24 at sm, as mygo draws it; the row button of settings-controls.js draws only the objects that are
// no Button: a menu item (nav), the name of a catalog entry (name) and a chip (chip) (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync, readdirSync } from "node:fs";

const folder = new URL("../", import.meta.url);
const modules = readdirSync(folder).filter((name) => /^settings-.*\.js$/.test(name) && name !== "settings-controls.js");

test("every settings module draws a Button through the Button of the component set", () => {
  const legacy = [];
  for (const name of modules) {
    const source = readFileSync(new URL(name, folder), "utf8");
    if (!/import \{[^}]*\bbutton\b[^}]*\} from "\.\/settings-controls\.js"/.test(source)) continue;
    // A call runs to the end of its statement, so the variant after a nested object of its options is read too.
    for (const match of source.matchAll(/(?<![\w.])button\((?!\{)[^;]*/gs)) {
      const variant = /variant: "([a-z]+)"/.exec(match[0])?.[1] ?? "none";
      if (!["nav", "name", "chip"].includes(variant)) legacy.push(`${name}: ${match[0].slice(0, 80)}`);
    }
  }
  assert.deepEqual(legacy, [], "these calls draw a Button with the row button of settings-controls.js");
});

test("the row button of settings-controls.js draws only a menu item, a name and a chip", () => {
  const source = readFileSync(new URL("settings-controls.js", folder), "utf8");
  assert.match(source, /const ROW_BUTTONS = \["nav", "name", "chip"\];/);
  assert.match(source, /if \(!ROW_BUTTONS\.includes\(variant\)\) throw new Error\(/);
});
