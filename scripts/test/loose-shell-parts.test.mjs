// The parts of the workbench shell that loose hand rules of the stylesheets drew (F1987-48): each part is a component of the spec, the page
// makes its element by the generated factory or apply function, and its look is the generated block, so no loose rule of its class stays.
// The test reads the spec, the page sources and the stylesheets of the repository; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { unplacedRules } from "../component-coverage.mjs";
import { drawnDifferences, stylesheetsOf } from "../loose-rules.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const specOf = (family, name) => JSON.parse(read(`docs/spec/components/${family}.json`)).components.find((each) => each.name === name);
const looseSelectors = () => unplacedRules().map((rule) => rule.selector.replace(/\s+/g, " "));
/**
 * What the stylesheets of the page draw apart on the elements of markup when the hand rule stands again at the end of its stylesheet,
 * by the oracle of scripts/loose-rules.mjs: an empty list means the generated blocks draw what the hand rule drew.
 */
const apartFromHand = (path, hand, markup) => {
  // The sheets in the order that the page links them, as the oracle cascades them (F1987-56.01).
  const sheets = stylesheetsOf().map((file) => file.path);
  const after = sheets.map(read);
  const before = sheets.map((each, at) => (each === path ? `${after[at]}\n${hand}\n` : after[at]));
  return drawnDifferences({ before, after, markup });
};
/** The text of the generated block of a component in a stylesheet, or null. */
const blockOf = (path, name) => new RegExp(`generated:begin ${name} [^\\n]*\\n([\\s\\S]*?)\\n/\\* generated:end ${name} \\*/`).exec(read(path))?.[1] ?? null;

