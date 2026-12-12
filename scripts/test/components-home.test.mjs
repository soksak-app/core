// The components of the family home are written from docs/spec/components/home.json into the page, mygo and gpuikit
// (docs/spec/host-parity.md#components-from-one-spec). These tests hold each written component to the look of its reference: the design
// file docs/design/settings-projects-plugins.html where it draws the part, the page where it does not.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf, repositorySpec } from "../generate-components.mjs";
import { cssBlocks } from "../generate-view-ui.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const PAGE = "packages/workbench/components-home.js";
const CSS = "packages/workbench/home.css";
const MYGO = "packages/workbench-mygo/src/components_home.go";
const GPUIKIT = "packages/workbench-gpuikit/src/components_home.rs";

/** The text of the generated block name of the file path, or "" when the file holds no such block. */
function blockOf(path, name) {
  const text = read(path);
  const block = blocksOf(text, path).get(name);
  return block === undefined ? "" : text.split("\n").slice(block.start, block.end + 1).join("\n");
}

/** The declarations of the rules of css whose selector is selector, as property → value. */
function declarationsOf(css, selector) {
  const found = new Map();
  for (const { prelude, body } of cssBlocks(css)) {
    if (!prelude.split(",").map((part) => part.trim()).includes(selector)) continue;
    for (const declaration of body.split(";").filter((text) => text.trim() !== "")) {
      const colon = declaration.indexOf(":");
      found.set(declaration.slice(0, colon).trim(), declaration.slice(colon + 1).trim());
    }
  }
  return found;
}

/** A document whose elements keep the fields that the factories write, and print them as the page would. */
function fakeDocument() {
  return {
    createElement(tag) {
      const el = { tag, className: "", type: undefined, dataset: {}, textContent: "" };
      el.toString = () => {
        const attributes = [`class="${el.className}"`];
        for (const [key, value] of Object.entries(el.dataset)) attributes.push(`data-${key}="${value}"`);
        return `<${tag} ${attributes.join(" ")}>${el.textContent}</${tag}>`;
      };
      return el;
    },
  };
}

/** The factory of the generated block name of the page file, run on its own: a generated factory reads nothing outside itself. */
function pageFactory(name) {
  const block = blockOf(PAGE, name);
  assert.notEqual(block, "", `${PAGE} has no generated block ${name}`);
  return new Function(`${block.replace(/^export /m, "")}\nreturn ${name}Element;`)();
}

const goStatements = (text) => text.split("\n").map((line) => line.trim()).filter((line) => line !== "" && !line.startsWith("//"));
const rustTokens = (text) => text.split("\n").filter((line) => !line.trim().startsWith("//")).join(" ").replace(/\s+/g, "").replace(/,([)\]}])/g, "$1");

test("the note of a row whose folder or layout fails is the component homeRowMissing of the family home", () => {
  const home = repositorySpec().filter((component) => component.family === "home").map((component) => component.name);
  assert.ok(home.includes("homeRowMissing"), `the family home declares ${home.join(", ") || "nothing"}`);
});

test("the page draws homeRowMissing as a div of the class home-row__missing at the caption steps of size and line, muted, wrapping", () => {
  const factory = pageFactory("homeRowMissing");
  const doc = fakeDocument();
  assert.equal(String(factory(doc, { text: "폴더를 열 수 없음" })), '<div class="home-row__missing">폴더를 열 수 없음</div>');
  assert.equal(String(factory(doc, { name: "core.sample", text: "폴더를 열 수 없음" })), '<div class="home-row__missing" data-expose="core.sample">폴더를 열 수 없음</div>');
  const rule = declarationsOf(read(CSS), ".home-row__missing");
  assert.equal(rule.get("font-size"), "var(--size-caption)");
  assert.equal(rule.get("line-height"), "var(--line-caption)");
  assert.equal(rule.get("color"), "var(--muted)");
  assert.equal(rule.get("white-space"), undefined, "the note wraps");
});

test("mygo draws homeRowMissing at the caption steps of size and line, muted, wrapping, where it drew set-text-xs on one line", () => {
  const want = `func (s *Shell) homeRowMissing(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Wrap().Font(s.fontToken("font")).FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-caption") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}`;
  assert.deepEqual(goStatements(blockOf(MYGO, "homeRowMissing")), goStatements(want));
  const go = read(MYGO);
  assert.equal(go.includes('ui.Text(c, "폴더를 열 수 없음")'), false, "mygo draws the folder note by hand");
  assert.equal(go.includes('ui.Text(c, "레이아웃을 열 수 없음")'), false, "mygo draws the layout note by hand");
  assert.match(go, /s\.homeRowMissing\(c, "", "폴더를 열 수 없음"\)/);
  assert.match(go, /s\.homeRowMissing\(c, "", "레이아웃을 열 수 없음"\)/);
});

test("gpuikit draws HomeRowMissing at the caption steps of size and line of the frame look, muted, and home_missing is gone", () => {
  const want = `#[derive(IntoElement)]
pub struct HomeRowMissing {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl HomeRowMissing {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
            look: look.unframed(),
        }
    }

    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }

    /// controls returns the control that the part shows for the status walk of the settings tab.
    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let Some((_, name)) = &self.named else {
            return Vec::new();
        };
        let control = crate::settings_controls::Control::new(name.clone(), self.text.clone());
        vec![control]
    }
}

impl HomeRowMissing {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(self.look.step("size-caption"))
            .letter_spacing(self.look.step("size-caption") * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.step("line-caption"))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for HomeRowMissing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}`;
  // The render records the text of the part for the tests (F1987-7.02, a45b2f0520) around the drawn text.
  assert.equal(rustTokens(blockOf(GPUIKIT, "homeRowMissing")), rustTokens(want));
  const rust = read(GPUIKIT);
  assert.equal(rust.includes("fn home_missing("), false, "gpuikit keeps the hand-written home_missing");
  assert.match(rust, /HomeRowMissing::new\("폴더를 열 수 없음", look\.frame\)/);
  assert.match(rust, /HomeRowMissing::new\("레이아웃을 열 수 없음", look\.frame\)/);
});

