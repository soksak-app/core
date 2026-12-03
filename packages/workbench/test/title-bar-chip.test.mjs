// The title bar of the web workbench follows the design of the settings tab: the settings chip (.tchip) with its states, the separator
// (.tb-sep) and the spacing of the tools and the bar (docs/design/settings-projects-plugins.html). The lengths are the title-bar keys of workbench.json.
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

test("the inactive settings chip is the design .tchip: the ink fg2, a transparent border and background, and the title-bar chip keys", () => {
  assertDeclarations(".settings-chip__open", [
    "color:var(--fg2)",
    "border:var(--bw) solid transparent",
    "background:transparent",
    "height:var(--title-bar-chip-h)",
    "padding:0 var(--title-bar-chip-pad)",
    "gap:var(--title-bar-chip-gap)",
    "font-family:var(--ui-mono-font)",
  ]);
});

// The close control of the chip is the design .tchip-x: a square of title-bar-chip-x with the radius set-r-in in fg3, title-bar-chip-x-end
// before the end of the group, the icon settings-close, and the chip and the close control stand with no gap between them (.tgroup).
test("the close control of the settings chip is the design square with the close icon, right after the chip", async () => {
  assertDeclarations(".settings-chip__close", [
    "width:var(--title-bar-chip-x)",
    "height:var(--title-bar-chip-x)",
    "margin-right:var(--title-bar-chip-x-end)",
    "border-radius:var(--set-r-in)",
    "color:var(--fg3)",
    "padding:0",
  ]);
  assertDeclarations(".settings-chip__close:hover", ["background:var(--line2)", "color:var(--fg)"]);
  assert.match(rule(".settings-chip"), /gap:0/, "the chip and its close control stand with no gap");
});

test("the separator of the tools is the design .tb-sep: sized by the separator keys and the line2 token", () => {
  assertDeclarations(".chrome-sep", ["height:var(--title-bar-sep-h)", "margin:0 var(--title-bar-sep-mx)", "background:var(--line2)"]);
});

test("the bar ends with the design right padding and the tools are the design tools gap apart", () => {
  assertDeclarations(".chrome-bar", ["padding:0 var(--title-bar-pad-r) 0 calc(var(--space-3) + var(--controls-w))"]);
  assertDeclarations(".chrome-bar__acts", ["gap:var(--title-bar-tools-gap)"]);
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
  const { chipClose } = await import("../settings-components.js");
  const close = chipClose();
  assert.equal(close.querySelector("svg path")?.getAttribute("d"), "M4.5 4.5l7 7M11.5 4.5l-7 7", "the close control draws the icon settings-close");
  assert.equal(close.textContent, "", "the close control draws no text glyph");
});
