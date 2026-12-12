import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { copyFindings } from "../check-generated-copies.mjs";
import { KIT_CLASSES, VIEW_UI_FILES, kitStyle, viewUiFiles, viewUiFindings } from "../generate-view-ui.mjs";

function withTree(files, run) {
  const root = mkdtempSync(join(tmpdir(), "generated-copies-test-"));
  try {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(join(root, dirname(path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
    run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("a copy with the same bytes as its source has no finding", () => {
  withTree({ "src/a.json": "{}\n", "copy/a.json": "{}\n" }, (root) => {
    assert.deepEqual(copyFindings(root, [["src/a.json", "copy/a.json"]]), []);
  });
});

test("a copy that differs from its source is reported with both paths", () => {
  withTree({ "src/a.json": '{"k":1}\n', "copy/a.json": '{"k":0}\n' }, (root) => {
    assert.deepEqual(copyFindings(root, [["src/a.json", "copy/a.json"]]), [
      "copy/a.json: the tracked copy differs from its source src/a.json",
    ]);
  });
});

test("a missing copy is reported with its source", () => {
  withTree({ "src/a.json": "{}\n" }, (root) => {
    assert.deepEqual(copyFindings(root, [["src/a.json", "copy/a.json"]]), [
      "copy/a.json: the tracked copy is missing; its source is src/a.json",
    ]);
  });
});

// The view component kit (scripts/generate-view-ui.mjs): the tracked files of plugin-api follow the form components of the workbench, and a
// change of a source without a new generation is a finding that names the file.
// settings-components.js holds the generated block of the surface that the kit copies beside the shapes (F1987-40.22).
const KIT_SOURCES = ["packages/workbench/components-form.js", "packages/workbench/settings-components.js", "packages/workbench/settings.css", "packages/workbench/components-room.js",
  "packages/workbench/room.css", "packages/workbench/app.css",
  // The frames of a view, which the kit copies as ui-frames.js and ui-frames-style.js (F1987-71.42).
  "packages/workbench/components-frames.js", "packages/workbench/frames.css",
  "packages/workbench/workbench.json", "packages/workbench/settings.js", "packages/workbench/icons.js", "packages/workbench/chrome-metrics.js",
  "packages/workbench/theme-tokens.js", "packages/workbench/accent-foreground.js", "packages/workbench/scale.js",
  // The kit copies the generated block settingsSurface of the settings components (F1987-40.22).
  "packages/workbench/settings-components.js"];

/** A tree with the sources of the kit and the generated files as the repository holds them. */
function kitTree() {
  const repository = fileURLToPath(new URL("../../", import.meta.url));
  const files = {};
  for (const path of [...KIT_SOURCES, ...Object.values(VIEW_UI_FILES)]) files[path] = readFileSync(join(repository, path), "utf8");
  return files;
}

test("the tracked files of the view component kit are what the workbench sources generate", async () => {
  assert.deepEqual(await viewUiFindings(), []);
});

// The components of the family room are drawn by the clubhouse plugin, so the kit carries them: ui-room.js is the copy of
// components-room.js and ui-room-style.js the rules of room.css with the values that they read (F1987).
test("the kit carries the room components of components-room.js and room.css", async () => {
  assert.equal(VIEW_UI_FILES.room, "packages/plugin-api/ui-room.js");
  assert.equal(VIEW_UI_FILES.roomStyle, "packages/plugin-api/ui-room-style.js");
  const files = await viewUiFiles();
  const repository = fileURLToPath(new URL("../../", import.meta.url));
  assert.equal(files[VIEW_UI_FILES.room], readFileSync(join(repository, "packages/workbench/components-room.js"), "utf8"));
  assert.match(files[VIEW_UI_FILES.roomStyle], /export const ROOM_STYLE = /);
  const { css } = kitStyle({ settingsCss: ".room-bubble {\n  color: var(--fg);\n  gap: var(--space-1);\n}\n.set-btn {\n  color: red;\n}\n", appCss: "",
    chrome: { "space-1": "4px", "set-pop-gap": "4px", "set-pop-edge": "8px" }, tokens: new Set(["--fg"]), classes: ["room-bubble"] });
  assert.equal(css, ":where(.room-bubble) {\n  --space-1: 4px;\n}\n\n.room-bubble {\n  color: var(--fg);\n  gap: var(--space-1);\n}\n");
});

for (const [source, edit, generated] of [
  // A rule of a kit class, which the kit stylesheet takes, whatever form the generated blocks of settings.css write.
  ["packages/workbench/settings.css", (text) => `${text}\n.set-badge {\n  outline: 0;\n}\n`, VIEW_UI_FILES.style],
  ["packages/workbench/components-form.js", (text) => `${text}\n// a change of the shapes\n`, VIEW_UI_FILES.shapes],
  ["packages/workbench/components-room.js", (text) => `${text}\n// a change of the room shapes\n`, VIEW_UI_FILES.room],
  ["packages/workbench/room.css", (text) => `${text}\n.room-probe {\n  color: var(--fg);\n}\n`, VIEW_UI_FILES.roomStyle],
  ["packages/workbench/components-frames.js", (text) => `${text}\n// a change of the frame shapes\n`, VIEW_UI_FILES.frames],
  ["packages/workbench/frames.css", (text) => `${text}\n.sok-probe {\n  color: var(--fg);\n}\n`, VIEW_UI_FILES.framesStyle],
  ["packages/workbench/workbench.json", (text) => text.replace('"settings-close": {"svg": "', '"settings-close": {"svg": "<path d=\\"M1 1\\"/>'), [VIEW_UI_FILES.icons, VIEW_UI_FILES.declaration]],
]) {
  test(`a change of ${source} that is not generated again is a finding of ${generated}`, async () => {
    const files = kitTree();
    const changed = edit(files[source]);
    assert.notEqual(changed, files[source], `the edit changes nothing in ${source}`);
    files[source] = changed;
    const root = mkdtempSync(join(tmpdir(), "generated-copies-kit-"));
    try {
      for (const [path, text] of Object.entries(files)) {
        mkdirSync(join(root, dirname(path)), { recursive: true });
        writeFileSync(join(root, path), text);
      }
      assert.deepEqual(await viewUiFindings(root), [generated].flat().map((path) => `${path}: the generated file differs from its workbench sources; node scripts/generate-view-ui.mjs writes it`));
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
}

test("the kit takes the selectors of a rule that name only kit classes, and the values that they read from the chrome metrics and app.css", () => {
  const { css, properties } = kitStyle({
    settingsCss: ".set-btn,\n.set-menu .set-btn {\n  height: var(--field-h);\n  color: var(--fg);\n  gap: var(--gap);\n}\n.set-menu {\n  width: var(--w);\n}\n",
    appCss: ":root{--gap:var(--space-1)}\n.other{color:red}\n",
    chrome: { "field-h": "28px", "space-1": "4px", "w": "1px", "set-pop-gap": "4px", "set-pop-edge": "8px" },
    tokens: new Set(["--fg"]),
  });
  assert.deepEqual([...properties], [["--field-h", "28px"], ["--gap", "var(--space-1)"], ["--space-1", "4px"]]);
  assert.equal(css, `:where(${KIT_CLASSES.map((name) => `.${name}`).join(", ")}) {\n  --field-h: 28px;\n  --gap: var(--space-1);\n  --space-1: 4px;\n}\n\n.set-btn {\n  height: var(--field-h);\n  color: var(--fg);\n  gap: var(--gap);\n}\n`);
  assert.throws(() => kitStyle({ settingsCss: ".set-btn {\n  color: var(--nowhere);\n}\n", appCss: "", chrome: { "set-pop-gap": "4px", "set-pop-edge": "8px" }, tokens: new Set() }),
    /the kit reads --nowhere, which is no theme token, no chrome metric, no step of the scale and no :root value of app.css/);
});

// A plugin draws the parts of the kit with the steps of the scale that the page reads, so the kit carries the CSS value of each step
// that a rule reads, computed from the theme tokens --size and --r that every view receives (docs/spec/host-parity.md#the-scale).
test("the kit carries the steps of the scale that its rules read, as the values that the page root sets", async () => {
  const { scaleProperties } = await import("../../packages/workbench/scale.js");
  const steps = scaleProperties();
  const { properties } = kitStyle({
    settingsCss: ".set-btn {\n  padding: var(--u-2);\n  font-size: var(--size-small);\n  line-height: var(--line-small);\n}\n",
    appCss: "",
    chrome: { "set-pop-gap": "4px", "set-pop-edge": "8px" },
    tokens: new Set(["--size", "--r"]),
  });
  assert.deepEqual([...properties], [["--u-2", steps["u-2"]], ["--size-small", steps["size-small"]], ["--line-small", steps["line-small"]]]);
  assert.throws(() => kitStyle({ settingsCss: ".set-btn {\n  color: var(--nowhere);\n}\n", appCss: "", chrome: { "set-pop-gap": "4px", "set-pop-edge": "8px" }, tokens: new Set() }),
    /the kit reads --nowhere, which is no theme token, no chrome metric, no step of the scale and no :root value of app.css/);
});

test("the kit keeps a container query with the rules of the kit inside it and the values that they read, and leaves out another at-rule", () => {
  const { css, properties } = kitStyle({
    settingsCss: "@container (max-width: 479.98px) {\n  .set-row {\n    gap: var(--space-1);\n  }\n\n  .set-menu .set-row {\n    width: 0;\n  }\n}\n" +
      "@container (max-width: 99px) {\n  .set-menu {\n    width: 0;\n  }\n}\n@media (max-width: 9px) {\n  .set-row {\n    width: 0;\n  }\n}\n",
    appCss: "",
    chrome: { "space-1": "4px", "set-pop-gap": "4px", "set-pop-edge": "8px" },
    tokens: new Set(),
  });
  assert.deepEqual([...properties], [["--space-1", "4px"]]);
  assert.equal(css, `:where(${KIT_CLASSES.map((name) => `.${name}`).join(", ")}) {\n  --space-1: 4px;\n}\n\n@container (max-width: 479.98px) {\n  .set-row {\n    gap: var(--space-1);\n  }\n}\n`);
});

// The kit copies the generated blocks of the page stylesheets, so each rule and each value of its stylesheets stands in the block of the
// component that draws it, under the markers of that block, as ui-shapes.js copies components-form.js (F1987-71.40). The rules that the page
// draws outside a block, ROW_WIDTH_RULES of chrome-metrics.js, are the only drawing of the kit stylesheets outside a block.
test("each drawing site of the kit stylesheets stands in the generated block of the page that draws it", async () => {
  const { javascriptRawFacts } = await import("../parity/facts-js.mjs");
  const { generatedBlocks } = await import("../parity/facts.mjs");
  const { ROW_WIDTH_RULES } = await import("../../packages/workbench/chrome-metrics.js");
  const repository = fileURLToPath(new URL("../../", import.meta.url));
  const pageBlocks = new Set(["packages/workbench/settings.css", "packages/workbench/room.css"]
    .flatMap((path) => [...readFileSync(join(repository, path), "utf8").matchAll(/generated:begin (\w+)/g)].map((match) => match[1])));
  const files = await viewUiFiles();
  const hand = {};
  for (const path of [VIEW_UI_FILES.style, VIEW_UI_FILES.roomStyle]) {
    const text = files[path];
    const block = generatedBlocks(text);
    const sites = javascriptRawFacts({ file: path, text }).drawing.map((site) => ({ ...site, block: block(site.line) }));
    assert.ok(sites.length > 0, `${path} draws nothing`);
    for (const { block: name } of sites) if (name !== null) assert.ok(pageBlocks.has(name), `${path} names the block ${name}, which no page stylesheet holds`);
    hand[path] = sites.filter(({ block: name }) => name === null).map(({ where }) => where.replace(/^<file> /, "")).filter((where) => !where.startsWith(":where("));
  }
  const rowWidth = javascriptRawFacts({ file: "row-width.js", text: `const x = ${JSON.stringify(ROW_WIDTH_RULES)};` }).drawing.map(({ where }) => where.replace(/^<file> /, ""));
  assert.deepEqual(hand, { [VIEW_UI_FILES.style]: rowWidth, [VIEW_UI_FILES.roomStyle]: [] });
});

// A property that a rule reads with a fallback is set at run time by the code that owns it, as the measured top of the frame of a modal,
// and the fallback is the value before that; the kit declares only the values of the fallback (F1987-71.45).
test("the kit declares the values of the fallback of a property that a rule reads with one, and not the property itself", () => {
  const { properties } = kitStyle({
    settingsCss: ".set-btn {\n  top: var(--set-btn-top, var(--space-1));\n}\n",
    appCss: "",
    chrome: { "space-1": "4px", "set-pop-gap": "4px", "set-pop-edge": "8px" },
    tokens: new Set(),
  });
  assert.deepEqual([...properties], [["--space-1", "4px"]]);
  assert.throws(() => kitStyle({ settingsCss: ".set-btn {\n  top: var(--set-btn-top);\n}\n", appCss: "", chrome: { "set-pop-gap": "4px", "set-pop-edge": "8px" }, tokens: new Set() }),
    /the kit reads --set-btn-top, which is no theme token/);
});
