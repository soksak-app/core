// A holder rule of the document context (F1987-51.03, docs/spec/host-parity.md#components-from-one-spec): a look that the root or the
// body draws over a part while it holds a data condition, as body[data-screen=home] .chrome-bar__acts{margin-left:auto} on the page.
// The entry names its context (root or body), its flag and its value; the page writes the selector of the context, mygo and gpuikit take
// the held flag in<context><flag><value>, which the shell passes from its document state. A held row takes push end too.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const MENU = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/menu.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

const tools = (holders) => ({
  name: "sampleTools",
  family: "menu",
  summary: "sample tools",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { gap: "u-1", align: "center", fixed: true },
  states: [],
  holders,
  behaviors: [],
  targets: { page: { class: "sample-tools" } },
});
const HOME = [{ context: "body", flag: "screen", value: "home", look: { push: "end" } }];
const read = (holders) => readSpec({ components: [tools(holders)] }, DECLARATION)[0];

test("the reader takes a context of the root or the body with a data flag and refuses the rest", () => {
  assert.doesNotThrow(() => read(HOME));
  assert.doesNotThrow(() => read([{ context: "root", flag: "frame-text", look: { push: "end" } }]));
  assert.throws(() => read([{ ...HOME[0], context: "html" }]), /the context html is not root or body/);
  assert.throws(() => read([{ ...HOME[0], flag: undefined }]), /the context body needs a data flag/);
  assert.throws(() => read([{ ...HOME[0], holder: "chromeBar" }]), /a context names no holder/);
  assert.throws(() => read([{ ...HOME[0], look: { push: "start" } }]), /push start is not end/);
});

test("the page draws the look under the context in its condition", () => {
  const css = write("page", "css")(read(HOME)).split("\n");
  assert.ok(css.includes('body[data-screen="home"] .sample-tools{margin-left:auto}'), css.join("\n"));
  const root = write("page", "css")(read([{ context: "root", flag: "frame-text", look: { push: "end" } }])).split("\n");
  assert.ok(root.includes(":root[data-frame-text] .sample-tools{margin-left:auto}"), root.join("\n"));
});

test("mygo and gpuikit take the flag of the context and push the row while it is set", () => {
  const go = write("mygo", "go")(read(HOME));
  assert.ok(/inbodyscreenhome bool/.test(go), go);
  assert.ok(/if inbodyscreenhome \{\n\t\trow\.Margin\(0, 0, 0, ui\.Auto\)/.test(go), go);
  const rust = write("gpuikit", "rust")(read(HOME));
  assert.ok(rust.includes("inbodyscreenhome: bool"), rust);
  assert.ok(/\.when\(self\.inbodyscreenhome, \|row\| row\.ml_auto\(\)\)/.test(rust), rust);
});

test("the tools of the title bar take the push of the project home from the spec", () => {
  const entry = MENU.components.find((each) => each.name === "chromeTools").holders;
  assert.deepEqual(entry, HOME);
});

// The shells pass the flag of the project home from the screen in front, as the page sets body[data-screen] (screenOfWindow of
// settings-chip.js): the home is in front while the window browses or has no opened project and the settings tab is not in front.
test("mygo and gpuikit pass the project home flag where they draw the tools of the title bar", () => {
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/components_chrome.go"), "utf8");
  assert.match(go, /s\.chromeTools\(c, func\(\) \{ s\.drawChromeActs\(c, browsing\) \}, browsing && !s\.settingsTabInFront\(\)\)/);
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/chrome.rs"), "utf8");
  assert.match(rust, /ChromeTools::new\(screen == Screen::Home, look\)/);
});
