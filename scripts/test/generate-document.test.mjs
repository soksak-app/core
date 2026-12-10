// The document part (F1987-49.01): the look of the document of a workbench window, which every host draws at its root. The page writes it
// as the document rules of app.css (the color scheme of the root, the border box of every element, the height of html and body, the
// font, the colors and the whole words of the body, the font of the controls and the focus ring of a button), mygo takes it as the root
// column of its window and the focus ring of its theme, and gpuikit as the root of its window. The focused card stands over the rail by
// the level of its frame, which the page writes as the z-index of the card.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf, readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

const documentPart = (look = {}) => ({
  name: "sampleDocument",
  family: "menu",
  summary: "the document of a sample window",
  element: null,
  role: null,
  params: [],
  parts: { kind: "document" },
  look: { scheme: "dark", fill: "bg", color: "fg", line: "line-height", focus: "focus", ring: "focus-outline", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-document" } },
});
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("the reader takes a document of theme tokens and chrome metrics and refuses another value", () => {
  assert.doesNotThrow(() => readOne(documentPart()));
  assert.throws(() => readOne(documentPart({ fill: "nothing" })), /the look fill nothing is no theme token/);
  assert.throws(() => readOne(documentPart({ ring: "nothing" })), /the look ring nothing is no chrome metric/);
  assert.throws(() => readOne(documentPart({ scheme: "blue" })), /the look scheme blue is not dark or light/);
  assert.throws(() => readOne(documentPart({ weight: "weight-strong" })), /weight/);
});

test("the page writes the document rules from the look", () => {
  const css = write("page", "css")(readOne(documentPart())).split("\n");
  assert.deepEqual(css, [
    ":root{color-scheme:dark}",
    "*{box-sizing:border-box}",
    "html,body{height:var(--fill)}",
    "body{margin:0;background:transparent;color:var(--fg);word-break:keep-all;font:var(--size)/var(--line-height) var(--font);letter-spacing:var(--letter-spacing);box-sizing:border-box;display:flex;flex-direction:column;overflow:hidden;isolation:isolate;position:relative}",
    "button,input,select,textarea{font:inherit;letter-spacing:inherit}",
    "button:focus-visible{outline:var(--focus-outline) solid var(--focus);outline-offset:calc(0px - var(--focus-outline))}",
  ]);
});

test("mygo takes the root column of its window and the colors, the font and the focus ring of its theme from the look", () => {
  const go = write("mygo", "go")(readOne(documentPart()));
  assert.match(go, /func \(s \*Shell\) sampleDocument\(c \*ui\.Context, width, height float32\) ui\.Element \{\n\treturn ui\.Column\(c\)\.Size\(width, height\)\.Background\(s\.palette\.Bg\)\.TextColor\(s\.palette\.Fg\)\.KeepAll\(\)\.Clip\(\)\n\}/);
  assert.match(go, /func \(s \*Shell\) sampleDocumentTheme\(theme \*ui\.Theme\) \{/);
  assert.match(go, /theme\.Background, theme\.Text, theme\.Font = s\.palette\.Bg, s\.palette\.Fg, s\.fontFamily\(\)/);
  assert.match(go, /outline := float32\(s\.options\.Declared\.ChromeNumber\("focus-outline", "px"\)\)/);
  assert.match(go, /theme\.Focus, theme\.FocusRingWidth, theme\.FocusRingOffset = s\.palette\.Focus, outline, -outline/);
});

test("gpuikit takes the root of its window from the look", () => {
  const rust = write("gpuikit", "rust")(readOne(documentPart()));
  assert.match(rust, /pub fn sample_document\(look: &FrameLook, font: &FontStack\) -> gpui_kit::Div \{/);
  assert.match(rust, /\.bg\(look\.palette\.bg\)/);
  assert.match(rust, /\.text_color\(look\.palette\.fg\)/);
  assert.match(rust, /\.stack_font\(font\)/);
});

test("the page writes the level of the focused card of a frame of the card identity", () => {
  const frame = {
    name: "sampleFrame", family: "card", summary: "the frame of a sample card", element: null, role: null, params: [], parts: { kind: "frame" },
    look: { fill: "card", edge: "edge", focus: "focus", rows: ["head-h", "foot-h"], focusLevel: "divider" }, states: [], behaviors: [],
    targets: { page: { class: "sample-card", focused: "focused", identity: "card-id" } },
  };
  const css = write("page", "css")(readOne(frame)).split("\n");
  assert.ok(css.includes("[data-card-id][data-focused=true]{z-index:4}"), css.join("\n"));
  assert.throws(() => readOne({ ...frame, look: { ...frame.look, focusLevel: "nothing" } }), /the look focusLevel nothing is no level/);
});

test("every host takes the document of the window from the generated documentRoot", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json")).components.find((component) => component.name === "documentRoot");
  assert.equal(menu?.parts.kind, "document", "menu.json declares no document documentRoot");
  const card = JSON.parse(read("docs/spec/components/card.json")).components.find((component) => component.name === "cardFrame");
  assert.equal(card.look.focusLevel, "divider", "the frame of a card names no level of its focus");
  // The rules of app.css outside its generated blocks name none of the document rules, the focused card or the error mark, which no
  // page code sets (shown-errors.js shows an error as a notice).
  const css = read("packages/workbench/app.css");
  const lines = css.split("\n");
  const inside = new Set([...blocksOf(css, "app.css").values()].flatMap(({ start, end }) => Array.from({ length: end - start + 1 }, (_, at) => start + at)));
  const hand = lines.filter((_, at) => !inside.has(at)).join("\n").replace(/\/\*[\s\S]*?\*\//g, "");
  const heads = [...hand.matchAll(/(^|\})\s*([^{}@]+?)\s*\{/g)].map((match) => match[2].trim());
  for (const head of ["*", "html,body", "body", "button,input,select,textarea", "button:focus-visible", "[data-card-id][data-focused=true]", "[data-error]"]) {
    assert.ok(!heads.includes(head), `app.css keeps the hand rule ${head}`);
  }
  assert.ok(!/:root\{[^}]*color-scheme/.test(hand), "app.css keeps the color scheme of the root by hand");
  assert.ok(read("packages/workbench-mygo/src/components_chrome.go").includes("s.binder.Watched(s.documentRoot(c, width, height))"), "mygo draws the root of the window by hand");
  assert.ok(read("packages/workbench-mygo/src/shell.go").includes("s.documentRootTheme(&theme)"), "mygo sets the focus ring of its theme by hand");
  assert.ok(read("packages/workbench-gpuikit/src/components_chrome.rs").includes("document_root(&self.look, &self.font)"), "gpuikit draws the root of the window by hand");
});
