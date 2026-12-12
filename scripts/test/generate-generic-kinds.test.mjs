// The generic kinds of a spec surface (docs/spec/spec-renderer.md#generic-kinds): one component spec of the family generic draws each kind
// on every host, the page workbench, mygo and gpuikit, and the plugin kit builds each kind; the shared cases of
// docs/spec/cases/spec-kinds.json name each kind and member. This test spawns nothing: it reads the spec and calls the writers.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { FAMILIES, SPEC_KIND_FILES, repositorySpec, specKindFiles } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const CASES = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/cases/spec-kinds.json"), "utf8"));
// The kinds of the table of the generic kinds; Each and Switch resolve in the renderer and draw no element of their own.
const KINDS = ["Card", "Avatar", "Text", "Divider", "ElapsedText", "ChoiceGroup", "Button", "Select", "TextArea", "Each", "Column", "Row", "List", "RichText", "Dot", "Chip", "Progress", "Badge"];
const RESOLVED = ["Each"];
const DRAWN = KINDS.filter((kind) => !RESOLVED.includes(kind));
const files = specKindFiles(repositorySpec());

test("the shared cases name every generic kind and give each a case", () => {
  assert.deepEqual(CASES.kinds, KINDS);
  const members = new Set(CASES.cases.map((each) => each.member.split(".")[0]));
  for (const kind of KINDS) assert.ok(members.has(kind), kind);
  for (const member of ["Text.when", "Button.press", "ChoiceGroup.select", "Select.select", "TextArea.commit", "TextArea.suggest", "List.stick", "List.virtual", "List.when", "ElapsedText.start", "RichText.onAccent"]) {
    assert.ok(CASES.cases.some((each) => each.member === member), member);
  }
});

test("the family generic is drawn by every host", () => {
  const row = FAMILIES.generic;
  assert.ok(row !== undefined, "FAMILIES.generic");
  for (const host of ["page", "mygo", "gpuikit"]) assert.equal(typeof row[host], "string", host);
});

test("each drawn generic kind is one component of the family generic under its kind", () => {
  // A component of the family of no kind is a part of a kind (the suggestion list of a TextArea, the row of a List), no kind of its own.
  const generic = repositorySpec().filter((component) => component.family === "generic" && component.kind !== undefined);
  assert.deepEqual(generic.map((component) => component.kind).sort(), [...DRAWN].sort());
  for (const part of ["genericSuggest", "genericListRow"]) {
    assert.doesNotMatch(files[SPEC_KIND_FILES.mygo], new RegExp(`kinds\\["${part}"\\]`), part);
    assert.doesNotMatch(files[SPEC_KIND_FILES.page], new RegExp(`  "${part}": `), part);
  }
});

test("every host has one drawer under the name of each drawn generic kind", () => {
  for (const kind of DRAWN) {
    assert.equal(files[SPEC_KIND_FILES.mygo].split(`kinds[${JSON.stringify(kind)}] = `).length, 2, `mygo ${kind}`);
    assert.equal(files[SPEC_KIND_FILES.gpuikit].split(`kinds.insert(${JSON.stringify(kind)}.into(), `).length, 2, `gpuikit ${kind}`);
    assert.equal(files[SPEC_KIND_FILES.page].split(`  ${JSON.stringify(kind)}: (doc, n, children, ctx) => `).length, 2, `page ${kind}`);
  }
});

test("every renderer resolves Each into its item once per element", () => {
  const sources = {
    mygo: readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/spec_surface.go"), "utf8"),
    gpuikit: readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/spec_surface.rs"), "utf8"),
    page: readFileSync(join(REPOSITORY, "packages/workbench/spec-surface.js"), "utf8"),
  };
  for (const [host, text] of Object.entries(sources)) assert.match(text, /"Each"/, host);
});

