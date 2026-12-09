// The suggestion list of a field (F1987-6.92, docs/spec/host-parity.md#components-from-one-spec): a field may name in suggest an options
// parameter whose choices it lists above itself at its start, as the mention list of the room composer. Down and Up move the highlighted
// choice round at the ends, Enter chooses it, a press chooses the choice under it, and Escape hides the list until its choices change; the
// caller computes the choices and hears the choice. The page writes a list after the field, mygo a PopoverBase attached to the top start of
// the field and gpuikit an absolute list over the top of a relative wrap. This test runs only the page, mygo and gpuikit writers of
// scripts/generate-components.mjs on sample components and reads the declaration; it starts no process and does not reach the writer of
// the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

const SUGGEST = {
  options: "people", element: "person",
  list: { look: { padding: ["u-1"], border: "edge", radius: "r-2", background: "card", gap: "u-1", maxHeight: "u-32" } },
  item: { look: { height: "u-6", padding: ["u-0", "u-2"], radius: "r-1", color: "fg" }, states: [{ state: "highlighted", look: { background: "bg4" } }] },
};
/** A text area of the family room whose suggest is suggest. */
const field = (suggest = SUGGEST, params = []) => ({
  name: "sampleComposer", family: "room", summary: "a sample composer", element: "name", role: "textbox",
  params: [{ name: "name", kind: "element" }, { name: "value", kind: "text" }, { name: "people", kind: "options" }, { name: "person", kind: "element" }, ...params],
  parts: { kind: "field", value: "value", type: "text", rows: 1, maxRows: 8, suggest },
  look: { size: "size-base", color: "fg", border: "edge", radius: "r-2" }, states: [], behaviors: [],
  targets: { page: { class: "sample-composer" } },
});

test("the reader takes a suggest of an options parameter, an element of its items, a list look and a highlighted item", () => {
  assert.doesNotThrow(() => one(field()));
  assert.throws(() => one(field({ ...SUGGEST, options: "value" })), /its suggest lists value, which is no options parameter/);
  assert.throws(() => one(field({ ...SUGGEST, element: "value" })), /its suggest names its items by value, which is no element parameter/);
  assert.throws(() => one(field({ ...SUGGEST, list: { look: { ...SUGGEST.list.look, shadow: "pop" } } })), /the suggest list look has the unknown field shadow/);
  assert.throws(() => one(field({ ...SUGGEST, list: { look: { ...SUGGEST.list.look, gap: undefined } } })), /the suggest list look needs padding, border, radius, background, gap and maxHeight/);
  assert.throws(() => one(field({ ...SUGGEST, item: { ...SUGGEST.item, states: [] } })), /the suggest item needs the state highlighted/);
  assert.throws(() => one(field({ ...SUGGEST, item: { ...SUGGEST.item, states: [{ state: "checked", look: {} }] } })), /the suggest item has the state checked/);
});

test("the page lists the choices after the field, above it at its start, and moves, chooses and hides by the keys", () => {
  const js = write("page", "js")(one(field()));
  assert.match(js, /people = \[\], person, choose = \(\) => \{\}/);
  assert.match(js, /list\.className = "sample-composer-sug";/);
  assert.match(js, /list\.setAttribute\("role", "listbox"\);/);
  assert.match(js, /item\.dataset\.expose = person;/);
  assert.match(js, /if \(event\.key === "ArrowDown" \|\| event\.key === "ArrowUp"\) \{/);
  assert.match(js, /\} else if \(event\.key === "Enter" && !event\.isComposing\) \{/);
  assert.match(js, /\} else if \(event\.key === "Escape"\) \{/);
  assert.match(js, /el\.suggest = \(next\) => \{/);
  const css = write("page", "css")(one(field()));
  assert.match(css, /:where\(:has\(> \.sample-composer\)\)\{position:relative\}/);
  assert.match(css, /\.sample-composer-sug\{position:absolute;left:0;bottom:calc\(100% \+ var\(--u-1\)\);[^}]*max-height:var\(--u-32\);overflow-y:auto;[^}]*background:var\(--card\);border:var\(--bw\) solid var\(--edge\);border-radius:var\(--r-2\)/);
  assert.match(css, /\.sample-composer-opt--hi\{background:var\(--bg4\)\}/);
});

test("the page flips the list below the field where the window has no room above it and more below", () => {
  const js = write("page", "js")(one(field()));
  assert.match(js, /const box = list\.getBoundingClientRect\(\);/);
  assert.match(js, /if \(box\.top < 0 && doc\.defaultView\.innerHeight - near\.bottom > near\.top\) list\.classList\.add\("sample-composer-sug--below"\);/);
  const css = write("page", "css")(one(field()));
  assert.match(css, /\.sample-composer-sug--below\{top:calc\(100% \+ var\(--u-1\)\);bottom:auto\}/);
});

test("mygo attaches a popover of the choices to the top start of the field", () => {
  const go = write("mygo", "go")(one(field()));
  assert.match(go, /func \(s \*Shell\) sampleComposer\(c \*ui\.Context, name string, value \*string, people \[\]RadioChoice, person string, choose func\(value string\)/);
  assert.match(go, /ui\.PopoverBase\(c, field, &open, func\(panel ui\.Element\) \{/);
  assert.match(go, /panel\.AttachTo\(field, ui\.AnchorTopStart, ui\.AnchorBottomStart\)\.AttachEdgeMargin\(0\)\.Margin/);
  assert.match(go, /field\.Shortcut\(0, ui\.KeyDown\)/);
  assert.match(go, /field\.Shortcut\(0, ui\.KeyEnter\)/);
  assert.match(go, /field\.Shortcut\(0, ui\.KeyEscape\)/);
  assert.match(go, /s\.binder\.Bound\(ui\.Row\(c\), person\)\.Role\(ui\.RoleOption\)/);
});

test("gpuikit places the choices on the top of the field by a Positioner that flips, and takes the keys before the text area", () => {
  const rust = write("gpuikit", "rust")(one(field()));
  assert.match(rust, /people: Vec<crate::components_controls::SelectOption>,/);
  assert.match(rust, /choose: Option<Rc<dyn Fn\(SharedString, &mut Window, &mut App\)>>,/);
  assert.doesNotMatch(rust, /\.bottom\(gpui_kit::relative\(1\.\)\)/);
  assert.match(rust, /gpui_kit::deferred\(\s*gpui_kit::base::Positioner::side\(bounds\)\s*\.placement\(gpui_kit::base::Placement::Top\)\s*\.align\(gpui_kit::base::Align::Start\)\s*\.offset\(self\.look\.step\("u-1"\)\)\s*\.margin\(gpui_kit::px\(0\.\)\)/);
  assert.match(rust, /\.on_prepaint\(/);
  assert.match(rust, /\.capture_key_down\(/);
  assert.match(rust, /"down" =>/);
  assert.match(rust, /"enter" =>/);
  assert.match(rust, /"escape" =>/);
  assert.match(rust, /\.role\("option"\)/);
});
