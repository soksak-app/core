// The settings chip and its close control stand in one group while the settings tab is in front: the group has the surface token bg4
// and the border token line2 of the theme (docs/spec/settings.md#theme, the design group .tgroup.on).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("the theme tokens of the page set the surface and the border of the chip group", async () => {
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  try {
    const { installTokens } = await import("../settings.js?test=chip-group-tokens");
    const set = new Map();
    installTokens({ style: { setProperty: (name, value) => set.set(name, value) } });
    assert.match(set.get("--bg4") ?? "", /^#[0-9a-f]{6}$/, "installTokens does not set --bg4 to a color");
    assert.match(set.get("--line2") ?? "", /^#[0-9a-f]{6}$/, "installTokens does not set --line2 to a color");
  } finally {
    globalThis.document = realDocument;
  }
});

test("the group of the settings chip paints the surface and the border of the front state", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const rule = css.match(/\.settings-chip\[data-active\]\{([^}]*)\}/);
  assert.ok(rule, "app.css has no front rule of the settings chip");
  assert.match(rule[1], /background:var\(--bg4\)/, `the front group does not paint --bg4: ${rule[1]}`);
  assert.match(rule[1], /border:var\(--bw\) solid var\(--line2\)/, `the front group does not border with --line2: ${rule[1]}`);
});