test("no drawer of a generic kind runs a timer of its own; an elapsed text reads the frame clock of its host", () => {
  for (const [path, text] of Object.entries(files)) assert.doesNotMatch(text, /setInterval|setTimeout|time\.NewTicker|time\.AfterFunc|Timer::/, path);
  assert.match(files[SPEC_KIND_FILES.page], /"ElapsedText": [^\n]*ctx\.clock/);
  assert.match(files[SPEC_KIND_FILES.mygo], /kinds\["ElapsedText"\] = [^\n]*\n[^\n]*s\.specClock\(/);
  assert.match(files[SPEC_KIND_FILES.gpuikit], /kinds\.insert\("ElapsedText"\.into\(\), [^\n]*spec_clock\(/);
});

test("the plugin kit builds each generic kind", async () => {
  const kit = await import("../../packages/plugin-api/ui-kinds.js");
  for (const kind of KINDS) {
    assert.equal(typeof kit[kind], "function", kind);
  }
  assert.deepEqual(kit.Text({ text: "hi", tone: "muted" }), { kind: "Text", props: { text: "hi", tone: "muted" } });
  assert.deepEqual(kit.Row(kit.Text({ text: "a" })), { kind: "Row", children: [{ kind: "Text", props: { text: "a" } }] });
  assert.deepEqual(kit.Each({ items: "item:/tags", item: kit.Text({ text: "item:" }) }), { kind: "Each", props: { items: "item:/tags" }, item: { kind: "Text", props: { text: "item:" } } });
});

test("a modifier of a row draws the alignment, the growth and the scroll on y of a Column on every host", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/components_generic.go"), "utf8");
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_generic.rs"), "utf8");
  const page = readFileSync(join(REPOSITORY, "packages/workbench/components-generic.js"), "utf8");
  const css = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  assert.match(go, /\tif scroll == "y" \{\n\t\trow = ui\.Scroll\(c\)\.Column\(\)/);
  assert.match(go, /\tif align == "end" \{\n\t\trow\.AlignItems\(ui\.End\)\n\t\}/);
  assert.match(go, /\tif fill \{\n\t\trow\.Grow\(1\)/);
  assert.match(rust, /\.when\(&\*self\.align == "end", \|row\| row\.items_end\(\)\)/);
  // A scroll on y may shrink below its content and keeps its items at their size on every host (LAYOUT of generate-components.mjs, F2183).
  assert.match(rust, /\.when\(&\*self\.scroll == "y", \|row\| \{\n\s*row\.overflow_y_scroll\(\)\.min_h_0\(\)\n\s*\}\)/);
  assert.match(rust, /let held = &\*self\.scroll == "y";[\s\S]*?true => div\(\)\s*\.flex\(\)\s*\.flex_col\(\)\s*\.flex_shrink_0\(\)/);
  assert.match(go, /\tif scroll == "y" \{\n\t\trow\.MinHeight\(0\)\n\t\}/);
  assert.match(go, /\tif fill \{\n\t\trow\.Grow\(1\)\.Shrink\(1\)\.Basis\(0\)/);
  assert.match(css, /\.spec-column\[data-scroll="y"\]>\*\{flex-shrink:0\}/);
  assert.match(page, /root\.dataset\.align = align;/);
  assert.match(css, /\.spec-column\[data-align="end"\]\{align-items:flex-end\}/);
  assert.match(css, /\.spec-column\.spec-column--fill\{flex:1 1 0;min-width:0;min-height:0\}/);
  const probe = (look) => ({ family: "generic", components: [{ name: "probeColumn", kind: "Probe", family: "generic", summary: "a probe", element: null, role: null,
    params: [{ name: "fill", kind: "flag" }, { name: "children", kind: "children" }], parts: { kind: "row", children: "children" }, look: {}, states: [], behaviors: [],
    modifiers: [{ modifier: "fill", look }], targets: { page: { class: "probe" } } }] });
  assert.throws(() => readSpec(probe({ shadow: "bg" }), declaration), /the modifier fill shadow bg is no shadow of steps or chrome lengths/);
  assert.throws(() => readSpec(probe({ scroll: "x" }), declaration), /the modifier fill scroll is not y/);
  assert.throws(() => readSpec(probe({ flow: "x" }), declaration), /the modifier fill flow is not row or wrap/);
});

test("a TextArea is at least one row high and grows to its maxRows on every writer", () => {
  const area = repositorySpec().find((component) => component.kind === "TextArea");
  assert.deepEqual(area.parts.lines, { rows: "rows", maxRows: "maxRows", padding: "u-3" });
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/components_generic.go"), "utf8");
  const page = readFileSync(join(REPOSITORY, "packages/workbench/components-generic.js"), "utf8");
  const css = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  assert.doesNotMatch(page, /at least 2 rows/);
  assert.match(page, /if \(!Number\.isInteger\(rows\) \|\| rows < 1\) throw/);
  assert.match(page, /if \(maxRows !== null\) el\.style\.setProperty\("--rows-most", String\(Math\.max\(maxRows, rows\)\)\);/);
  assert.match(css, /textarea\.spec-textarea\[style\*="--rows-most"\]\{max-height:calc\(var\(--rows-most\) \* var\(--line-box\) \+ var\(--u-3\) \+ var\(--u-3\) \+ var\(--bw\) \+ var\(--bw\)\)\}/);
  assert.match(go, /\tif rows >= 1 \{\n\t\tbase = ui\.TextAreaBase\n\t\}/);
  assert.match(go, /\tif rows >= 1 \{\n\t\tfield\.Lines\(rows, max\(rows, maxRows\)\)\n\t\}/);
  assert.match(files[SPEC_KIND_FILES.page], /"TextArea": [^\n]*maxRows: specCount\(n, "maxRows"\)/);
  assert.match(files[SPEC_KIND_FILES.mygo], /kinds\["TextArea"\] = [^\n]*\n[^\n]*specCount\(n, "rows"\), specCount\(n, "maxRows"\)\)/);
});

test("a Card of the tone end provides accent to the nodes under it, and a Card of another tone provides nothing", async () => {
  const { provideSpecContexts } = await import("../../packages/workbench/spec-kinds.js");
  const node = (kind, props, children = []) => ({ kind, props, children });
  const tree = [node("Card", { tone: "end" }, [node("RichText", {})]), node("Card", { tone: "start" }, [node("RichText", {})])];
  provideSpecContexts(tree);
  assert.deepEqual(tree[0].children[0].context, ["accent"]);
  assert.deepEqual(tree[1].children[0].context, []);
  const card = repositorySpec().find((component) => component.kind === "Card");
  assert.deepEqual(card.provides, [{ param: "tone", value: "end", context: "accent" }]);
});

test("a Divider draws its label between two lines and an ElapsedText reads its label from the clock of its host", () => {
  const divider = repositorySpec().find((component) => component.kind === "Divider");
  assert.equal(divider.parts.kind, "divider");
  const elapsed = repositorySpec().find((component) => component.kind === "ElapsedText");
  assert.equal(elapsed.params.find((param) => param.name === elapsed.parts.text).clock, true);
  assert.match(files[SPEC_KIND_FILES.page], /"ElapsedText": [^\n]*label: ctx\.clock\(n\)/);
});

test("a List draws the rows of its window through the list of its host in the generated list box, a row box around each row", () => {
  const list = repositorySpec().find((component) => component.kind === "List");
  assert.deepEqual(list.parts, { kind: "row", children: "children", rows: "genericListRow", scroll: "genericListScroll" });
  assert.match(files[SPEC_KIND_FILES.page],
    /"List": \(doc, n, children, ctx\) => specList\(ctx, n, genericListElement\(doc, \{ layout: specTextOr\(n, "layout", "column"\) \}\), children, \(\) => genericListRowElement\(doc\)\),/);
  assert.match(files[SPEC_KIND_FILES.mygo],
    /kinds\["List"\] = [^\n]*\n\t\ts\.specList\(c, n, func\(rows func\(\)\) \{ s\.genericList\(c, rows, specTextOr\(n, "layout", "column"\)\) \}, func\(c \*ui\.Context, row func\(\)\) ui\.Element \{ return s\.genericListRow\(c, row\) \}\)\n/);
  assert.match(files[SPEC_KIND_FILES.gpuikit], /kinds\.insert\("List"\.into\(\), [^\n]*spec_list\(n, children, window, cx, look, \|rows\| crate::components_generic::GenericList::new\(spec_text_or\(n, "layout", "column"\), look\)\.children\(rows\)\.into_any_element\(\), \|row\| crate::components_generic::GenericListRow::new\(look\)\.child\(row\)\.into_any_element\(\)\)/);
});

test("the layout grid of a List wraps its rows into lines on every host", () => {
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/components_generic.go"), "utf8");
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_generic.rs"), "utf8");
  const css = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  assert.match(css, /\.spec-list\[data-layout="grid"\]\{flex-direction:row;flex-wrap:wrap;align-items:flex-start\}/);
  // The row is created once, as a row for the grid and else as a column, since a mygo element is a child of its holder from its creation
  // (F2183); the modifier then wraps it.
  assert.match(go, /\tvar row ui\.Element\n\tif layout == "grid" \{\n\t\trow = ui\.Row\(c\)\n\t\} else \{\n\t\trow = ui\.Column\(c\)\n\t\}\n\tif layout == "grid" \{\n\t\trow\.Row\(\)\.Wrap\(\)\n\t\}/);
  assert.match(rust, /\.when\(&\*self\.layout == "grid", \|row\| row\.flex_row\(\)\.flex_wrap\(\)\)/);
});

test("the gpuikit suggest keys are intercepted before the field's actions", () => {
  // The drawing half of the spec surface (the dispatcher, the text widgets and the lists) is components_spec.rs.
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_spec.rs"), "utf8");
  // gpui dispatches key bindings before any key_down listener, the capture phase too,
  // so only an intercepted keystroke keeps Enter and the arrows from the InputState actions.
  assert.match(rust, /intercept_keystrokes/);
  assert.doesNotMatch(rust, /capture_key_down/);
});


test("a List scrolls its rows in the generated scroll part of the list on every host, which keeps its position in its scroll parameter", () => {
  const scroll = repositorySpec().find((component) => component.name === "genericListScroll");
  assert.equal(scroll?.kind, undefined);
  assert.deepEqual(scroll.params.map((param) => param.kind).sort(), ["children", "scroll"]);
  assert.equal(scroll.look.scroll, true);
  const js = readFileSync(join(REPOSITORY, "packages/workbench/spec-surface.js"), "utf8");
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/spec_host.go"), "utf8");
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_spec.rs"), "utf8");
  const body = (text, start) => text.slice(text.indexOf(start), text.indexOf("\n}", text.indexOf(start)));
  assert.match(body(js, "export function specList("), /genericListScrollElement\(doc\)/);
  assert.match(body(go, "func (s *Shell) specList("), /s\.genericListScroll\(c, func\(\) \{/);
  assert.doesNotMatch(body(go, "func (s *Shell) specList("), /ui\.Scroll\(c\)/);
  assert.match(body(rust, "pub fn spec_list("), /GenericListScroll::new\(&scroll, look\)/);
  assert.doesNotMatch(body(rust, "pub fn spec_list("), /overflow_y_scroll/);
});

test("each row of a suggestion list is the element <expose>.suggest of the item of its row key on every host, which the surface declares", () => {
  const generic = (host) => readFileSync(join(REPOSITORY, {
    page: "packages/workbench/components-generic.js", mygo: "packages/workbench-mygo/src/components_generic.go",
    gpuikit: "packages/workbench-gpuikit/src/components_generic.rs" }[host]), "utf8");
  assert.match(generic("page"), /if \(name !== ""\) \{\n      row\.dataset\.expose = name;/);
  assert.match(generic("mygo"), /at = s\.binder\.Name\(c, name, key\)/);
  assert.match(generic("gpuikit"), /Bound::new\(binder\.clone\(\), name\.clone\(\), row\)/);
  assert.match(files[SPEC_KIND_FILES.page], /genericSuggestElement\(doc, \{ name: specSuggestName\(n\), rows, mark, pick, hover \}\)/);
  assert.match(files[SPEC_KIND_FILES.gpuikit], /GenericSuggest::new\(id, anchor, rows, look\)\.named\(&binder, spec_suggest_name\(n\)\)/);
  const surfaces = { page: "packages/workbench/spec-surface.js", mygo: "packages/workbench-mygo/src/spec_surface.go", gpuikit: "packages/workbench-gpuikit/src/spec_surface.rs" };
  for (const [host, path] of Object.entries(surfaces)) assert.match(readFileSync(join(REPOSITORY, path), "utf8"), /\.suggest`|"\.suggest"|\{\}\.suggest|specSuggestName\(node\.Expose\)|suffix == "suggest" && node\.Suggest/, host);
});

test("each gpuikit suggestion row is bound and identified by its row key, not by its index (F2117)", () => {
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_generic.rs"), "utf8");
  const suggest = rust.slice(rust.indexOf("// generated:begin genericSuggest"), rust.indexOf("// generated:end genericSuggest"));
  assert.match(suggest, /Bound::new\(binder\.clone\(\), name\.clone\(\), row\)\n\s*\.item\(picked\.clone\(\)\)/);
  assert.match(suggest, /format!\("\{id\}\/row\/\{key\}"\)/);
  assert.doesNotMatch(suggest, /\/row\/\{index\}/);
});

test("the suggestion list stands at the caret of its field on the page and in gpuikit", () => {
  const js = readFileSync(join(REPOSITORY, "packages/workbench/spec-surface.js"), "utf8");
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_spec.rs"), "utf8");
  const body = (text, start) => text.slice(text.indexOf(start), text.indexOf("\n}", text.indexOf(start)));
  // The page measures the caret in a mirror of the field, the field box with the text before the caret and a marker after it.
  assert.match(js, /export function specCaretRect\(el, caret\)/);
  assert.match(body(js, "export function specSuggest("), /const caret = specCaretRect\(el, specCaret\(el\)\);/);
  // The generated Place of genericSuggest sets its place, and the generated caret mirror measures the caret (F1987-36.09).
  assert.match(body(js, "export function specSuggest("), /genericSuggestPlace\(shown, \{ left: caret\.left, /);
  assert.match(body(js, "export function specCaretRect("), /genericCaretMirrorPlace\(genericCaretMirrorElement\(doc, /);
  assert.doesNotMatch(body(js, "export function specCaretRect("), /createElement|\.style\[/);
  // gpuikit reads the caret bounds of the last prepaint of the input of the field.
  assert.match(body(rust, "pub fn spec_suggest_field("), /prepaint_caret_geometry\(\)/);
});

test("the suggestion list stands at the caret of its field in mygo", () => {
  const go = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/spec_host.go"), "utf8");
  const body = (text, start) => text.slice(text.indexOf(start), text.indexOf("\n}", text.indexOf(start)));
  // mygo reads the caret bounds of the field input of the last frame and falls back to the field while it draws no caret.
  assert.match(body(go, "func specSuggestAnchor("), /caret\.X/);
  assert.match(body(go, "func (s *Shell) specField("), /field\.CaretBounds\(\)/);
  assert.match(body(go, "func (s *Shell) specField("), /specSuggestAnchor\(field\.Bounds\(\), caret, drawn\)/);
});

test("a tone of a text box names its fill and color, and a mix of the tone is the share of its fill at the chrome percent", async () => {
  const { readSpec } = await import("../generate-components.mjs");
  const declaration = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
  const probe = { family: "generic", components: [{ name: "probeTone", kind: "Probe", family: "generic", summary: "a probe", element: null, role: null,
    params: [{ name: "tone", kind: "tone", mix: "set-badge-mix", tones: { ok: { fill: "ok", color: "ok" } }, default: { fill: "fg2", color: "fg2" } }, { name: "text", kind: "text", default: "" }],
    parts: { kind: "text", text: "text" }, look: { scale: "text-caption-at-base", wrap: "none", height: "set-badge-h", padding: ["u-0", "set-badge-pad"], radius: "set-r-pill", fill: "tone", color: "tone", align: "center" },
    states: [], behaviors: [], modifiers: [], targets: { page: { class: "probe-tone" } } }] };
  const out = readSpec(probe, declaration);
  const [component] = Array.isArray(out) ? out : out.components;
  const tone = component.params.find((param) => param.name === "tone");
  assert.deepEqual(tone.default.fill, { alpha: "set-badge-mix", of: "fg2" });
  assert.deepEqual(tone.tones.ok, { fill: { alpha: "set-badge-mix", of: "ok" }, color: "ok" });
  assert.throws(() => readSpec({ ...probe, components: [{ ...probe.components[0], params: [{ ...probe.components[0].params[0], mix: "set-title-h" }, probe.components[0].params[1]] }] }, declaration), /share/);
});

test("the page, mygo and gpuikit drawers of the Badge fill each tone at its set-badge-mix share", () => {
  const generic = {
    page: "packages/workbench/app.css", mygo: "packages/workbench-mygo/src/components_generic.go",
    gpuikit: "packages/workbench-gpuikit/src/components_generic.rs",
  };
  for (const [host, path] of Object.entries(generic)) {
    const text = readFileSync(join(REPOSITORY, path), "utf8");
    assert.match(text, /genericBadge/, host);
    assert.match(text, /set-badge-mix/, host);
  }
});

test("the Badge and the Chip set their text to the core font sizes, 11px and 11.5px, on every host", () => {
  const declaration = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
  assert.equal(declaration.chrome["set-text-xs"], "11px");
  assert.equal(declaration.chrome["set-text-help"], "11.5px");
  const generic = repositorySpec().filter((component) => component.family === "generic");
  assert.equal(generic.find((component) => component.kind === "Badge").look.size, "set-text-xs");
  assert.equal(generic.find((component) => component.kind === "Chip").look.size, "set-text-help");
  const page = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  const mygo = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/components_generic.go"), "utf8");
  const shell = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/shell.go"), "utf8");
  const rust = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_generic.rs"), "utf8");
  assert.match(page, /\.spec-badge\{[^}]*font-size:var\(--set-text-xs\)/);
  assert.match(page, /\.spec-chip\{[^}]*font-size:var\(--set-text-help\)/);
  assert.match(mygo, /FontSize\(s\.metrics\.setTextXs\)/);
  assert.match(mygo, /FontSize\(s\.metrics\.setTextHelp\)/);
  assert.match(shell, /read\("set-text-xs", &m\.setTextXs\)/);
  assert.match(shell, /read\("set-text-help", &m\.setTextHelp\)/);
  assert.match(rust, /text_size\(declarations\(\)\.length\("set-text-xs"\)\)/);
  assert.match(rust, /text_size\(declarations\(\)\.length\("set-text-help"\)\)/);
});