test("the page calls the generated homeRowMissingElement and keeps no hand-written homeRowMissing", () => {
  assert.equal(read(PAGE).includes("export function homeRowMissing("), false, "components-home.js keeps the hand-written homeRowMissing");
  const home = read("packages/workbench/home.js");
  assert.match(home, /homeRowMissingElement\(document, \{ text: "폴더를 열 수 없음" \}\)/);
  assert.match(home, /homeRowMissingElement\(document, \{ text: "레이아웃을 열 수 없음" \}\)/);
});

// The group title and the two lines that stand in for the rows (F1987-6.60): each was drawn by hand in each host, and each host drew
// its own line box and its own mono font; the spec gives them the chrome metrics of the hand-written page and one line box.
const LINES = [
  { name: "homeGroupTitle", cls: "home-group__title", go: "func (s *Shell) drawHomeGroup(", rust: "fn home_group(", named: false,
    css: { "font-size": "var(--set-text-xs)", "line-height": "var(--line-height)", "font-weight": "var(--home-group-weight)", color: "var(--muted)",
      padding: "var(--home-group-pad-top) var(--home-group-pad-x) var(--home-group-pad-bottom)" } },
  { name: "homeNoResults", cls: "home-no-results", go: 'ui.Text(s.binder.Name(c, "core.home.no-results"', rust: "fn home_no_results(", named: true,
    css: { "font-size": "var(--set-text)", "line-height": "var(--line-height)", color: "var(--fg2)", padding: "var(--home-empty-pad-y) var(--home-empty-pad-x)" } },
  { name: "homeCloneProgress", cls: "home-clone-progress", go: "func (s *Shell) drawHomeCloneProgress(", rust: "fn home_clone_progress(", named: true,
    css: { "font-family": "var(--ui-mono-font)", "font-size": "var(--set-text)", "line-height": "var(--line-height)", color: "var(--fg2)",
      padding: "var(--home-empty-pad-y) var(--home-empty-pad-x)", "white-space": "nowrap", "text-overflow": "ellipsis", overflow: "hidden" } },
];

test("the group title, the no-results line and the clone progress line are components of the family home", () => {
  const home = repositorySpec().filter((component) => component.family === "home").map((component) => component.name);
  for (const { name } of LINES) assert.ok(home.includes(name), `the family home declares ${home.join(", ")}`);
});

test("the page draws the group title and the lines that stand in for the rows as divs of their classes at their chrome metrics", () => {
  const css = read(CSS);
  for (const { name, cls, named, css: want } of LINES) {
    const factory = pageFactory(name);
    const doc = fakeDocument();
    assert.equal(String(factory(doc, { text: "고정" })), `<div class="${cls}">고정</div>`);
    if (named) assert.equal(String(factory(doc, { name: "core.sample", text: "x" })), `<div class="${cls}" data-expose="core.sample">x</div>`);
    const rule = declarationsOf(css, `.${cls}`);
    for (const [property, value] of Object.entries(want)) assert.equal(rule.get(property), value, `.${cls} ${property}`);
  }
  const page = read("packages/workbench/home.js");
  assert.match(page, /parts\.homeGroupTitleElement\(document, \{ text \}\)/);
  assert.match(page, /parts\.homeNoResultsElement\(document, \{ name: 'core\.home\.no-results', text: `“\$\{query\}”와 맞는 프로젝트가 없다\.` \}\)/);
  assert.match(page, /parts\.homeCloneProgressElement\(document, \{ name: 'core\.home\.clone-progress', text: cloning\.line \}\)/);
  const parts = read(PAGE);
  for (const hand of ["export function homeGroupTitle(", "export function homeNoResults(", "export function homeCloneProgress("]) {
    assert.equal(parts.includes(hand), false, `the page keeps ${hand}`);
  }
});

test("mygo draws the group title and the lines that stand in for the rows from the spec, at the line box of their chrome size", () => {
  const go = read(MYGO);
  for (const { name, go: hand } of LINES) {
    const block = blockOf(MYGO, name);
    assert.notEqual(block, "", `${MYGO} has no generated block ${name}`);
    assert.equal(go.includes(hand), false, `mygo keeps ${hand}`);
  }
  assert.match(blockOf(MYGO, "homeGroupTitle"), /ui\.Text\(c, text\)\.Padding\(s\.metrics\.homeGroupPadTop, s\.metrics\.homeGroupPadX, s\.metrics\.homeGroupPadBottom, s\.metrics\.homeGroupPadX\)\.Font\(s\.fontToken\("font"\)\)\.FontSize\(s\.metrics\.setTextXs\)\.FixedLineHeight\(lineBox\(s\.metrics\.setTextXs, s\.metrics\.lineHeight\)\)\.FontWeight\(int\(s\.options\.Declared\.ChromeNumber\("home-group-weight", ""\)\)\)\.LetterSpacing\(s\.metrics\.setTextXs \* float32\(s\.options\.Declared\.ChromeNumber\("letter-spacing", "em"\)\)\)\.TextColor\(s\.palette\.Muted\)/);
  assert.match(blockOf(MYGO, "homeNoResults"), /\.Font\(s\.fontToken\("font"\)\)\.FontSize\(s\.metrics\.setText\)\.FixedLineHeight\(lineBox\(s\.metrics\.setText, s\.metrics\.lineHeight\)\)\.FontWeight\(s\.weight\("weight-regular"\)\)\.LetterSpacing\(s\.metrics\.setText \* float32\(s\.options\.Declared\.ChromeNumber\("letter-spacing", "em"\)\)\)\.TextColor\(s\.palette\.Fg2\)/);
  assert.match(blockOf(MYGO, "homeCloneProgress"), /\.SingleLine\(\)\.Ellipsis\("…"\)\.MinWidth\(0\)\.Shrink\(1\)\.Font\(s\.options\.Declared\.ChromeValue\("ui-mono-font"\)\)/);
  const page = read("packages/workbench-mygo/src/home_page.go");
  assert.match(page, /s\.homeGroupTitle\(c, "고정"\)/);
  assert.match(page, /s\.homeCloneProgress\(c, "core\.home\.clone-progress", line\)/);
  assert.match(go, /s\.homeNoResults\(c, "core\.home\.no-results", fmt\.Sprintf\("“%s”와 맞는 프로젝트가 없다\.", query\)\)/);
});