test("the picker of the plane is pickerLayer, whose look hides it while it is hidden", () => {
  assert.equal(specOf("menu", "pickerLayer").look.hidden, true);
  assert.match(blockOf("packages/workbench/app.css", "pickerLayer") ?? "", /^\.picker\[hidden\]\{display:none\}$/m);
  const shell = read("packages/workbench/components-shell.js");
  assert.doesNotMatch(shell, /part\("div", "picker", "picker"/, "the plane makes the picker by hand");
  assert.match(shell, /pickerLayerApply\(part\("div", "picker"/);
  assert.ok(!looseSelectors().includes(".picker[hidden]"), "the loose rule .picker[hidden] stays");
  const markup = ['<main class="stage"><div class="plane"><div id="picker" class="picker" hidden></div><div id="picker2" class="picker"></div></div></main>'];
  assert.deepEqual(apartFromHand("packages/workbench/app.css", ".picker[hidden]{display:none}", markup), []);
});

test("the project home is homeScreen, whose look hides it while it is hidden", () => {
  assert.equal(specOf("home", "homeScreen").look.hidden, true);
  assert.match(blockOf("packages/workbench/home.css", "homeScreen") ?? "", /^\.home-screen\[hidden\]\{display:none\}$/m);
  assert.match(read("packages/workbench/components-shell.js"), /homeScreenApply\(part\("section", "home"/, "the shell makes the home by hand");
  assert.ok(!looseSelectors().includes("#home[hidden]"), "the loose rule #home[hidden] stays");
  const markup = ['<body data-screen="home"><section id="home" class="home-screen" hidden></section><section id="home2" class="home-screen"></section></body>'];
  assert.deepEqual(apartFromHand("packages/workbench/home.css", "#home[hidden]{display:none}", markup), []);
});

test("the work area and the work screen are workArea and workScreen, which grow from their content as flex auto", () => {
  assert.deepEqual(specOf("menu", "workArea").look, { flex: "auto", shrink: "height" });
  assert.deepEqual(specOf("menu", "workScreen").look, { direction: "column", flex: "auto", shrink: "both", position: "relative", hidden: true });
  assert.match(blockOf("packages/workbench/app.css", "workArea") ?? "", /^\.workarea\{display:flex;flex:1 1 auto;min-height:0\}$/m);
  assert.match(read("packages/workbench-mygo/src/components_chrome.go"), /func \(s \*Shell\) workScreen\(c \*ui\.Context, children func\(\)\) \{\n\tui\.Column\(c\)\.Grow\(1\)\.Shrink\(1\)\.MinWidth\(0\)\.MinHeight\(0\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_chrome.rs"), /pub struct WorkScreen \{/);
  const shell = read("packages/workbench/components-shell.js");
  assert.match(shell, /workAreaApply\(part\("div", "workarea"/);
  assert.match(shell, /workScreenApply\(part\("div", "work"/);
  for (const selector of [".workarea", ".work"]) assert.ok(!looseSelectors().includes(selector), `the loose rule ${selector} stays`);
});

test("the project tab row of the title bar is projectTabs, centered in the bar, which grows from its tabs and clips the rest", () => {
  const look = specOf("menu", "projectTabs").look;
  assert.deepEqual([look.alignSelf, look.alignItems, look.flex, look.clip, look.height, look.paddingBlock], ["center", "stretch", "auto", true, "chrome-row-h", ["tabs-pad"]]);
  assert.match(read("packages/workbench-mygo/src/components_chrome.go"), /func \(s \*Shell\) projectTabs\(c \*ui\.Context, children func\(\), inbodyscreenhome bool\) \{\n\trow := ui\.Row\(c\)[^\n]*\.AlignSelf\(ui\.Center\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_chrome.rs"), /pub struct ProjectTabs \{/);
  assert.match(read("packages/workbench/components-shell.js"), /projectTabsApply\(part\("div", "projectBar"/);
  for (const selector of [".tabs", ".tabs--project"]) assert.ok(!looseSelectors().includes(selector), `the loose rule ${selector} stays`);
});

test("the application background is appBackground, a plate of bg over the whole body behind every part", () => {
  assert.deepEqual(specOf("menu", "appBackground").look, { fill: "bg", cover: true, behind: true });
  assert.equal(blockOf("packages/workbench/app.css", "appBackground"), ".app-background{position:absolute;pointer-events:none;background:var(--bg);inset:0;z-index:-1}");
  assert.match(read("packages/workbench/components-shell.js"), /return appBackgroundElement\(part\("div", null, null, \{ "aria-hidden": "true" \}, doc\)\);/);
  assert.match(read("packages/workbench-mygo/src/components_chrome.go"), /func \(s \*Shell\) appBackground\(p \*ui\.Painter, rect ui\.Rect\)/);
  assert.ok(!looseSelectors().includes(".app-background"), "the loose rule .app-background stays");
});

// The settings tab is settingsTab, which grows in the work area beside the work screen and shrinks below its content, and whose look
// hides it while the settings tab is closed (F1987-56.02): home.css held both by hand, .settings-tab[hidden] and .settings-tab{flex}.
test("the settings tab is settingsTab, which grows in the work area and hides while it is hidden", () => {
  const look = specOf("settings", "settingsTab").look;
  assert.equal(look.flex, "auto");
  assert.equal(look.shrink, "both");
  assert.equal(look.hidden, true);
  const block = blockOf("packages/workbench/settings.css", "settingsTab") ?? "";
  assert.match(block, /^\.settings-tab\{[^}]*flex:1 1 auto;min-width:0;min-height:0[;}]/m);
  assert.match(block, /^\.settings-tab\[hidden\]\{display:none\}$/m);
  for (const selector of [".settings-tab", ".settings-tab[hidden]"]) assert.ok(!looseSelectors().includes(selector), `the loose rule ${selector} stays`);
  const markup = ['<div class="workarea"><section id="settingsTab" class="settings-tab" hidden></section><div class="work"></div></div>',
    '<div class="workarea"><section class="settings-tab"></section></div>'];
  const hand = ".settings-tab[hidden]{display:none}\n.settings-tab{flex:1 1 auto;min-width:0;min-height:0;overflow:auto;background:var(--bg)}";
  assert.deepEqual(apartFromHand("packages/workbench/home.css", hand, markup), []);
});

// The project home hides on the work screen by the holder context of the body (F1987-56.04): homeScreen holds {context: body, flag:
// screen, value: workspace, look: {hidden: true}}, which the page writes as body[data-screen="workspace"] .home-screen{display:none},
// in place of the hand rule body[data-screen=workspace] #home of home.css. mygo and gpuikit pass the flag from the screen in front,
// as the page sets body[data-screen] by screenOfWindow of settings-chip.js.
test("the project home hides on the work screen by the holder context of the body", () => {
  assert.deepEqual(specOf("home", "homeScreen").holders, [{ context: "body", flag: "screen", value: "workspace", look: { hidden: true } }]);
  assert.match(blockOf("packages/workbench/home.css", "homeScreen") ?? "", /^body\[data-screen="workspace"\] \.home-screen\{display:none\}$/m);
  assert.ok(!looseSelectors().includes("body[data-screen=workspace] #home"), "the loose rule body[data-screen=workspace] #home stays");
  const markup = ['<body data-screen="workspace"><section id="home" class="home-screen"></section><div id="workarea" class="workarea"></div></body>',
    '<body data-screen="home"><section id="home" class="home-screen"></section></body>'];
  assert.deepEqual(apartFromHand("packages/workbench/home.css", "body[data-screen=workspace] #home{display:none}", markup), []);
  assert.match(read("packages/workbench-mygo/src/home_page.go"), /s\.homeScreen\(c, func\(\) \{[\s\S]*?\}, !s\.inHome\(\) \|\| s\.settingsTabInFront\(\)\)/);
  assert.match(read("packages/workbench-gpuikit/src/components_home.rs"), /HomeScreen::new\(workspace, look\.frame\)/);
  assert.match(read("packages/workbench-gpuikit/src/home_page.rs"), /draw\.model\.screen\(\) != Screen::Home/);
});

// The project tab row of the title bar follows the frame text factor (F1987-56.06, docs/spec/text-size.md#rendering): projectTabs is a
// row of the frame, so the page zooms it under :root[data-frame-text], as the hand rule :root[data-frame-text] .chrome-bar >
// .tabs--project of app.css did, and mygo and gpuikit draw its height, its padding and its gap at the frame factor.
test("the project tab row is a row of the frame, which zooms by the frame text factor", () => {
  assert.equal(specOf("menu", "projectTabs").look.frame, true);
  assert.match(blockOf("packages/workbench/app.css", "projectTabs") ?? "", /^:root\[data-frame-text\] \.tabs\{zoom:var\(--frame-text\)\}$/m);
  assert.ok(!looseSelectors().includes(":root[data-frame-text] .chrome-bar > .tabs--project"), "the loose rule of the frame zoom of the project tabs stays");
  const markup = ['<header class="chrome-bar"><div id="projectBar" class="tabs tabs--project"></div></header>'];
  assert.deepEqual(apartFromHand("packages/workbench/app.css", ":root[data-frame-text] .chrome-bar > .tabs--project,\n:root[data-frame-text] .workarea > .tabs--project{zoom:var(--frame-text)}", markup), []);
  assert.match(read("packages/workbench-mygo/src/components_chrome.go"), /func \(s \*Shell\) projectTabs\(c \*ui\.Context, children func\(\), inbodyscreenhome bool\) \{\n\trow := ui\.Row\(c\)\.Height\(s\.frameLength\(s\.metrics\.chromeRowH\)\)/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_chrome.rs").split("pub struct ProjectTabs")[1].split("impl ParentElement")[0], /look\.unframed\(\)/);
});
