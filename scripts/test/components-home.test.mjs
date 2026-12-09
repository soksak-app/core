// The components of the family home are written from docs/spec/components/home.json into the page, mygo and gpuikit
// (docs/spec/host-parity.md#components-from-one-spec). These tests hold each written component to the look of its reference: the design
// file docs/design/settings-projects-plugins.html where it draws the part, the page where it does not.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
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
	ui.Text(at, text).Wrap().FontSize(s.step("size-caption")).FixedLineHeight(s.step("line-caption")).TextColor(s.palette.Muted)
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
}

impl RenderOnce for HomeRowMissing {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .text_size(self.look.step("size-caption"))
            .line_height(self.look.step("line-caption"))
            .text_color(self.look.palette.muted)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}`;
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