test("gpuikit draws the group title and the lines that stand in for the rows from the spec, at their declared lengths", () => {
  const rust = read(GPUIKIT);
  for (const { name, rust: hand } of LINES) {
    assert.notEqual(blockOf(GPUIKIT, name), "", `${GPUIKIT} has no generated block ${name}`);
    assert.equal(rust.includes(hand), false, `gpuikit keeps ${hand}`);
  }
  const title = rustTokens(blockOf(GPUIKIT, "homeGroupTitle"));
  assert.ok(title.includes(rustTokens(`.text_size(declarations().length("set-text-xs"))
    .letter_spacing(declarations().length("set-text-xs") * declarations().unit("letter-spacing", "em"))
    .line_height(self.look.line(declarations().length("set-text-xs")))
    .font_weight(FontWeight(declarations().number("home-group-weight")))
    .stack_font(&self.look.palette.font_token("font"))
    .text_color(self.look.palette.muted)
    .pt(declarations().length("home-group-pad-top"))`)), title);
  const progress = rustTokens(blockOf(GPUIKIT, "homeCloneProgress"));
  assert.ok(progress.includes(rustTokens(`.stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
    .min_w_0()
    .overflow_hidden()
    .whitespace_nowrap()
    .text_ellipsis()`)), progress);
  const page = rustTokens(read("packages/workbench-gpuikit/src/home_page.rs"));
  assert.ok(page.includes(rustTokens(`HomeGroupTitle::new(title, look.frame)`)));
  assert.ok(page.includes(rustTokens(`.named(binder, "core.home.no-results")`)));
  assert.ok(page.includes(rustTokens(`HomeCloneProgress::new(line.to_string(), look.frame) .named(binder, "core.home.clone-progress")`)));
});

// The path and the meta of a project row (F1987-6.62): the path is the element core.home.row-path of every row, whose whole path is its
// tooltip in every host, where gpuikit drew none; the meta is a column of its lines at its end, and a row of no day has one line.
test("the path and the meta of a project row are components of the family home, and core.home.row-path is a declared element", () => {
  const home = repositorySpec().filter((component) => component.family === "home").map((component) => component.name);
  for (const name of ["homeRowPath", "homeRowMeta", "homeRowMetaLine"]) assert.ok(home.includes(name), `the family home declares ${home.join(", ")}`);
  for (const path of ["packages/workbench/exposure.json", "packages/workbench-mygo/src/exposure.json", "packages/workbench-gpuikit/src/exposure.json"]) {
    assert.ok(read(path).includes('"name": "core.home.row-path"'), `${path} declares core.home.row-path`);
  }
});

test("the page draws the path of a row with its title and the meta as a column of lines at its end, from the spec", () => {
  const doc = fakeDocument();
  const path = pageFactory("homeRowPath")(doc, { name: "core.home.row-path", text: "/p/a" });
  assert.equal(String(path), '<div class="home-row__path" data-expose="core.home.row-path">/p/a</div>');
  assert.equal(path.title, "/p/a");
  assert.equal(String(pageFactory("homeRowMetaLine")(doc, { text: "스페이스 2" })), '<div class="home-row__meta-line">스페이스 2</div>');
  const css = read(CSS);
  const want = { ".home-row__path": { "font-family": "var(--ui-mono-font)", "font-size": "var(--set-text-xs)", "line-height": "var(--line-height)",
    color: "var(--fg3)", "white-space": "nowrap", "text-overflow": "ellipsis", overflow: "hidden" },
  ".home-row__meta": { display: "flex", "flex-direction": "column", "align-items": "flex-end", flex: "0 0 auto" },
  ".home-row__meta-line": { "font-size": "var(--set-text-help)", "line-height": "var(--line-height)", color: "var(--fg3)", "white-space": "nowrap" } };
  for (const [selector, rules] of Object.entries(want)) {
    const rule = declarationsOf(css, selector);
    for (const [property, value] of Object.entries(rules)) assert.equal(rule.get(property), value, `${selector} ${property}`);
  }
  const parts = read(PAGE);
  for (const hand of ["export function homeRowPath(", "export function homeRowMeta("]) assert.equal(parts.includes(hand), false, `the page keeps ${hand}`);
  const home = read("packages/workbench/home.js");
  assert.match(home, /parts\.homeRowPathElement\(document, \{ name: 'core\.home\.row-path', text: project\.root \}\)/);
  assert.match(home, /parts\.homeRowMetaElement\(document\)/);
  assert.match(home, /parts\.homeRowMetaLineElement\(document, \{ text: `스페이스 \$\{project\.spaces\.length\}` \}\)/);
});

test("mygo draws the path of a row with its tooltip and the meta from the spec, and the hand-drawn path and meta are gone", () => {
  for (const name of ["homeRowPath", "homeRowMeta", "homeRowMetaLine"]) assert.notEqual(blockOf(MYGO, name), "", `${MYGO} has no generated block ${name}`);
  assert.match(blockOf(MYGO, "homeRowPath"), /ui\.Text\(s\.binder\.Name\(c, name, ""\), text\)\.SingleLine\(\)\.Ellipsis\("…"\)\.MinWidth\(0\)\.Shrink\(1\)\.Font\(s\.options\.Declared\.ChromeValue\("ui-mono-font"\)\)\.FontSize\(s\.metrics\.setTextXs\).*\.TextColor\(s\.palette\.Fg3\)\.Tooltip\(text\)/);
  assert.match(blockOf(MYGO, "homeRowMeta"), /ui\.Column\(c\)\.Shrink\(0\)\.AlignItems\(ui\.End\)\.Children\(lines\)/);
  const go = read(MYGO);
  assert.equal(go.includes("Tooltip(project.Root)"), false, "mygo draws the path by hand");
  assert.equal(go.includes('fmt.Sprintf("스페이스 %d", len(project.Spaces))).SingleLine()'), false, "mygo draws the meta by hand");
  assert.match(go, /s\.homeRowPath\(c, "core\.home\.row-path", project\.Root\)/);
  assert.match(go, /s\.homeRowMetaLine\(c, fmt\.Sprintf\("스페이스 %d", len\(project\.Spaces\)\)\)/);
});

