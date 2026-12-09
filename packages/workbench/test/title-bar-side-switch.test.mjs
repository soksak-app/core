// The side switches and the settings button of the title bar are the ghost button of the design (.c-btn.ghost.sm.icon): fg2 at rest and
// when pressed, and fg over bg4 when hovered (docs/design/settings-projects-plugins.html, lines 87, 180 and 181). They are chromeSwitch
// and chromeAct of docs/spec/components/menu.json (F1987-6.9). The bell of the class act is the same ghost button, with no focus color
// while the notice center is open; the other buttons of the class act (the debug close, the home row pin and remove) stay muted.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");

/** The declarations of the first rule whose selector is selector exactly, or the empty text when no rule has it. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`, "m"));
  return match ? match[2] : "";
}

test("the side switch and the settings button of the title bar are fg2 at rest and when pressed, and fg over bg4 when hovered", () => {
  for (const button of ["button.tb-tg", "button.chrome-act"]) {
    assert.match(rule(button), /(^|;)color:var\(--fg2\)(;|$)/, button);
    assert.match(rule(button), /width:var\(--act-w\);height:var\(--act-h\)/, button);
    assert.equal(rule(`${button}:hover`), "color:var(--fg);background:var(--bg4)", button);
    assert.equal(rule(`${button}[aria-pressed="true"]`), "", `${button}: a pressed switch keeps fg2, as .c-btn.ghost follows .tb-tg[aria-pressed=true]`);
  }
  assert.doesNotMatch(css, /(^|[,}])\.act(\[data-on|\.tb-tg|--text)/m, "the on color, the side switch and the text variant of .act are gone");
  assert.equal(rule(".act.notice-bell"), "color:var(--fg2)", "the bell rests in fg2");
  assert.equal(rule(".act.notice-bell:hover"), "color:var(--fg)");
  assert.match(rule(".act"), /color:var\(--muted\)/, "the debug close and the home row buttons stay muted");
});

test("the side switches and the settings button are made by the generated factories of chromeSwitch and chromeAct", () => {
  assert.ok(html.includes("chromeSwitchElement(document, { name: expose, label: title, icon: name, pressed: value(side) })"));
  assert.ok(html.includes('chromeActElement(document, { name: "core.chrome.settings", label: "설정 열기", icon: "settings" })'));
  assert.ok(html.includes('button.setAttribute("aria-pressed", String(value(side)))'));
  assert.ok(!html.includes("function act("), "index.html draws no switch by hand");
});

// The add button of the tabs fills its hover in bg4, the hover fill of the chrome (docs/spec/host-parity.md#structure-fields).
test("the add button of the tabs fills its hover in bg4", () => {
  assert.equal(rule("button.bar-tab-add:hover"), "background:var(--bg4)");
});
