// An icon button of the settings rows is the Button of the component set: the small ghost icon-only Button with a design icon, as the
// design draws the info button of a plugin row (icon right), the remove button of an account (icon close) and the reset control of a
// project value (icon reset) with UI.button('', {variant: 'ghost', size: 'sm', icon}) (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { registry } = await import("../exposure.js");
registry.declare("core", {
  status: [],
  commands: [{ name: "core.fixture.open", description: "Open.", params: { type: "object", properties: {} }, result: {} }],
  element: [{ name: "core.fixture.icon", description: "An icon button." }],
});
const { iconButton } = await import("../settings-controls.js");
const { designIcon } = await import("../icons.js");

for (const icon of ["settings-right", "settings-close", "settings-reset"]) {
  test(`the icon button ${icon} is the small ghost icon-only Button with the design icon`, () => {
    const el = iconButton(icon, "제목", { expose: "core.fixture.icon", command: "core.fixture.open", params: {} });
    assert.ok(el.classList.contains("set-btn") && el.classList.contains("set-btn--sm") && el.classList.contains("set-btn--icon"),
      `the icon button ${icon} has the classes ${el.className}, not the small icon-only Button`);
    assert.equal(el.dataset.variant, "ghost");
    assert.equal(el.getAttribute("aria-label"), "제목");
    assert.equal(el.title, "제목");
    const drawn = document.createElement("span");
    drawn.innerHTML = designIcon(icon);
    assert.equal(el.innerHTML, drawn.innerHTML, `the icon button ${icon} does not draw the design icon ${icon}`);
  });
}