test("gpuikit draws the path of a row with its tooltip and the meta from the spec, and home_meta is gone", () => {
  for (const name of ["homeRowPath", "homeRowMeta", "homeRowMetaLine"]) assert.notEqual(blockOf(GPUIKIT, name), "", `${GPUIKIT} has no generated block ${name}`);
  const path = rustTokens(blockOf(GPUIKIT, "homeRowPath"));
  assert.ok(path.includes(rustTokens(".tipped(self.text.clone(), self.look.look())")), path);
  assert.ok(rustTokens(blockOf(GPUIKIT, "homeRowMeta")).includes(rustTokens(".flex() .flex_col() .items_end() .flex_none()")));
  const rust = read(GPUIKIT);
  assert.equal(rust.includes("fn home_meta("), false, "gpuikit keeps the hand-written home_meta");
  assert.equal(rust.includes(".child(project.root.clone())"), false, "gpuikit draws the path by hand");
  const tokens = rustTokens(rust);
  assert.ok(tokens.includes(rustTokens('HomeRowPath::new(binder, "core.home.row-path", project.root.clone(), look.frame)')), "gpuikit draws HomeRowPath");
  assert.ok(tokens.includes(rustTokens("HomeRowMeta::new(look.frame)")), "gpuikit draws HomeRowMeta");
});

// The project list (F1987-6.63): a list box of the element core.home.list labelled by the projects label, as the design .ln-list (role listbox) and the
// page draw it: its rows are options that the selection marks. mygo drew a list of RoleList and gpuikit no role; every host now draws
// the list box of the spec with the rule line, the list radius, the card background and a clip of its rows.
test("the project list is the list box homeList of the family home, of the declared element core.home.list", () => {
  const list = repositorySpec().find((component) => component.name === "homeList");
  assert.equal(list?.role, "listbox");
  assert.equal(list.parts.label, "label");
  assert.deepEqual(list.look, { direction: "column", border: { sides: ["top", "right", "bottom", "left"], color: "rule" }, radius: "home-list-r", background: "card", clip: true });
  for (const path of ["packages/workbench/exposure.json", "packages/workbench-mygo/src/exposure.json", "packages/workbench-gpuikit/src/exposure.json"]) {
    assert.ok(read(path).includes('"name": "core.home.list"'), `${path} declares core.home.list`);
  }
});

test("the page draws the project list from the spec as the list box of core.home.list labelled 프로젝트", () => {
  const rule = declarationsOf(read(CSS), ".home__list");
  for (const [property, value] of Object.entries({ display: "flex", "flex-direction": "column", overflow: "hidden", border: "var(--bw) solid var(--rule)",
    "border-radius": "var(--home-list-r)", background: "var(--card)" })) assert.equal(rule.get(property), value, `.home__list ${property}`);
  assert.notEqual(blockOf(PAGE, "homeList"), "", `${PAGE} has no generated block homeList`);
  const home = read("packages/workbench/home.js");
  assert.match(home, /parts\.homeListElement\(document, \{ name: 'core\.home\.list', label: '프로젝트' \}\)/);
  assert.equal(home.includes('homeRegion("home__list"'), false, "the page draws the list by hand");
});

