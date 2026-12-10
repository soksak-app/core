// The title bar of the web workbench follows the design of the settings tab: the settings chip (.tchip) with its states, the separator
// (.tb-sep) and the spacing of the tools and the bar (docs/design/settings-projects-plugins.html). The lengths are steps of the scale (docs/spec/host-parity.md#the-scale).
// A press on a project tab brings the work screen to the front and keeps the settings tab open behind it (docs/spec/settings.md#opening-and-closing).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8") + readFileSync(new URL("../home.css", import.meta.url), "utf8");

/** The declarations of the first rule whose selector is selector exactly, or the empty text when no rule has it. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`, "m"));
  return match ? match[2] : "";
}

/** Asserts that the rule of selector holds every declaration of the design, and names the declarations that it lacks. */
function assertDeclarations(selector, declarations) {
  const body = rule(selector);
  const missing = declarations.filter((declaration) => !body.includes(declaration));
  assert.deepEqual(missing, [], `${selector} lacks the design declarations ${missing.join("; ")}`);
}

test("the inactive settings chip is the design .tchip: the ink fg2, a transparent border and background, and the scale steps of the chip", () => {
  assertDeclarations("button.settings-chip__open", [
    "color:var(--fg2)",
    "border:var(--bw) solid transparent",
    "background:none",
    "height:calc(var(--line-base) + var(--u-1) + var(--u-1))",
    "padding:0 var(--u-6)",
    "gap:var(--u-3)",
  ]);
  assertDeclarations(".settings-chip__open__label", ["font-family:var(--ui-mono-font)", "font-size:var(--size-control)"]);
});

// The close control of the chip is the design .tchip-x: a square of the icon box size-control + 2 × u-2 on the whole pixel with the radius set-r-in in fg3, u-1
// before the end of the group, the icon settings-close, and the chip and the close control stand with no gap between them (.tgroup).
test("the close control of the settings chip is the design square with the close icon, right after the chip", async () => {
  assertDeclarations("button.settings-chip__close", [
    "width:round(nearest, calc(var(--size-control) + var(--u-2) + var(--u-2)), var(--pixel))",
    "height:round(nearest, calc(var(--size-control) + var(--u-2) + var(--u-2)), var(--pixel))",
    "border-radius:var(--set-r-in)",
    "color:var(--fg3)",
    "padding:0",
  ]);
  assertDeclarations("button.settings-chip__close:hover", ["background:var(--line2)", "color:var(--fg)"]);
  // The group ends u-1 after the close control, and the chip and its close control stand with no gap; the gap of the bar spaces the group,
  // as the gap of .tb spaces .tgroup, which has no margin.
  assertDeclarations(".settings-chip", ["padding:0 var(--u-1) 0 0"]);
  assert.doesNotMatch(rule(".settings-chip"), /gap:|margin/, "the group has a gap or a margin of its own");
});

test("the separator of the tools is the design .tb-sep: u-8 high with u-2 on both sides in the line2 token", () => {
  assertDeclarations(".chrome-sep", ["height:var(--u-8)", "margin:0 var(--u-2)", "background:var(--line2)"]);
});

/** The declarations of every rule whose selector is selector exactly, in the order of the stylesheets. */
function rules(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return [...css.matchAll(new RegExp(`(^|[\\s}])${escaped}\\s*\\{([^}]*)\\}`, "gm"))].map((match) => match[2]);
}

test("the bar ends with the design right padding and the tools are the design tools gap apart", () => {
  // The generated chromeBar of docs/spec/components/menu.json pads the bar u-4 at its end and u-6 at its start, and its next rule adds
  // the width of the window controls to the start (F1987-27.81), so the bar starts after the controls.
  const bar = rules(".chrome-bar");
  const padding = bar.findIndex((body) => body.split(";").includes("padding:0 var(--u-4) 0 var(--u-6)"));
  const start = bar.findIndex((body) => body.split(";").includes("padding-left:calc(var(--u-6) + var(--controls-w))"));
  assert.ok(padding >= 0, `.chrome-bar lacks the design padding 0 u-4 0 u-6: ${bar.join(" | ")}`);
  assert.ok(start > padding, `.chrome-bar does not start after the window controls: ${bar.join(" | ")}`);
  assertDeclarations(".chrome-bar__acts", ["gap:var(--u-1)"]);
});

test("the settings tab stays open behind the work screen: open and front are separate states", async () => {
  await startSettingsTab(null, {});
  // The page modules are imported after startSettingsTab selects the case settings-start: a module that reads the host when it loads,
  // such as performance.js, would otherwise load without the host (test/runtime/index.js).
  const settingsUi = await import("../settings-ui.js");
  assert.equal(typeof settingsUi.settingsTabOpen, "function", "the settings module does not export settingsTabOpen");
  settingsUi.openSettingsTab();
  assert.equal(settingsUi.settingsTabOpen(), true);
  assert.equal(settingsUi.settingsTabFront(), true);
  settingsUi.sendSettingsTabBack();
  assert.equal(settingsUi.settingsTabOpen(), true, "the settings tab closed when it went behind the work screen");
  assert.equal(settingsUi.settingsTabFront(), false, "the settings tab stayed in front after the work screen came to the front");
  settingsUi.openSettingsTab();
  assert.equal(settingsUi.settingsTabFront(), true);
  settingsUi.closeSettingsTab();
  assert.equal(settingsUi.settingsTabOpen(), false);
  assert.equal(settingsUi.settingsTabFront(), false);
});

// The close control draws the icon settings-close of the design .tchip-x and no text glyph. It runs after the test that starts the
// settings tab, which gives the page its document.
test("the close control of the settings chip draws the close icon and no text", async () => {
  const { chromeSettingsChipCloseElement } = await import("../components-shell.js");
  const close = chromeSettingsChipCloseElement(document, { name: "core.settings-tab.close", label: "설정 탭 닫기", icon: "settings-close" });
  assert.equal(close.querySelector("svg path")?.getAttribute("d"), "M4.5 4.5l7 7M11.5 4.5l-7 7", "the close control draws the icon settings-close");
  assert.equal(close.textContent, "", "the close control draws no text glyph");
});