test("mygo and gpuikit draw the project list from the spec, and drawHomeList and home_list are gone", () => {
  assert.match(blockOf(MYGO, "homeList"), /ui\.Column\(s\.binder\.Name\(c, name, ""\)\).*\.Clip\(\).*\.Role\(ui\.RoleListBox\)\.Label\(label\)\.Children\(rows\)/);
  assert.equal(read(MYGO).includes("func (s *Shell) drawHomeList("), false, "mygo keeps drawHomeList");
  assert.match(read("packages/workbench-mygo/src/home_page.go"), /s\.homeList\(c, "core\.home\.list", "프로젝트", func\(\) \{/);
  const list = rustTokens(blockOf(GPUIKIT, "homeList"));
  assert.ok(list.includes(rustTokens('crate::components::accessible(div().id(id), "listbox", self.label.clone())')), list);
  assert.equal(read(GPUIKIT).includes("pub fn home_list("), false, "gpuikit keeps home_list");
  assert.ok(rustTokens(read("packages/workbench-gpuikit/src/home_page.rs")).includes(rustTokens('HomeList::new(binder, "core.home.list", "프로젝트", look.frame)')));
});

// The path row and the git row (F1987-6.64): the line that stands in for the rows of a typed path or git address is one row of the
// family home, homeEntry, at the padding and the gap of the design .ln-empty, with no line of its own inside the list, which holds a hint
// (homeEntryHint) and the path or the address in the mono font (homeEntryValue), which wraps anywhere, as the page drew it, so the whole
// path stays readable; the button follows them. mygo and gpuikit drew a border and a small radius and cut the value with an ellipsis.
test("the path row and the git row are the row homeEntry of a hint and a value of the family home", () => {
  const spec = repositorySpec();
  const entry = spec.find((component) => component.name === "homeEntry");
  assert.deepEqual(entry?.look, { align: "center", gap: "home-empty-gap", padding: ["home-empty-pad-y", "home-empty-pad-x"], width: "fill" });
  assert.deepEqual(spec.find((component) => component.name === "homeEntryHint")?.look, { size: "set-text", line: "line-height", wrap: "none", color: "fg2" });
  assert.deepEqual(spec.find((component) => component.name === "homeEntryValue")?.look,
    { font: "ui-mono-font", size: "set-text", line: "line-height", wrap: "anywhere", color: "fg2" });
});

test("the page draws the path row and the git row from the spec, and homePath and homeGitRow are gone", () => {
  for (const name of ["homeEntry", "homeEntryHint", "homeEntryValue"]) assert.notEqual(blockOf(PAGE, name), "", `${PAGE} has no generated block ${name}`);
  const rule = declarationsOf(read(CSS), ".home-entry");
  for (const [property, value] of Object.entries({ display: "flex", "align-items": "center", gap: "var(--home-empty-gap)",
    padding: "var(--home-empty-pad-y) var(--home-empty-pad-x)" })) assert.equal(rule.get(property), value, `.home-entry ${property}`);
  assert.equal(rule.get("border"), undefined, "the row draws no line inside the list");
  assert.equal(declarationsOf(read(CSS), ".home-entry__value").get("overflow-wrap"), "anywhere");
  const parts = read(PAGE);
  for (const hand of ["export function homePath(", "export function homeGitRow("]) assert.equal(parts.includes(hand), false, `the page keeps ${hand}`);
  const home = read("packages/workbench/home.js");
  assert.match(home, /parts\.homeEntryHintElement\(document, \{ text: '이 경로를 프로젝트로 연다:' \}\)/);
  assert.match(home, /parts\.homeEntryValueElement\(document, \{ text: query \}\)/);
});

test("mygo and gpuikit draw the path row and the git row from the spec, and their hand-drawn rows are gone", () => {
  assert.match(blockOf(MYGO, "homeEntry"), /ui\.Row\(c\)\.Padding\(s\.metrics\.homeEmptyPadY, s\.metrics\.homeEmptyPadX, s\.metrics\.homeEmptyPadY, s\.metrics\.homeEmptyPadX\)\.FillWidth\(\)\.AlignItems\(ui\.Center\)\.Gap\(s\.metrics\.homeEmptyGap\)\.Children\(items\)/);
  const go = read(MYGO);
  assert.equal(go.includes("func (s *Shell) drawHomeGitRow("), false, "mygo keeps drawHomeGitRow");
  assert.equal(go.includes("Radius(s.radiusSmall()).Border(s.palette.BorderWidth, s.palette.Edge)"), false, "mygo draws the line of the path row by hand");
  assert.match(go, /s\.homeEntryHint\(c, "이 경로를 프로젝트로 연다:"\)/);
  assert.match(go, /s\.homeEntryValue\(c, query\)/);
  const rust = read(GPUIKIT);
  for (const hand of ["pub fn home_path(", "pub fn home_git_row(", "fn empty_row(", "fn home_hint(", "fn home_mono("]) assert.equal(rust.includes(hand), false, `gpuikit keeps ${hand}`);
  const page = rustTokens(read("packages/workbench-gpuikit/src/home_page.rs"));
  assert.ok(page.includes(rustTokens('HomeEntryHint::new("이 경로를 프로젝트로 연다:", look.frame)')), "gpuikit draws the hint of the spec");
  assert.ok(page.includes(rustTokens("HomeEntryValue::new(query.to_string(), look.frame)")), "gpuikit draws the value of the spec");
});

// The lines that stand in for the rows and the clone line (F1987-6.69): each is as wide as the list in every host, which the spec states
// by the width fill, so the value wraps and the clone line cuts at the width of the list; mygo gives a row or a text in a column no
// stretch of its own.
test("the lines that stand in for the rows and the clone line state the width fill, which every host draws", () => {
  const spec = repositorySpec();
  for (const name of ["homeEntry", "homeNoResults", "homeCloneProgress"]) {
    assert.equal(spec.find((component) => component.name === name)?.look.width, "fill", `${name} states the width fill`);
    assert.match(blockOf(MYGO, name), /\.FillWidth\(\)/, `mygo ${name}`);
    assert.match(blockOf(GPUIKIT, name), /\.w_full\(\)/, `gpuikit ${name}`);
  }
  for (const selector of [".home-entry", ".home-no-results", ".home-clone-progress"]) assert.equal(declarationsOf(read(CSS), selector).get("width"), "var(--fill)", selector);
});

// The key hints of the home footer (F1987-6.71): homeFoot, a row that wraps of the pairs homeFootKey, each the key cap homeFootCap (the mono
// font in a box of the edge line, the design .ln-foot kbd) and the label homeFootLabel, written from the spec into every host. The page drew
// homeHint, mygo drawHomeKeys and gpuikit home_keys by hand, and only the page wrapped.
const FOOT = ["homeFoot", "homeFootKey", "homeFootCap", "homeFootLabel"];

test("the key hints of the footer are homeFoot of the family home, a row that wraps of key caps in a box of the edge line", () => {
  const spec = repositorySpec();
  for (const name of FOOT) assert.ok(spec.some((component) => component.name === name), `the spec has ${name}`);
  assert.equal(spec.find((component) => component.name === "homeFoot").look.wrap, true);
  assert.deepEqual(spec.find((component) => component.name === "homeFootCap").look, { font: "ui-mono-font", size: "set-text-kbd", line: "line-height", wrap: "none",
    color: "fg2", border: "edge", radius: "home-kbd-r", padding: ["u-0", "home-kbd-pad-x"] });
});

test("every host draws the key hints of the footer from the spec, and homeHint, drawHomeKeys and home_keys are gone", () => {
  for (const name of FOOT) for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, name), "", `${path} has no generated block ${name}`);
  assert.equal(read(PAGE).includes("export function homeHint("), false, "the page keeps homeHint");
  assert.equal(read(CSS).includes(".home__hint kbd{"), false, "home.css keeps the hand rule of the key cap");
  assert.match(read("packages/workbench/home.js"), /parts\.homeFootElement\(/);
  assert.equal(read(MYGO).includes("func (s *Shell) drawHomeKeys("), false, "mygo keeps drawHomeKeys");
  assert.match(read("packages/workbench-mygo/src/home_page.go"), /s\.homeFoot\(c, func\(\) \{/);
  assert.equal(read(GPUIKIT).includes("pub fn home_keys("), false, "gpuikit keeps home_keys");
  assert.equal(read(GPUIKIT).includes("pub foot_gap: f32,"), false, "HomeLook keeps foot_gap");
  assert.ok(rustTokens(read("packages/workbench-gpuikit/src/home_page.rs")).includes(rustTokens("HomeFoot::new(look.frame)")));
});

// The buttons of a project row (F1987-6.72): homeRowActions, a row of the pin and remove buttons kept in its place at no opacity and shown
// while the row is selected or pinned or under the pointer (reveal, F1987-6.67), as the design draws .ln-row:hover .ln-ra, .ln-row.hi .ln-ra and
// .ln-ra.pinned. The page showed both buttons of a pinned row, mygo and gpuikit only the pin (a host difference of kind look).
test("the buttons of a row are homeRowActions, a row shown while the row is selected or pinned or while the pointer is over home-row", () => {
  const actions = repositorySpec().find((component) => component.name === "homeRowActions");
  assert.ok(actions, "the spec has homeRowActions");
  assert.deepEqual(actions.look.reveal, { flags: ["selected", "pinned"], on: "hover", of: "homeRow", group: "home-row" });
  assert.equal(actions.look.gap, "home-ra-gap");
});

test("every host draws the buttons of a row from the spec, and no host hides a button of its own", () => {
  for (const path of [PAGE, CSS, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, "homeRowActions"), "", `${path} has no generated block homeRowActions`);
  assert.equal(read(CSS).includes(".home-row__pin,.home-row__remove{opacity:0}"), false, "home.css hides the buttons by hand");
  assert.equal(read(CSS).includes(".home-row[data-pinned=true] .home-row__remove{"), false, "home.css shows the removal of a pinned row by hand");
  assert.match(read("packages/workbench/home.js"), /parts\.homeRowActionsElement\(/);
  assert.equal(read(MYGO).includes("remove.Opacity(0)"), false, "mygo hides the removal by hand");
  assert.match(read(MYGO), /s\.homeRowActions\(c, func\(\) \{/);
  assert.equal(read(GPUIKIT).includes("group_hover(group.clone()"), false, "gpuikit hides a button by hand");
  assert.ok(rustTokens(read(GPUIKIT)).includes(rustTokens('.group("home-row")')), "the gpuikit row is no group home-row");
  assert.ok(rustTokens(read(GPUIKIT)).includes(rustTokens("HomeRowActions::new(")), "gpuikit draws no HomeRowActions");
});

// The pin and remove buttons of a project row (F1987-6.74): homeRowPin and homeRowRemove, the design's ghost small icon buttons (.c-btn.ghost.sm.icon,
// .ln-ra) of the named stroke home, told apart by the project as their item, whose name and tooltip are the project and the action. The pin
// draws warn while pressed (.ln-ra .pin[aria-pressed=true]). The page drew homeRowAction in muted with the focus color while pressed, mygo
// drawHomePin and drawHomeRemove in muted with no pressed color, and gpuikit home_row_button in its button color.
test("the buttons of a row are homeRowPin and homeRowRemove, ghost icon buttons of the stroke home, the pin warn while pressed", () => {
  const spec = repositorySpec();
  const pin = spec.find((component) => component.name === "homeRowPin");
  const remove = spec.find((component) => component.name === "homeRowRemove");
  assert.ok(pin && remove, "the spec has homeRowPin and homeRowRemove");
  for (const button of [pin, remove]) {
    assert.deepEqual(button.look, { icon: { size: "act-icon", stroke: "home", width: "act-w", height: "button-sm-h" }, radius: "r-2", color: "fg2" });
    assert.ok(button.params.some((param) => param.kind === "item"), `${button.name} takes the project as its item`);
    assert.deepEqual(button.states.find((state) => state.state === "hover").look, { color: "fg", background: "inset" });
  }
  assert.deepEqual(pin.states.find((state) => state.state === "pressed").look, { color: "warn" });
  assert.equal(remove.params.some((param) => param.kind === "flag"), false, "the remove button is no toggle");
});

test("every host draws the buttons of a row from the spec, and homeRowAction, drawHomePin, drawHomeRemove and home_row_button are gone", () => {
  for (const name of ["homeRowPin", "homeRowRemove"]) for (const path of [PAGE, CSS, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, name), "", `${path} has no generated block ${name}`);
  assert.equal(read(PAGE).includes("export function homeRowAction("), false, "the page keeps homeRowAction");
  assert.equal(read(CSS).includes(".home-row__pin[aria-pressed=true]{"), false, "home.css colors the pressed pin by hand");
  assert.equal(read(CSS).includes(".home-row .home-row__pin svg"), false, "home.css strokes the row icons by hand");
  assert.match(read("packages/workbench/home.js"), /parts\.homeRowPinElement\(document, \{/);
  assert.match(read("packages/workbench/home.js"), /parts\.homeRowRemoveElement\(document, \{/);
  assert.equal(read(MYGO).includes("func (s *Shell) drawHomePin("), false, "mygo keeps drawHomePin");
  assert.equal(read(MYGO).includes("func (s *Shell) drawHomeRemove("), false, "mygo keeps drawHomeRemove");
  assert.match(read(MYGO), /s\.homeRowPin\(c, "core\.home\.pin", "core\.home\.pin", /);
  assert.equal(read(GPUIKIT).includes("fn home_row_button("), false, "gpuikit keeps home_row_button");
  assert.ok(rustTokens(read(GPUIKIT)).includes(rustTokens("HomeRowPin::new(")), "gpuikit draws no HomeRowPin");
  assert.ok(rustTokens(read(GPUIKIT)).includes(rustTokens("HomeRowRemove::new(")), "gpuikit draws no HomeRowRemove");
});

// The row of the launcher buttons (F1987-34.00): homeActions is a row of the family home, home-acts-gap apart, which starts a new line
// when its buttons do not fit, as the design .ln-acts (gap 6, flex-wrap). mygo and gpuikit drew it by hand and did not wrap.
test("the row of the launcher buttons is the row homeActions of the family home, which wraps", () => {
  const actions = repositorySpec().find((component) => component.name === "homeActions");
  assert.deepEqual(actions?.look, { gap: "home-acts-gap", wrap: true });
  assert.equal(declarationsOf(read(CSS), ".home__actions").get("flex-wrap"), "wrap");
  assert.notEqual(blockOf(PAGE, "homeActions"), "", `${PAGE} has no generated block homeActions`);
  assert.equal(read(PAGE).includes("export function homeRegion("), false, "the page keeps homeRegion");
  assert.match(read("packages/workbench/home.js"), /parts\.homeActionsElement\(document\)/);
  assert.notEqual(blockOf(MYGO, "homeActions"), "", `${MYGO} has no generated block homeActions`);
  assert.equal(read(MYGO).includes("ui.Row(c).Gap(s.metrics.homeActsGap).Children("), false, "mygo draws the row of the buttons by hand");
  assert.match(read(MYGO), /s\.homeActions\(c, func\(\) \{/);
  assert.equal(read(GPUIKIT).includes("pub fn home_actions("), false, "gpuikit keeps home_actions");
  assert.ok(rustTokens(read("packages/workbench-gpuikit/src/home_page.rs")).includes(rustTokens("HomeActions::new(look.frame)")), "gpuikit draws the row of the spec");
});

// The state badge of a setup part (F1987-34.02) is a placement of controlsBadge, the Badge of the view kit, as cardHeadBadge is: each
// host picks the label and the tone of the state from its table, which is the model of the row, and the Badge draws them. The inventory
// named the tables as places, so the part counted as drawn by hand.
test("the state badge of a setup part is a placement of controlsBadge that draws nothing of its own", () => {
  const part = JSON.parse(read("docs/spec/component-inventory.json")).parts.find((each) => each.name === "setupStateBadge");
  assert.equal(part.spec, "controlsBadge");
  for (const host of ["page", "mygo", "gpuikit"]) assert.deepEqual(part[host], [], `setupStateBadge names a place of ${host}`);
});

// The mark of a project and a plugin (F1987-34.04, design .p-ic): projectMark is a text of the family home, the capital first letter in
// the chrome color mark-fg on the hue of the hash of the id at mark-saturation and mark-lightness, mark square, mark-r round. Each host
// drew it by hand: letterMark with the rule .mark, drawMark with markColor, mark with mark_color.
test("the mark of a project is the text projectMark of the family home on the hue of its id", () => {
  const mark = repositorySpec().find((component) => component.name === "projectMark");
  assert.deepEqual(mark?.look.fill, { hue: "id", saturation: "mark-saturation", lightness: "mark-lightness" });
  assert.deepEqual(mark?.look.color, { chrome: "mark-fg" });
  const factory = pageFactory("projectMark");
  const styled = {};
  const doc = { createElement: () => ({ dataset: {}, style: { setProperty: (key, value) => { styled[key] = value; } } }) };
  assert.equal(factory(doc, { text: "A", id: "alpha" }).textContent, "A");
  assert.equal(styled["--hue"], "38");
  assert.equal(declarationsOf(read(CSS), ".mark").get("background"), "hsl(var(--hue) var(--mark-saturation) var(--mark-lightness))");
  assert.equal(read("packages/workbench/settings.css").includes(".mark {"), false, "settings.css keeps the hand rule .mark");
  assert.match(blockOf(MYGO, "projectMark"), /hueColor\(id, s\.chromePercent\("mark-saturation"\), s\.chromePercent\("mark-lightness"\)\)/);
  assert.equal(read(MYGO).includes("func markColor("), false, "mygo keeps markColor");
  assert.match(blockOf(GPUIKIT, "projectMark"), /crate::components::hue_color\(/);
  assert.equal(read(GPUIKIT).includes("pub fn mark_color("), false, "gpuikit keeps mark_color");
});

// The brand line of the launcher (F1987-34.06): homeBrand is a row of the family home of the logo homeLogo, a mark of the declared image
// icon brand-logo home-brand-mark high in the brand text color of the mode, and the question homeQuestion, muted at set-text. Each host
// drew the line by hand: homeBrand with drawBrandLogo, drawHomeStart, home_start.
test("the brand line of the launcher is the row homeBrand of the logo homeLogo and the question homeQuestion", () => {
  const spec = repositorySpec();
  assert.deepEqual(spec.find((component) => component.name === "homeBrand")?.look,
    { align: "center", gap: "home-brand-gap", margin: ["u-0", "u-0", "home-brand-below", "u-0"] });
  assert.deepEqual(spec.find((component) => component.name === "homeLogo")?.look, { size: "home-brand-mark", image: true, color: { mode: "brand-text" } });
  assert.deepEqual(spec.find((component) => component.name === "homeQuestion")?.look, { size: "set-text", line: "line-height", color: "muted" });
  for (const name of ["homeBrand", "homeLogo", "homeQuestion"]) {
    for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, name), "", `${path} has no generated block ${name}`);
  }
  assert.equal(read(PAGE).includes("export function homeBrand("), false, "the page keeps homeBrand");
  assert.equal(read(MYGO).includes("func (s *Shell) drawHomeStart("), false, "mygo keeps drawHomeStart");
  assert.equal(read(GPUIKIT).includes("pub fn home_start("), false, "gpuikit keeps home_start");
  assert.match(blockOf(MYGO, "homeLogo"), /s\.drawImageIcon\(c, icon, s\.modeValue\("brand-text"\)/);
});

// The screen of the launcher (F1987-34.08): homeScreen is a column of the family home on bg1 that scrolls, homePad the column that
// centres the launcher inside the home padding, and homePanel the launcher column of the home width whose parts stand u-6 apart (design
// .ln and .ln-in). Each host drew them by hand: homeScreen with the rules #home, .home and .home__panel, drawHomeFrame and home_frame.
test("the screen of the launcher is the column homeScreen of the column homePad of the column homePanel", () => {
  const spec = repositorySpec();
  assert.deepEqual(spec.find((component) => component.name === "homeScreen")?.look, { direction: "column", background: "bg1", scroll: true, grow: true, hidden: true });
  assert.deepEqual(spec.find((component) => component.name === "homePad")?.look,
    { direction: "column", align: "center", padding: ["home-pad-top", "home-pad-x", "home-pad-bottom", "home-pad-x"], width: "fill" });
  assert.deepEqual(spec.find((component) => component.name === "homePanel")?.look, { direction: "column", gap: "u-6", width: "fill", maxWidth: "home-w" });
  for (const name of ["homeScreen", "homePad", "homePanel"]) {
    for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, name), "", `${path} has no generated block ${name}`);
  }
  assert.equal(read(PAGE).includes("export function homeScreen("), false, "the page keeps homeScreen");
  assert.equal(read(MYGO).includes("func (s *Shell) drawHomeFrame("), false, "mygo keeps drawHomeFrame");
  assert.equal(read(GPUIKIT).includes(".max_w(px(look.width))"), false, "gpuikit draws the launcher column by hand");
});

// The buttons of the launcher actions (F1987-34.11): homeActionButton is the button of the component set (.c-btn) at the height of the
// launcher actions home-acts-h (.ln-acts .c-btn), its icon act-icon before its label, and the primary look while primary is set. The page
// drew it as the workbench button with rules of .home__actions, mygo by uiIconButton and gpuikit as ControlsButton of field-h.
test("the buttons of the launcher actions are the button homeActionButton of the family home, home-acts-h high", () => {
  const button = repositorySpec().find((component) => component.name === "homeActionButton");
  assert.equal(button?.look.height, "home-acts-h");
  assert.deepEqual(button?.modifiers.map((each) => each.modifier), ["primary"]);
  for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, "homeActionButton"), "", `${path} has no generated block homeActionButton`);
  assert.equal(read(PAGE).includes("export function homeButton("), false, "the page keeps homeButton");
  assert.equal(read(CSS).includes(".home__actions .ui-button"), false, "home.css keeps the hand rules of the action buttons");
  assert.equal(read(MYGO).includes("func (s *Shell) uiIconButton("), false, "mygo keeps uiIconButton");
  assert.ok(rustTokens(read("packages/workbench-gpuikit/src/home_page.rs")).includes(rustTokens("HomeActionButton::new(")), "gpuikit draws the button of the spec");
});

// The control of a setup row (F1987-34.13): setupControl is the column of the family home that stacks the state badge over the file of
// the part, set-caption-gap apart, and setupFile the file, muted at the small text and wrapping anywhere. The row around them is the row
// of the settings tab. The page drew setupControl with two hand rules .set-setup, mygo and gpuikit a column of their own.
test("the control of a setup row is the column setupControl of the badge and the file setupFile", () => {
  const spec = repositorySpec();
  assert.deepEqual(spec.find((component) => component.name === "setupControl")?.look,
    { direction: "column", align: "start", gap: "set-caption-gap", padding: ["u-4", "u-0"], grow: true });
  assert.deepEqual(spec.find((component) => component.name === "setupFile")?.look, { scale: "text-small-at-base", wrap: "anywhere", color: "muted" });
  for (const name of ["setupControl", "setupFile"]) {
    for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, name), "", `${path} has no generated block ${name}`);
  }
  assert.equal(read("packages/workbench/components-pages.js").includes("export function setupControl("), false, "the page keeps setupControl");
  assert.equal(read("packages/workbench/settings.css").includes(".set-setup {"), false, "settings.css keeps the hand rule .set-setup");
  assert.equal(read("packages/workbench/app.css").includes(".set-setup{"), false, "app.css keeps the hand rule .set-setup");
  assert.match(read("packages/workbench-mygo/src/components_settings.go"), /s\.setupControl\(c, func\(\) \{/);
  assert.ok(rustTokens(read("packages/workbench-gpuikit/src/components_setup.rs")).includes(rustTokens("SetupControl::new(")), "gpuikit draws the column of the spec");
});

// The column of the project tabs (F1987-34.16): projectColumn is the column of the family home at the side of the work area, the group
// of the project tabs, project-column-w wide on the card fill with the line on its inner edge: the right edge of the left column, and the
// left edge of the right column under the modifier place right. The page drew it with hand rules .project-column, mygo and gpuikit by
// hand with the border of each place.
test("the column of the project tabs is the row projectColumn, whose place right moves its line to the left edge", () => {
  const column = repositorySpec().find((component) => component.name === "projectColumn");
  assert.equal(column?.look.width, "project-column-w");
  assert.deepEqual(column?.look.border, { sides: ["right"], color: "edge" });
  assert.deepEqual(column?.modifiers, [{ modifier: "place", value: "right", look: { sides: ["left"] } }]);
  for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, "projectColumn"), "", `${path} has no generated block projectColumn`);
  assert.equal(existsSync(new URL("../../packages/workbench/components-bar.js", import.meta.url)), false, "the page keeps components-bar.js");
  assert.equal(read("packages/workbench/app.css").includes(".project-column{"), false, "app.css keeps the hand rule .project-column");
  assert.match(read("packages/workbench-mygo/src/components_projects.go"), /s\.projectColumn\(c, "core\.projects\.column", func\(\) \{/);
  assert.equal(existsSync(new URL("../../packages/workbench-gpuikit/src/components_projects.rs", import.meta.url)), false, "gpuikit keeps project_column");
});

// The row of the project tabs under the work area (F1987-34.18): projectRow is the row of the family home, the group of the project tabs
// on the card fill with the line on its top edge, as high as its padding, a tab and the line, as .pos-bottom .ptabs of the design is. The
// page drew it with the strip rules .tabs--bottom at the height of the title bar row, mygo and gpuikit by hand at the height of a tab of
// the column.
test("the row of the project tabs under the work area is the row projectRow with the line on its top edge", () => {
  const row = repositorySpec().find((component) => component.name === "projectRow");
  assert.deepEqual(row?.look.border, { sides: ["top"], color: "edge" });
  assert.equal(row?.look.height, undefined, "the row takes the height of its content");
  for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, "projectRow"), "", `${path} has no generated block projectRow`);
  assert.equal(read("packages/workbench/app.css").includes(".tabs--bottom{"), false, "app.css keeps the hand rule .tabs--bottom");
  assert.match(read("packages/workbench-mygo/src/components_projects.go"), /s\.projectRow\(c, func\(\) \{/);
  assert.equal(existsSync(new URL("../../packages/workbench-gpuikit/src/components_projects.rs", import.meta.url)), false, "gpuikit keeps project_row");
});

// The project row (F1987-34.21): homeRow is the grid row of the family home of the mark, the name and path column, the meta and the row
// buttons, homeRowName the name button with the slot of its Open badge, and homeRowConfirm the row of a removal question with the
// question homeRowQuestion and the answer buttons homeRowConfirmButtons, as .ln-row, .ln-name and .ln-row.conf of the design draw them.
// The row is on bg4 under the pointer and on acc-soft while selected, has its rule line while it follows another row, and is the group
// home-row whose hover shows its buttons. The page drew them with hand rules of .home-row, mygo and gpuikit by hand.
test("the project row, its name and its confirm row are the components homeRow, homeRowName and homeRowConfirm", () => {
  const spec = repositorySpec();
  const row = spec.find((component) => component.name === "homeRow");
  assert.deepEqual(row?.states, [{ state: "hover", look: { background: "bg4" }, design: "docs/design/settings-projects-plugins.html:443 .ln-row:hover:not(.hi)" }]);
  assert.equal(row?.look.group, "home-row");
  assert.deepEqual(row?.modifiers.map((each) => each.modifier), ["selected", "separated"]);
  for (const name of ["homeRow", "homeRowMain", "homeRowName", "homeRowConfirm", "homeRowQuestion", "homeRowConfirmButtons"]) {
    for (const path of [PAGE, MYGO, GPUIKIT]) assert.notEqual(blockOf(path, name), "", `${path} has no generated block ${name}`);
  }
  assert.equal(read(CSS).includes(".home-row:first-child{"), false, "home.css keeps the hand rules of .home-row");
  assert.equal(read(CSS).includes("#home button"), false, "home.css keeps the hand rules of #home button");
  assert.equal(read(CSS).includes("#home [hidden]"), false, "home.css keeps the hand rule #home [hidden]");
  assert.equal(read(PAGE).includes("export function homeRow("), false, "the page keeps homeRow");
  assert.equal(read(MYGO).includes("line := ui.Row(c)"), false, "mygo draws the row by hand");
  assert.equal(read(GPUIKIT).includes("fn home_row("), false, "gpuikit keeps home_row");
});
