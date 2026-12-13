// The components of docs/spec/components/<family>.json are written into each workbench by scripts/generate-components.mjs
// (docs/spec/host-parity.md#components-from-one-spec). These tests hold the tracked blocks to the spec, hold the written components to
// what the hand-written components drew, and hold the reader and the comparison to their refusals and findings.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { blocksOf, componentFindings, componentOutputs, readSpec, repositorySpec } from "../generate-components.mjs";
// The components of the families that gpuikit draws: a family without a gpuikit file, frames among them, has no gpuikit writer.
const gpuikitSpec = () => repositorySpec().filter((component) => generator.FAMILIES[component.family].gpuikit !== null);
import { cssBlocks } from "../generate-view-ui.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the generated blocks of every workbench are what the components spec gives", () => {
  assert.deepEqual(componentFindings(), []);
});

// The spec is one file for each family, so the workers of two families write two files (F1987).
test("the components spec is one file for each family, and each file holds the components of its family only", () => {
  assert.equal(existsSync(join(REPOSITORY, "docs/spec/components.json")), false, "the one spec file docs/spec/components.json remains");
  assert.equal(generator.SPEC_DIR, "docs/spec/components");
  const files = readdirSync(join(REPOSITORY, "docs/spec/components")).filter((name) => name.endsWith(".json")).sort();
  for (const file of files) {
    assert.ok(Object.hasOwn(generator.FAMILIES, file.replace(/\.json$/, "")), `${file} is the file of no family of FAMILIES`);
    const spec = JSON.parse(read(`docs/spec/components/${file}`));
    // A family file may name the text font of the root of its surface (F1987-73.03).
    assert.deepEqual(Object.keys(spec).filter((key) => key !== "text"), ["family", "components"]);
    if (spec.text !== undefined) assert.deepEqual(Object.keys(spec.text), ["font"], `${file}: text`);
    assert.equal(spec.family, file.replace(/\.json$/, ""));
    for (const component of spec.components) assert.equal(component.family, spec.family, `${file}: ${component.name}`);
  }
  const bars = JSON.parse(read("docs/spec/components/status.json"));
  assert.equal(generator.readFamilies({ "docs/spec/components/status.json": bars }).components.length, bars.components.length);
  assert.throws(() => generator.readFamilies({ "docs/spec/components/status.json": { ...bars, family: "notice" } }),
    /docs\/spec\/components\/status\.json: the file names the family notice/);
  const strayed = { ...bars, components: [{ ...bars.components[0], family: "notice" }] };
  assert.throws(() => generator.readFamilies({ "docs/spec/components/status.json": strayed }),
    /docs\/spec\/components\/status\.json: the component statusBar has the family notice/);
  // The spec reads every family file, in the order of the file names.
  const namesOf = (file) => JSON.parse(read(`docs/spec/components/${file}`)).components.map((component) => component.name);
  assert.deepEqual(repositorySpec().map((component) => component.name), files.flatMap(namesOf));
});

// Each family of the inventory names the files of its four implementations, so a worker of a family knows where the writers put its
// components; the plugin kit (@soksak/plugin-api ui-shapes.js and ui-style.js) is the copy of the page files of the family controls (F1987).
test("each family of the inventory names the target files of the page, mygo and gpuikit, and the controls reach the plugin kit", () => {
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const families = [...new Set(inventory.parts.map((part) => part.family))];
  for (const family of families) assert.ok(Object.hasOwn(generator.FAMILIES, family), `the family ${family} of the inventory has no files`);
  assert.deepEqual(Object.keys(generator.FAMILIES).sort(),
    ["card", "controls", "debug", "frames", "generic", "home", "menu", "notice", "room", "settings", "sidebar", "status", "toast"]);
  for (const [family, files] of Object.entries(generator.FAMILIES)) {
    assert.deepEqual(Object.keys(files), ["page", "css", "mygo", "gpuikit"], family);
    for (const path of Object.values(files)) if (path !== null) assert.ok(existsSync(join(REPOSITORY, path)), `${family}: ${path} does not exist`);
  }
  // The clubhouse is a bundled plugin, so every workbench draws the room parts from generated native code, and the plugin kit copies the
  // page files of the family room, which scripts/generate-view-ui.mjs copies into @soksak/plugin-api (F1987-6.82).
  assert.deepEqual(generator.FAMILIES.room, { page: "packages/workbench/components-room.js", css: "packages/workbench/room.css",
    mygo: "packages/workbench-mygo/src/components_room.go", gpuikit: "packages/workbench-gpuikit/src/components_room.rs" });
  // The room has the custom elements of the plugin binding, as the controls have.
  assert.deepEqual(generator.TARGETS.map((target) => target.file("room")), ["packages/workbench/components-room.js", "packages/workbench/room.css",
    "packages/workbench-mygo/src/components_room.go", "packages/workbench-gpuikit/src/components_room.rs", "packages/plugin-api/ui-elements.js",
    "packages/plugin-api/ui-elements.d.ts"]);
  // The frames of a view, which only the kit draws, have page files only, which scripts/generate-view-ui.mjs copies into
  // @soksak/plugin-api, and no element of the plugin binding (F1987-71.42).
  assert.deepEqual(generator.FAMILIES.frames, { page: "packages/workbench/components-frames.js", css: "packages/workbench/frames.css", mygo: null, gpuikit: null });
  assert.deepEqual(generator.TARGETS.map((target) => target.file("frames")), ["packages/workbench/components-frames.js", "packages/workbench/frames.css", null, null, null, null]);
  assert.equal(generator.FAMILIES.controls.page, "packages/workbench/components-form.js");
  assert.equal(generator.FAMILIES.controls.css, "packages/workbench/settings.css");
  const [{ bars: _bars, ...bar }] = JSON.parse(read("docs/spec/components/status.json")).components;
  assert.throws(() => readSpec({ components: [{ ...bar, family: "bars" }] }, DECLARATION), /component statusBar: has the family bars, which is no family of/);
  const files = generator.TARGETS.map((target) => target.file("menu"));
  assert.deepEqual(files, [generator.FAMILIES.menu.page, generator.FAMILIES.menu.css, generator.FAMILIES.menu.mygo, generator.FAMILIES.menu.gpuikit, null, null]);
});

/** A document whose elements keep the fields that the factories write, and print them as the page would. */
function fakeDocument() {
  return {
    createElement(tag) {
      const el = { tag, className: "", type: undefined, dataset: {}, textContent: "" };
      el.toString = () => {
        const attributes = [`class="${el.className}"`];
        if (el.type !== undefined) attributes.push(`type="${el.type}"`);
        for (const [key, value] of Object.entries(el.dataset)) attributes.push(`data-${key}="${value}"`);
        return `<${tag} ${attributes.join(" ")}>${el.textContent}</${tag}>`;
      };
      return el;
    },
  };
}

test("the page factories of statusText and statusButton draw the elements that the hand-written factories drew", async () => {
  const { statusTextElement, statusButtonElement } = await import("../../packages/workbench/components-bars.js");
  const doc = fakeDocument();
  // The elements of the hand-written factories of components-bars.js before F1987, for the calls of statusbar.js.
  assert.equal(String(statusTextElement(doc, { text: "", name: "core.statusbar.project" })), '<span class="statusbar__item" data-expose="core.statusbar.project"></span>');
  assert.equal(String(statusTextElement(doc)), '<span class="statusbar__item"></span>');
  assert.equal(String(statusButtonElement(doc, { label: "+ 새 창", name: "core.home.status.new" })),
    '<button class="statusbar__item" type="button" data-expose="core.home.status.new">+ 새 창</button>');
});

/** The declarations of the rules of app.css whose selector is selector, as property → value. */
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

test("the page rules of statusText and statusButton draw what the bar, the body and the button rules drew", () => {
  const css = read("packages/workbench/app.css");
  const bar = declarationsOf(css, ".statusbar");
  const body = declarationsOf(css, "body");
  // The body sets its line height in the font shorthand: var(--size)/var(--line-height) var(--font).
  const bodyLine = /\/(var\(--[\w-]+\))/.exec(body.get("font"))[1];
  const item = declarationsOf(css, ".statusbar__item");
  for (const rule of [item, declarationsOf(css, "button.statusbar__item")]) {
    assert.equal(rule.get("font-family"), bar.get("font-family"), "an item draws another font than its bar");
    assert.equal(rule.get("font-size"), bar.get("font-size"), "an item draws another size than its bar");
    assert.equal(rule.get("line-height"), bodyLine, "an item draws another line than the page");
  }
  assert.equal(item.get("color"), undefined, "a text item takes the color of its bar");
  // The rules of the button of the bar before F1987: .statusbar button and .statusbar button:hover.
  const button = declarationsOf(css, "button.statusbar__item");
  for (const [property, value] of [["border", "0"], ["background", "none"], ["padding", "0"], ["color", "var(--fg2)"], ["cursor", "pointer"]]) {
    assert.equal(button.get(property), value, `the button of the bar draws ${property} ${button.get(property)}`);
  }
  assert.deepEqual([...declarationsOf(css, "button.statusbar__item:hover")], [["color", "var(--fg)"], ["text-decoration", "underline"]]);
  assert.equal(declarationsOf(css, ".statusbar button").size, 0, "the hand-written rule of the button of the bar stays beside the generated one");
});

/** A spec of one component, changed by change. */
function specWith(change = (component) => component) {
  const spec = JSON.parse(read("docs/spec/components/status.json"));
  spec.components = [change(structuredClone(spec.components.find((component) => component.name === "statusText")))];
  return spec;
}
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

test("the spec reader refuses an unknown field, a metric that is no chrome metric and a color that is no theme token", () => {
  assert.equal(readSpec(specWith(), DECLARATION).length, 1);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, shadow: 1 })), DECLARATION), /component statusText: the component has the unknown field shadow/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, look: { ...c.look, size: "statusbar-size" } })), DECLARATION),
    /look size names statusbar-size, which is no chrome metric/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, look: { ...c.look, color: "fg9" } })), DECLARATION),
    /the look color fg9 is no color parameter and no theme token/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, behaviors: ["hover"] })), DECLARATION), /has the behavior hover/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, targets: { ...c.targets, gpuikit: { inherits: ["font"] } } })), DECLARATION),
    /the target gpuikit inherits without a reason/);
});

/** Runs run on a tree that holds the given files under a temporary folder. */
function withTree(files, run) {
  const root = mkdtempSync(join(tmpdir(), "generate-components-test-"));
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

test("a block that differs from the spec, a missing block and a block of no component are findings, and a write fills each block", () => {
  const components = repositorySpec();
  const { files } = componentOutputs(components);
  const page = "packages/workbench/components-bars.js";
  const changed = { ...files, [page]: files[page].replace('el.className = "statusbar__item"', 'el.className = "statusbar__other"') };
  withTree(changed, (root) => {
    const { findings, files: written } = componentOutputs(components, root);
    assert.ok(findings.some((finding) => /generated block statusText differs from docs\/spec\/components\/status.json/.test(finding)), findings.join("\n"));
    assert.deepEqual(written, files, "a write does not restore the blocks");
  });
  const [path, text] = [page, files[page]];
  const lines = text.split("\n");
  const { start, end } = blocksOf(text, path).get("statusText");
  const without = [...lines.slice(0, start), ...lines.slice(end + 1)].join("\n");
  withTree({ ...files, [path]: `${without}\n// generated:begin oldText\n// generated:end oldText\n` }, (root) => {
    const { findings } = componentOutputs(components, root);
    assert.ok(findings.includes(`${path}: the generated block statusText is missing; mark its place with generated:begin and generated:end lines`), findings.join("\n"));
    assert.ok(findings.includes(`${path}: the generated block oldText names no component of docs/spec/components`), findings.join("\n"));
  });
  assert.throws(() => blocksOf("// generated:begin a\n", "x.js"), /x\.js:1: the block a has no end/);
});

/** The statements of a Go function of a text, without its comments and the indentation of its lines. */
const goStatements = (text) => text.split("\n").map((line) => line.trim()).filter((line) => line !== "" && !line.startsWith("//"));

test("the mygo writer draws statusText and statusButton with the builder chains of the hand-written components", () => {
  const { files } = componentOutputs(repositorySpec());
  const go = files["packages/workbench-mygo/src/components_bars.go"];
  const mono = 's.options.Declared.ChromeValue("ui-mono-font")';
  const line = "lineBox(s.metrics.statusbarText, s.metrics.lineHeight)";
  // Each text writes its whole typography, the regular weight and the body tracking too (F1987-73).
  const typed = 'FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.statusbarText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em")))';
  // The statements of the hand-written components of components_bars.go before F1988, with settingsMono() and statusLine() written
  // out as the two helpers returned them; the button states the size of its label on the element that it presses, which the element
  // tree reads (F1987-6.4), and draws the focus of a part (docs/spec/cases/part-focus.json).
  const hand = {
    statusText: `func (s *Shell) statusText(c *ui.Context, name, text string, color ui.Color) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Shrink(0).SingleLine().Font(${mono}).FontSize(s.metrics.statusbarText).FixedLineHeight(${line}).${typed}.TextColor(color)
}`,
    statusButton: `func (s *Shell) statusButton(c *ui.Context, name, command, label string, params any, color ui.Color) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontSize(s.metrics.statusbarText)
	s.partFocus(button, button.FocusVisible(), 0)
	hovered := button.Hovered()
	if hovered {
		color = s.palette.Fg
	}
	button.Children(func() {
		text := ui.Text(c, label).SingleLine().Font(${mono}).FontSize(s.metrics.statusbarText).FixedLineHeight(${line}).${typed}.TextColor(color)
		if hovered {
			text = text.Underline()
		}
	})
	return button
}`,
  };
  for (const [name, text] of Object.entries(hand)) {
    const { start, end } = blocksOf(go, "components_bars.go").get(name);
    // The block of statusBar goes on with the bars that draw it (F2083), which generate-bars.test.mjs checks.
    const expected = goStatements(text);
    assert.deepEqual(goStatements(go.split("\n").slice(start, end + 1).join("\n")).slice(0, expected.length), expected, `${name} draws another chain`);
  }
});

/**
 * The tokens of a Rust text without its comments, its white space and the comma that the formatter puts before a closing bracket when it
 * breaks a call over lines, so the formatter's line breaks do not count.
 */
const rustTokens = (text) => text.split("\n").filter((line) => !line.trim().startsWith("//")).join(" ").replace(/\s+/g, "").replace(/,([)\]}])/g, "$1");

test("the gpuikit writer draws StatusText and StatusButton with the style chains of the hand-written components", () => {
  const { files } = componentOutputs(repositorySpec());
  const rust = files["packages/workbench-gpuikit/src/components_bars.rs"];
  const block = (name) => {
    const { start, end } = blocksOf(rust, "components_bars.rs").get(name);
    return rust.split("\n").slice(start, end + 1).join("\n");
  };
  // The hand-written components of components_bars.rs before F1989, with status_line(&self.look) written out as the helper returned it;
  // the button keeps a focus handle and draws the focus of a part (docs/spec/cases/part-focus.json).
  // The text draws the declared font ui-mono-font, whose stack_font is the trait StackFont of components.rs (F1987-73).
  const hand = `use crate::components::StackFont as _;
#[derive(IntoElement)]
pub struct StatusText {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    color: Rgba,
    look: FrameLook,
}

impl StatusText {
    pub fn new(text: impl Into<SharedString>, color: Rgba, look: FrameLook) -> Self {
        Self {
            named: None,
            text: text.into(),
            color,
            look: look.unframed(),
        }
    }

    pub fn named(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>) -> Self {
        self.named = Some((binder.clone(), name.into()));
        self
    }

    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let Some((_, name)) = &self.named else {
            return Vec::new();
        };
        let control = crate::settings_controls::Control::new(name.clone(), self.text.clone());
        vec![control]
    }
}

impl StatusText {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let text = div()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .letter_spacing(declarations().length("statusbar-text") * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.color)
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for StatusText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}

#[derive(IntoElement)]
pub struct StatusButton {
    binder: Rc<Binder>,
    name: SharedString,
    label: SharedString,
    color: Rgba,
    look: FrameLook,
    press: Option<Press>,
    commands: crate::settings_controls::Gestures,
}

impl StatusButton {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        color: Rgba,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            label: label.into(),
            color,
            look: look.unframed(),
            press: None,
            commands: crate::settings_controls::Gestures::default(),
        }
    }

    pub fn on_press(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {
        self.commands = self.commands.on(crate::settings_controls::Gesture::Press, command);
        self
    }

    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.label.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }
}

impl StatusButton {
    fn drawn(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.press.is_none() {
            self.press = self
                .commands
                .press()
                .and_then(|command| self.binder.press(command));
        }
        let id = ElementId::Name(format!("{}/{}", self.name, self.label).into());
        let focus = crate::components::part_focus_handle(id.clone(), true, window, cx);
        let ring = crate::components::part_focus(&self.look);
        let fg = self.look.palette.fg;
        let button = crate::components::accessible(div().id(id), "button", self.label.clone())
            .track_focus(&focus)
            .cursor_pointer()
            .stack_font(&FontStack::declared(declarations().token("ui-mono-font")))
            .flex_none()
            .whitespace_nowrap()
            .text_size(declarations().length("statusbar-text"))
            .letter_spacing(declarations().length("statusbar-text") * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(declarations().length("statusbar-text")))
            .font_weight(self.look.weight("weight-regular"))
            .text_color(self.color)
            .hover(move |style| style.text_color(fg).underline())
            .focus_visible(move |style| style.shadow(ring))
            .when_some(self.press.clone(), |button, press| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx)
                })
            })
            .child(self.label.clone());
        let bound = Bound::new(self.binder, self.name, button)
            .focus(&focus)
            .role("button")
            .text(self.label)
            .held(self.commands.press())
            .disabled(self.press.is_none());
        match self.press {
            Some(press) => bound.on_press(press),
            None => bound,
        }
    }
}

impl RenderOnce for StatusButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.label.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}`;
  assert.equal(rustTokens(`${block("statusText")}\n${block("statusButton")}`), rustTokens(hand));
});

// F1990: the row and the space of the bars family.

test("the page writes statusBar and statusSpacer with the rules that app.css held", () => {
  const css = read("packages/workbench/app.css");
  // The rules of .statusbar and .statusbar__spacer before F1990.
  assert.deepEqual([...declarationsOf(css, ".statusbar")], [["display", "flex"], ["align-items", "center"], ["gap", "var(--statusbar-gap)"],
    ["flex", "0 0 auto"], ["height", "var(--statusbar-h)"], ["padding", "0 var(--statusbar-pad)"], ["border-top", "var(--bw) solid var(--line)"],
    ["background", "var(--bg2)"], ["font-family", "var(--ui-mono-font)"], ["font-size", "var(--statusbar-text)"], ["color", "var(--fg3)"]]);
  assert.deepEqual([...declarationsOf(css, ".statusbar__spacer")], [["flex", "1 1 auto"]]);
});

test("the page factories of statusBar and statusSpacer draw the elements that the hand-written factories drew", async () => {
  const { statusBarApply, statusSpacerElement } = await import("../../packages/workbench/components-bars.js");
  const doc = fakeDocument();
  const root = doc.createElement("div");
  root.dataset.expose = "core.statusbar";
  assert.equal(statusBarApply(root), root);
  assert.equal(String(root), '<div class="statusbar" data-expose="core.statusbar"></div>');
  assert.equal(String(statusSpacerElement(doc)), '<span class="statusbar__spacer"></span>');
});

test("the mygo writer draws statusBar and statusSpacer with the builder chains of the hand-written components", () => {
  const { files } = componentOutputs(repositorySpec());
  const go = files["packages/workbench-mygo/src/components_bars.go"];
  // The statements of the hand-written components of components_bars.go before F1990, with m := s.metrics written out, and the bar,
  // which is fixed, kept from shrinking as flex:0 0 auto keeps it on the page (F1987-4.7).
  const hand = {
    statusBar: `func (s *Shell) statusBar(c *ui.Context, name string, width, height, topLine float32, children func()) {
	sizeAxes(ui.Row(s.binder.Name(c, name, "")), width, height).Shrink(0).Padding(0, s.metrics.statusbarPad, 0, s.metrics.statusbarPad).AlignItems(ui.Center).Gap(s.metrics.statusbarGap).Background(s.palette.Bg2).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Line).Role(ui.RoleGroup).Label(name).Children(children)
}`,
    statusSpacer: `func statusSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}`,
  };
  for (const [name, text] of Object.entries(hand)) {
    const { start, end } = blocksOf(go, "components_bars.go").get(name);
    // The block of statusBar holds the bars of the row after the row (F1987-7.05); the row is the statements before the first values type.
    const statements = goStatements(go.split("\n").slice(start, end + 1).join("\n"));
    const bars = statements.findIndex((line) => /^type \w+StatusBarValues struct \{$/.test(line));
    assert.equal(bars === -1, name !== "statusBar", `${name} holds bars`);
    assert.deepEqual(bars === -1 ? statements : statements.slice(0, bars), goStatements(text), `${name} draws another chain`);
  }
});

test("the gpuikit writer draws StatusBar and StatusSpacer with the style chains of the hand-written components", () => {
  const { files } = componentOutputs(repositorySpec());
  const rust = files["packages/workbench-gpuikit/src/components_bars.rs"];
  const block = (name) => {
    const { start, end } = blocksOf(rust, "components_bars.rs").get(name);
    const text = rust.split("\n").slice(start, end + 1).join("\n");
    // The block of StatusBar also holds the bars that it composes (F1987-7.05), from their values struct on.
    const bars = text.indexOf("\n#[derive(Clone, Debug, Default)]");
    return bars < 0 ? text : text.slice(0, bars);
  };
  // The hand-written components of components_bars.rs before F1990, with the local bar named row.
  const hand = `#[derive(IntoElement)]
pub struct StatusBar {
    binder: Rc<Binder>,
    name: SharedString,
    size: (crate::components_spec::SpecLength, crate::components_spec::SpecLength),
    top_line: Pixels,
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl StatusBar {
    pub fn new(
        binder: &Rc<Binder>,
        name: impl Into<SharedString>,
        size: (crate::components_spec::SpecLength, crate::components_spec::SpecLength),
        top_line: Pixels,
        look: FrameLook,
    ) -> Self {
        Self {
            binder: binder.clone(),
            name: name.into(),
            size,
            top_line,
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(&mut self, children.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}


impl ParentElement for StatusBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.look.palette;
        let bar = div()
            .flex()
            .items_center()
            .flex_none()
            .when_some(self.size.0.px(), |row, width| row.w(width))
            .when(
                self.size.0 == crate::components_spec::SpecLength::Fill,
                |row| row.flex_grow(1.).flex_basis(gpui_kit::px(0.)).min_w_0(),
            )
            .when_some(self.size.1.px(), |row, height| row.h(height))
            .when(
                self.size.1 == crate::components_spec::SpecLength::Fill,
                |row| row.flex_grow(1.).flex_basis(gpui_kit::px(0.)).min_h_0(),
            )
            .px(self.look.length("statusbar-pad"))
            .gap(self.look.length("statusbar-gap"))
            .bg(p.bg2)
            .border_t(self.top_line)
            .border_color(p.line)
            .children(self.children);
        Bound::new(self.binder, self.name, bar).role("group")
    }
}`.replace("let bar = div()", 'let id = ElementId::Name(self.name.clone());\n        let row = crate::components::accessible(div().id(id), "group", self.name.clone())').replace("Bound::new(self.binder, self.name, bar)", "Bound::new(self.binder, self.name, row)");
  // The block of statusBar holds the bars of the row after the row (F1987-7.05); block reads the row before the first values struct.
  assert.equal(rustTokens(block("statusBar")), rustTokens(hand));
  assert.equal(rustTokens(block("statusSpacer")), rustTokens(`#[derive(IntoElement)]
pub struct StatusSpacer;

impl RenderOnce for StatusSpacer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().flex_1()
    }
}`));
});

// F2011: the text fields of a look and the text pieces of the notice center.

/** A text of the notice family whose look is look and whose page target is page. */
const noticeLike = (look, page = { class: "sample-chip" }) => ({
  name: "sampleChip",
  family: "notice",
  summary: "a sample chip",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look,
  states: [],
  behaviors: [],
  targets: { page },
});
const CHIP_LOOK = { mono: true, size: "notice-src-size", weight: 650, wrap: "none", color: "fg2", fill: "bg4", padding: ["u-0", "u-3"], radius: "notice-radius-xs" };

test("the spec reader takes weight, scale, wrap, mono, a box and the page tag, and refuses their wrong values", () => {
  const read = (look, page) => readSpec({ components: [noticeLike(look, page)] }, DECLARATION);
  assert.equal(read(CHIP_LOOK, { class: "sample-chip", tag: "time" }).length, 1);
  assert.equal(read({ scale: "text-small-at-base", weight: "weight-strong", wrap: "wrap", color: "fg" }, { class: "sample-chip", tag: "div" }).length, 1);
  for (const [look, page, refusal] of [
    [{ ...CHIP_LOOK, scale: "title", size: undefined }, undefined, /the look scale title is not text-caption-at-base or text-small-at-base/],
    [{ ...CHIP_LOOK, scale: "text-caption-at-base" }, undefined, /the look has both size and scale/],
    [{ ...CHIP_LOOK, font: "ui-mono-font" }, undefined, /the look has both font and mono/],
    [{ ...CHIP_LOOK, mono: false }, undefined, /the look mono is not true/],
    [{ ...CHIP_LOOK, weight: "bold" }, undefined, /the look weight bold is no font weight/],
    [{ ...CHIP_LOOK, wrap: "clip" }, undefined, /the look wrap clip is not none or wrap/],
    [{ ...CHIP_LOOK, fill: undefined }, undefined, /a box needs a fill or a border, padding and radius/],
    [{ ...CHIP_LOOK, pad: "u-2" }, undefined, /the look pad is no field: a box names its sides in padding/],
    [{ ...CHIP_LOOK, fill: "bg9" }, undefined, /the look fill bg9 is no theme token/],
    // A scale gives the size of its text, so only a line with neither a size nor a scale is refused (F2071).
    [{ ...CHIP_LOOK, size: undefined, line: "line-height" }, undefined, /the look line needs a size or a scale/],
    [CHIP_LOOK, { class: "sample-chip", tag: "p" }, /the target page has the tag p/],
  ]) {
    assert.throws(() => read(JSON.parse(JSON.stringify(look)), page), refusal, String(refusal));
  }
});

/** The nine text pieces of the notice center: the spec name, the page tag and class, and the declarations of the page rule. */
const NOTICE_PIECES = [
  ["noticeHeading", "strong", "notice-center__heading", { "font-size": "var(--notice-title-size)", "font-weight": "var(--notice-title-weight)", color: "var(--fg)" }],
  ["noticeGroupName", "span", "notice-center__group-name", { "font-size": "var(--text-caption)", "font-weight": "var(--notice-title-weight)", color: "var(--fg3)" }],
  ["noticeEntryTitle", "div", "notice-center__title", { "font-size": "var(--text-small)", "font-weight": "var(--weight-strong)", color: "var(--fg)" }],
  ["noticeEntryText", "div", "notice-center__text", { "font-size": "var(--text-small)", color: "var(--fg2)", margin: "var(--notice-meta-top) 0 0 0" }],
  ["noticeTime", "time", "notice-center__time", { "font-family": "var(--font-mono)", "font-size": "var(--notice-src-size)", color: "var(--fg3)", "white-space": "nowrap" }],
  ["noticeSource", "span", "notice-center__source", { "font-family": "var(--font-mono)", "font-size": "var(--notice-src-size)", color: "var(--fg2)",
    padding: "0 var(--u-3)", "border-radius": "var(--notice-radius-xs)", background: "var(--bg4)" }],
  ["noticeFootText", "span", "notice-center__foot-text", { "font-size": "var(--text-caption)", color: "var(--muted)" }],
  ["noticeEmptyText", "span", "notice-center__empty-text", { "font-size": "var(--text-caption)", color: "var(--muted)" }],
  ["noticeQuietLabel", "span", "notice-center__quiet-label", { "font-size": "var(--text-caption)", color: "var(--fg2)" }],
  ["noticeCardText", "span", "notice-line__text", { "font-size": "var(--text-small)", color: "var(--muted)" }],
];

test("the spec declares the ten text pieces of the notice center in the family notice", () => {
  // The unread dot of an entry is a dot of the family, no text piece (F1987-6.8); the title of a card line names nothing, so it is no
  // named piece (F1987-33.06).
  const notice = repositorySpec().filter((component) => component.family === "notice" && component.parts.kind === "text" && component.element !== null);
  assert.deepEqual(notice.map((component) => component.name), NOTICE_PIECES.map(([name]) => name));
});

test("the page factories of the notice pieces draw the tags of the hand-written factories with the class of each piece", async () => {
  const factories = await import("../../packages/workbench/components-notice.js");
  const doc = fakeDocument();
  for (const [name, tag, className] of NOTICE_PIECES) {
    const factory = factories[`${name}Element`];
    assert.equal(typeof factory, "function", `components-notice.js has no factory ${name}Element`);
    assert.equal(String(factory(doc, { text: "text" })), `<${tag} class="${className}">text</${tag}>`);
    assert.equal(String(factory(doc, { text: "text", name: "core.sample" })), `<${tag} class="${className}" data-expose="core.sample">text</${tag}>`);
  }
});

test("the notice group wrappers are declared components in their families", async () => {
  const notice = repositorySpec().filter((component) => component.family === "notice" && component.name.startsWith("noticeGroup"));
  assert.ok(notice.some((component) => component.name === "noticeGroups"));
  const factories = await import("../../packages/workbench/components-notice.js");
  const doc = fakeDocument();
  assert.equal(String(factories.noticeGroupsElement(doc)), '<div class="notice-center__groups"></div>');
  assert.equal(String(factories.noticeGroupElement(doc)), '<section class="notice-center__group"></section>');
});

test("the page notice view uses generated group wrappers", () => {
  const source = read("packages/workbench/notice-view.js");
  assert.match(source, /noticeGroupsElement\(document\)/);
  assert.match(source, /noticeGroupElement\(document\)/);
  assert.doesNotMatch(source, /noticeCenterGroups|noticeCenterGroup/);
});

test("the page rules of the notice pieces draw the values of the .notice-center rules", () => {
  // The weights are the chrome metric notice-title-weight and the step weight-strong, which hold the 650 and the 600 of the design.
  assert.equal(DECLARATION.chrome["notice-title-weight"], "650");
  assert.equal(DECLARATION.scale.weight.strong, 600);
  const css = read("packages/workbench/app.css");
  for (const [name, , className, want] of NOTICE_PIECES) {
    const rule = declarationsOf(css, `.${className}`);
    for (const [property, value] of Object.entries(want)) {
      assert.equal(rule.get(property), value, `${name} draws ${property} ${rule.get(property)} on the page`);
    }
  }
});

/** The text of the generated block name of the file path, or "" when the file holds no such block. */
function blockOf(path, name) {
  const text = read(path);
  const block = blocksOf(text, path).get(name);
  return block === undefined ? "" : text.split("\n").slice(block.start, block.end + 1).join("\n");
}

test("the mygo writer draws the notice pieces with the builder chains of the hand-written helpers", () => {
  // The chains of the hand-written helpers of components_notice.go after F2008, on the element of an optional name; the label of the
  // entry title, the same text as the title, is left to the text itself, and noticeMono() is written as the stack of mono-system.
  const named = (method, statements) => `func (s *Shell) ${method}(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
${statements}
}`;
  const mono = '.Font(s.fontStack("mono-system"))';
  // Each piece writes its whole typography (F1987-73): the font token font where it names no font, the line box of the body line
  // height at its size, its weight or the regular weight, and the body tracking.
  const font = '.Font(s.fontToken("font"))';
  const typed = (size, weight = 's.weight("weight-regular")') => `.FontSize(${size}).FixedLineHeight(lineBox(${size}, s.metrics.lineHeight)).FontWeight(${weight})`
    + `.LetterSpacing(${size} * float32(s.options.Declared.ChromeNumber("letter-spacing", "em")))`;
  const title = 'int(s.options.Declared.ChromeNumber("notice-title-weight", ""))';
  const hand = {
    noticeHeading: `\tui.Text(at, text).Shrink(0).SingleLine()${font}${typed("s.metrics.noticeTitleSize", title)}.TextColor(s.palette.Fg)`,
    noticeGroupName: `\tui.Text(at, text).Shrink(0).SingleLine()${font}${typed("s.textCaption()", title)}.TextColor(s.palette.Fg3)`,
    noticeEntryTitle: `\tui.Text(at, text).Wrap()${font}${typed("s.textSmall()", 's.weight("weight-strong")')}.TextColor(s.palette.Fg)`,
    noticeEntryText: `\tui.Text(at, text).Margin(float32(s.options.Declared.ChromeNumber("notice-meta-top", "px")), 0, 0, 0).Wrap()${font}${typed("s.textSmall()")}.TextColor(s.palette.Fg2)`,
    noticeTime: `\tui.Text(at, text).Shrink(0).SingleLine()${mono}${typed("s.metrics.noticeSrcSize")}.TextColor(s.palette.Fg3)`,
    noticeSource: `\tpad := [4]float32{0, s.step("u-3"), 0, s.step("u-3")}
	ui.Box(at).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.noticeRadiusXs).Background(s.palette.Bg4).Children(func() {
		ui.Text(c, text).SingleLine()${mono}${typed("s.metrics.noticeSrcSize")}.TextColor(s.palette.Fg2)
	})`,
    noticeFootText: `\tui.Text(at, text).Wrap()${font}${typed("s.textCaption()")}.TextColor(s.palette.Muted)`,
    noticeEmptyText: `\tui.Text(at, text).Shrink(0).SingleLine()${font}${typed("s.textCaption()")}.TextColor(s.palette.Muted)`,
    noticeQuietLabel: `\tui.Text(at, text).Shrink(0).SingleLine()${font}${typed("s.textCaption()")}.TextColor(s.palette.Fg2)`,
  };
  for (const [name, statements] of Object.entries(hand)) {
    const block = blockOf("packages/workbench-mygo/src/components_notice.go", name);
    assert.deepEqual(goStatements(block), goStatements(named(name, statements)), `${name} draws another chain`);
  }
});

test("the gpuikit writer draws the notice pieces with the style chains of notice_text_look", () => {
  // The look of each piece in notice_text_look of components_notice.rs after F2008, on the frame look, whose caption and small sizes
  // are the sizes of the content look of the center; a piece that stays on one line neither grows nor shrinks.
  const named = (type, render, calls) => `#[derive(IntoElement)]
pub struct ${type} {
    named: Option<(Rc<Binder>, SharedString)>,
    text: SharedString,
    look: FrameLook,
}

impl ${type} {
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

    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let Some((_, name)) = &self.named else {
            return Vec::new();
        };
        let control = crate::settings_controls::Control::new(name.clone(), self.text.clone());
        vec![control]
    }
}

impl ${type} {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        ${render}let text = div()
            ${calls.join("\n            ")}
            .child(self.text.clone());
        match self.named {
            Some((binder, name)) => Bound::new(binder, name, text)
                .text(self.text)
                .into_any_element(),
            None => text.into_any_element(),
        }
    }
}

impl RenderOnce for ${type} {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}`;
  const line = [".flex_none()", ".whitespace_nowrap()"];
  const mono = '.stack_font(&FontStack::declared(declarations().font_stack("mono-system")))';
  const font = '.stack_font(&self.look.palette.font_token("font"))';
  const color = (token) => `.text_color(self.look.palette.${token})`;
  // Each piece writes its whole typography (F1987-73): its size, the body tracking, the line of the body line height at its size, its
  // weight or the regular weight, and the font token font where it names no font.
  const typed = (size, family, weight = '.font_weight(self.look.weight("weight-regular"))') => [`.text_size(${size})`,
    `.letter_spacing(${size} * declarations().unit("letter-spacing", "em"))`, `.line_height(self.look.line(${size}))`, weight, family];
  const caption = 'self.look.text("text-caption-at-base")';
  const small = 'self.look.text("text-small-at-base")';
  const src = 'declarations().length("notice-src-size")';
  const title = '.font_weight(FontWeight(declarations().number("notice-title-weight")))';
  const hand = {
    noticeHeading: ["NoticeHeading", "", [...line, ...typed('declarations().length("notice-title-size")', font, title), color("fg")]],
    noticeGroupName: ["NoticeGroupName", "", [...line, ...typed(caption, font, title), color("fg3")]],
    noticeEntryTitle: ["NoticeEntryTitle", "", [...typed(small, font, '.font_weight(self.look.weight("weight-strong"))'), color("fg")]],
    noticeEntryText: ["NoticeEntryText", "", [...typed(small, font), color("fg2"), '.mt(declarations().length("notice-meta-top"))']],
    noticeTime: ["NoticeTime", "", [...line, ...typed(src, mono), color("fg3")]],
    noticeSource: ["NoticeSource", "",
      [...line, ...typed(src, mono), color("fg2"), '.pr(self.look.step("u-3"))', '.pl(self.look.step("u-3"))', '.rounded(declarations().length("notice-radius-xs"))',
        ".bg(self.look.palette.bg4)"]],
    noticeFootText: ["NoticeFootText", "", [...typed(caption, font), color("muted")]],
    noticeEmptyText: ["NoticeEmptyText", "", [...line, ...typed(caption, font), color("muted")]],
    noticeQuietLabel: ["NoticeQuietLabel", "", [...line, ...typed(caption, font), color("fg2")]],
  };
  for (const [name, [type, render, calls]] of Object.entries(hand)) {
    // A block imports the traits of its methods as _ at its head (rustNamedUses), which the hand chain does not compare.
    const block = blockOf("packages/workbench-gpuikit/src/components_notice.rs", name).replace(/^use [\w:]+ as _;\n/gm, "");
    assert.equal(rustTokens(block), rustTokens(named(type, render, calls)), `${type} draws another chain`);
  }
});

test("the clear-all button of the foot is the generated part of the notice spec", async () => {
  const factories = await import("../../packages/workbench/components-notice.js");
  const el = factories.noticeClearAllButtonElement(fakeDocument(), { name: "core.notices.clear-all", text: "모두 지우기" });
  assert.equal(String(el), '<button class="notice-center__clear-all" type="button" data-expose="core.notices.clear-all">모두 지우기</button>');
  assert.equal(read("packages/workbench/app.css").includes(".notice-center__foot button"), false);
});

test("the group clear button is the generated part of the notice spec", async () => {
  const factories = await import("../../packages/workbench/components-notice.js");
  const el = factories.noticeClearButtonElement(fakeDocument(), { name: "core.notices.clear", text: "지우기" });
  assert.equal(String(el), '<button class="notice-center__clear" type="button" data-expose="core.notices.clear">지우기</button>');
  assert.equal(read("packages/workbench/app.css").includes(".notice-center__label button"), false);
});

test("the notice pieces have no hand-written helper beside their generated blocks", () => {
  const go = read("packages/workbench-mygo/src/components_notice.go");
  const rust = read("packages/workbench-gpuikit/src/components_notice.rs");
  const left = [
    ...["noticeHeading", "noticeMutedLine", "noticeGroupText", "noticeBodyText", "noticeFootLine", "noticeTime", "noticeSourceChip", "noticeTitleText"]
      .filter((name) => go.includes(`func ${name}(c *ui.Context, s *Shell`)),
    ...["pub enum NoticeText", "pub struct NoticeTextLook", "pub fn notice_text_look(", "pub fn notice_text(", "pub fn notice_heading(",
      "pub fn notice_title_text(", "pub fn notice_chip("].filter((symbol) => rust.includes(symbol)),
  ];
  assert.deepEqual(left, []);
});

/** The status bar of the spec with a look that names steps of the scale (docs/spec/host-parity.md#the-scale). */
function scaleBar() {
  // The bars draw parts of the family, which the one row read here lacks; a look test reads the row alone (F1987-7.05).
  const { bars: _bars, ...bar } = JSON.parse(read("docs/spec/components/status.json")).components.find((component) => component.name === "statusBar");
  return { ...bar, look: { ...bar.look, height: { text: "small", space: "u-2" }, padX: "u-3", gap: "u-4",
    text: { font: "ui-mono-font", size: "size-small", line: "line-small", weight: "weight-strong", color: "fg3" } } };
}
const SCALE_CHIP_LOOK = { mono: true, size: "size-caption", line: "line-caption", weight: "weight-strong", wrap: "none", color: "fg2", fill: "bg4",
  padding: ["u-2"], radius: "r-3" };
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

test("a look that names steps of the scale draws them at the page from the custom properties of the root", () => {
  const [bar] = readSpec({ components: [scaleBar()] }, DECLARATION);
  const rules = writerOf("page", 1)(bar);
  for (const declaration of ["height:calc(var(--line-small) + var(--u-2) + var(--u-2))", "padding:0 var(--u-3)", "gap:var(--u-4)",
    "font-size:var(--size-small)", "line-height:var(--line-small)", "font-weight:var(--weight-strong)"]) {
    assert.ok(rules.includes(declaration), `${declaration} in ${rules}`);
  }
  const [chip] = readSpec({ components: [noticeLike(SCALE_CHIP_LOOK)] }, DECLARATION);
  const chipRules = writerOf("page", 1)(chip);
  for (const declaration of ["font-size:var(--size-caption)", "line-height:var(--line-caption)", "padding:var(--u-2)", "border-radius:var(--r-3)"]) {
    assert.ok(chipRules.includes(declaration), `${declaration} in ${chipRules}`);
  }
});

test("a look that names steps of the scale draws them in mygo and gpuikit from the steps of the shell and of the frame look", () => {
  const [bar] = readSpec({ components: [scaleBar()] }, DECLARATION);
  const [chip] = readSpec({ components: [noticeLike(SCALE_CHIP_LOOK)] }, DECLARATION);
  const go = `${writerOf("mygo")(bar)}\n${writerOf("mygo")(chip)}`;
  for (const call of ['.Padding(0, s.step("u-3"), 0, s.step("u-3"))', '.Gap(s.step("u-4"))', '.FontSize(s.step("size-caption"))',
    '.FixedLineHeight(s.step("line-caption"))', '.FontWeight(s.weight("weight-strong"))', 'pad := [4]float32{s.step("u-2"), s.step("u-2"), s.step("u-2"), s.step("u-2")}', '.Radius(s.step("r-3"))']) {
    assert.ok(go.includes(call), `${call} in mygo`);
  }
  const rust = `${writerOf("gpuikit")(bar)}\n${writerOf("gpuikit")(chip)}`;
  for (const call of ['.px(self.look.step("u-3"))', '.gap(self.look.step("u-4"))', '.text_size(self.look.step("size-caption"))',
    '.line_height(self.look.step("line-caption"))', '.font_weight(self.look.weight("weight-strong"))', '.rounded(self.look.step("r-3"))']) {
    assert.ok(rustTokens(rust).includes(rustTokens(call)), `${call} in gpuikit`);
  }
});

test("the spec reader takes a step only of the kind of its field and refuses a step that the scale does not have", () => {
  const read = (look) => readSpec({ components: [noticeLike(look)] }, DECLARATION);
  assert.equal(read(SCALE_CHIP_LOOK).length, 1);
  for (const [look, refusal] of [
    [{ ...SCALE_CHIP_LOOK, padding: ["size-small"] }, /the look padding size-small is no step u- of the scale/],
    [{ ...SCALE_CHIP_LOOK, radius: "u-2" }, /the look radius u-2 is no step r- of the scale/],
    [{ ...SCALE_CHIP_LOOK, size: "size-huge" }, /the look size size-huge is no step size- of the scale/],
    [{ ...SCALE_CHIP_LOOK, line: "line-height" }, /the look line line-height of a size of the scale is no step line- of the scale/],
    [{ ...SCALE_CHIP_LOOK, weight: "weight-bold" }, /the look weight weight-bold is no font weight/],
  ]) {
    assert.throws(() => read(look), refusal);
  }
  assert.throws(() => readSpec({ components: [{ ...scaleBar(), look: { ...scaleBar().look, height: { text: "small", space: "u-5" } } }] }, DECLARATION),
    /the look height u-5 is no step u- of the scale/);
});

test("a gpuikit row binds the declarations and the palette only when a call reads them, so clippy finds no unused variable", () => {
  const [bar] = readSpec({ components: [scaleBar()] }, DECLARATION);
  const rust = writerOf("gpuikit")(bar);
  assert.ok(!rust.includes("let d = declarations();"), "every length of the row is a step of the scale");
  assert.ok(rust.includes("let p = self.look.palette;"), "the row reads its background from the palette");
  const plain = { ...scaleBar(), look: { ...scaleBar().look, background: undefined, borderTop: undefined } };
  delete plain.look.background;
  delete plain.look.borderTop;
  const [bare] = readSpec({ components: [plain] }, DECLARATION);
  assert.ok(!writerOf("gpuikit")(bare).includes("let p = self.look.palette;"), "a row without a color reads no palette");
  const [metricBar] = readSpec({ components: [{ ...scaleBar(), look: { ...scaleBar().look, gap: "statusbar-gap" } }] }, DECLARATION);
  assert.ok(writerOf("gpuikit")(metricBar).includes('.gap(self.look.length("statusbar-gap"))'), "a chrome metric of the row reads its look");
});

// A color of a look is a theme color, a mix of two theme colors at a mix step, or a theme color at an alpha step
// (docs/spec/host-parity.md#the-scale): {"mix": "mix-k", "of": <token>, "with": <token>} and {"alpha": "alpha-k", "of": <token>}.
const MIX_COLOR = { mix: "mix-2", of: "fg", with: "bg" };
const ALPHA_COLOR = { alpha: "alpha-3", of: "focus" };
const mixedBar = () => ({ ...scaleBar(), look: { ...scaleBar().look, background: { mix: "mix-1", of: "fg", with: "bg2" } } });

test("a color of a mix step or an alpha step draws a color-mix of the theme colors at the page", () => {
  const [chip] = readSpec({ components: [noticeLike({ ...SCALE_CHIP_LOOK, color: MIX_COLOR, fill: ALPHA_COLOR })] }, DECLARATION);
  const rules = writerOf("page", 1)(chip);
  for (const declaration of ["color:color-mix(in srgb, var(--fg) var(--mix-2), var(--bg))",
    "background:color-mix(in srgb, var(--focus) var(--alpha-3), transparent)"]) {
    assert.ok(rules.includes(declaration), `${declaration} in ${rules}`);
  }
  const [bar] = readSpec({ components: [mixedBar()] }, DECLARATION);
  assert.ok(writerOf("page", 1)(bar).includes("background:color-mix(in srgb, var(--fg) var(--mix-1), var(--bg2))"));
});

test("a color of a mix step or an alpha step draws the same mix in mygo and gpuikit from the steps of the scale", () => {
  const [chip] = readSpec({ components: [noticeLike({ ...SCALE_CHIP_LOOK, color: MIX_COLOR, fill: ALPHA_COLOR })] }, DECLARATION);
  const [bar] = readSpec({ components: [mixedBar()] }, DECLARATION);
  const go = `${writerOf("mygo")(chip)}\n${writerOf("mygo")(bar)}`;
  for (const call of ['.TextColor(s.mix(s.palette.Fg, "mix-2", s.palette.Bg))', '.Background(s.alpha(s.palette.Focus, "alpha-3"))',
    '.Background(s.mix(s.palette.Fg, "mix-1", s.palette.Bg2))']) {
    assert.ok(go.includes(call), `${call} in mygo`);
  }
  const rust = `${writerOf("gpuikit")(chip)}\n${writerOf("gpuikit")(bar)}`;
  for (const call of ['.text_color(self.look.mix(self.look.palette.fg, "mix-2", self.look.palette.bg))',
    '.bg(self.look.alpha(self.look.palette.focus, "alpha-3"))', '.bg(self.look.mix(p.fg, "mix-1", p.bg2))']) {
    assert.ok(rustTokens(rust).includes(rustTokens(call)), `${call} in gpuikit`);
  }
});

test("the spec reader refuses a mix or an alpha of another step, of no theme color or with an unknown field", () => {
  const read = (color) => readSpec({ components: [noticeLike({ ...SCALE_CHIP_LOOK, color })] }, DECLARATION);
  assert.equal(read(MIX_COLOR).length, 1);
  assert.equal(read(ALPHA_COLOR).length, 1);
  for (const [color, refusal] of [
    [{ ...MIX_COLOR, mix: "alpha-3" }, /the look color mix alpha-3 is no step mix- of the scale/],
    [{ ...ALPHA_COLOR, alpha: "mix-5" }, /the look color alpha mix-5 is no step alpha- of the scale/],
    [{ ...MIX_COLOR, with: "black" }, /the look color with black is no theme token/],
    [{ ...ALPHA_COLOR, of: "ink" }, /the look color of ink is no theme token/],
    [{ ...ALPHA_COLOR, with: "bg" }, /the look color has the unknown field with/],
    [{ of: "fg" }, /the look color names no mix and no alpha/],
  ]) {
    assert.throws(() => read(color), refusal);
  }
});

// A length of a look may be a named ratio of a step, {"ratio": "ratio-<name>", "of": <step>}, so a part that the design sizes by a ratio
// of a text (an activity icon at 1.2 of the text) follows the step and the ratio that the scale declares (docs/spec/host-parity.md#the-scale).
const ICON_SIZE = { ratio: "ratio-activity-icon", of: "size-base" };
const RATIO_GAP = { ratio: "ratio-activity-gap", of: "u-8" };

test("a length of a named ratio of a step draws the step times the ratio at the page, in mygo and in gpuikit", () => {
  const [chip] = readSpec({ components: [noticeLike({ ...SCALE_CHIP_LOOK, size: ICON_SIZE, line: undefined })] }, DECLARATION);
  const [bar] = readSpec({ components: [{ ...scaleBar(), look: { ...scaleBar().look, gap: RATIO_GAP } }] }, DECLARATION);
  const page = `${writerOf("page", 1)(chip)}\n${writerOf("page", 1)(bar)}`;
  for (const declaration of ["font-size:calc(var(--size-base) * var(--ratio-activity-icon))", "gap:calc(var(--u-8) * var(--ratio-activity-gap))"]) {
    assert.ok(page.includes(declaration), `${declaration} in ${page}`);
  }
  const go = `${writerOf("mygo")(chip)}\n${writerOf("mygo")(bar)}`;
  for (const call of ['.FontSize(s.step("size-base") * s.step("ratio-activity-icon"))', '.Gap(s.step("u-8") * s.step("ratio-activity-gap"))']) {
    assert.ok(go.includes(call), `${call} in mygo`);
  }
  const rust = `${writerOf("gpuikit")(chip)}\n${writerOf("gpuikit")(bar)}`;
  for (const call of ['.text_size(self.look.step("size-base") * self.look.ratio("ratio-activity-icon"))',
    '.gap(self.look.step("u-8") * self.look.ratio("ratio-activity-gap"))']) {
    assert.ok(rustTokens(rust).includes(rustTokens(call)), `${call} in gpuikit`);
  }
});

test("the spec reader refuses a ratio that the scale does not declare and a ratio of a step of another kind", () => {
  const read = (size) => readSpec({ components: [noticeLike({ ...SCALE_CHIP_LOOK, size, line: undefined })] }, DECLARATION);
  assert.equal(read(ICON_SIZE).length, 1);
  for (const [size, refusal] of [
    [{ ...ICON_SIZE, ratio: "ratio-huge" }, /the look size ratio ratio-huge is no ratio of the scale/],
    [{ ...ICON_SIZE, ratio: "u-2" }, /the look size ratio u-2 is no ratio of the scale/],
    [{ ...ICON_SIZE, of: "u-2" }, /the look size u-2 is no step size- of the scale/],
    [{ ...ICON_SIZE, times: 2 }, /the look size has the unknown field times/],
  ]) {
    assert.throws(() => read(size), refusal);
  }
});

// The gpuikit writer writes Rust in the form of rustfmt, so make check-rust-format passes on every generated block: a signature that
// fits in the line stays on one line, as rustfmt joins it (F1987). The test formats each written component with the rustfmt of the
// toolchain of rust-toolchain.toml and wants no change.
function rustfmtCommand() {
  const channel = /channel = "([^"]+)"/.exec(read("rust-toolchain.toml"))[1];
  for (const [command, prefix] of [["rustfmt", []], [join(process.env.HOME ?? "", ".cargo", "bin", "rustup"), ["run", channel, "rustfmt"]]]) {
    const probe = spawnSync(command, [...prefix, "--version"], { cwd: REPOSITORY, encoding: "utf8" });
    if (probe.status === 0) return [command, prefix];
  }
  throw new Error(`no rustfmt of the toolchain ${channel}: install it with rustup component add rustfmt`);
}

test("every gpuikit component that the writer writes is in the form of rustfmt, a row without a size among them", (t) => {
  const [command, prefix] = rustfmtCommand();
  const holder = mkdtempSync(join(tmpdir(), "soksak-rustfmt-"));
  t.after(() => rmSync(holder, { recursive: true, force: true }));
  const bar = scaleBar();
  const { borderTop, ...plainLook } = bar.look;
  const unsized = { ...bar, name: "plainBar", params: bar.params.filter((param) => !["size", "length"].includes(param.kind)), look: plainLook };
  // Grids of every track kind, among them a track of a long metric name that rustfmt breaks over lines (F1987-14.17).
  const grids = [{ columns: ["set-label-w", "fr", "auto", "w-picker"] }, { columns: [{ fill: "theme-swatch-min-w" }], gap: "u-2" },
    { columns: ["fr"], rows: [{ shrink: "head-h" }, "fr", { shrink: "theme-swatch-min-w" }, "auto"] }, { columns: [{ shrink: "set-label-w" }] }]
    .map((look, at) => ({ ...bareRow(look), name: `sampleGrid${at}` }));
  const components = [...gpuikitSpec(), ...readSpec({ components: [bar, unsized, noticeLike(SCALE_CHIP_LOOK), ...grids] }, DECLARATION)];
  const changed = [];
  for (const component of components) {
    const file = join(holder, `${component.name}.rs`);
    writeFileSync(file, `${writerOf("gpuikit")(component)}\n`);
    const done = spawnSync(command, [...prefix, "--edition", "2024", "--check", file], { cwd: REPOSITORY, encoding: "utf8" });
    if (done.status !== 0) changed.push(`${component.name}:\n${done.stdout}${done.stderr}`);
  }
  assert.deepEqual(changed, []);
});

/** A row of no element name and no role, as the tools group of the title bar: its look is the center, the gap and no growth. */
function bareRow(look = { align: "center", gap: "tabs-gap", fixed: true }) {
  return { name: "sampleTools", family: "menu", summary: "a sample group of tools", element: null, role: null,
    params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" }, look, states: [], behaviors: [],
    targets: { page: { class: "sample-tools" } } };
}

test("a row may have no element name and then has no role but a labelled group, and a row of an element name is a group", () => {
  const [row] = readSpec({ components: [bareRow()] }, DECLARATION);
  assert.equal(row.element, null);
  assert.equal(writerOf("page", 1)(row), ".sample-tools{display:flex;align-items:center;gap:var(--tabs-gap);flex:0 0 auto}");
  // A row of no element name is a group only with a label (F1987-8.21).
  assert.throws(() => readSpec({ components: [{ ...bareRow(), role: "group" }] }, DECLARATION), /a group row of no element name needs a label/);
  const [bar] = JSON.parse(read("docs/spec/components/status.json")).components;
  assert.throws(() => readSpec({ components: [{ ...bar, role: null }] }, DECLARATION), /a row of an element needs the role group/);
});

/** A row of no element name that is a group named by its label and a query container of its width, as the box of a section (F1987-7.35). */
const labelledBox = () => ({ ...bareRow({ direction: "column", border: { sides: ["top", "right", "bottom", "left"], color: "rule" }, radius: "set-box-r",
  background: "card", container: true }), role: "group", params: [{ name: "label", kind: "text" }, { name: "children", kind: "children" }],
parts: { kind: "row", children: "children", label: "label" } });

test("a row of a label is a group of that name in each writer, and a row of container is a query container on the page", () => {
  const [box] = readSpec({ components: [labelledBox()] }, DECLARATION);
  assert.match(writerOf("page", 1)(box), /container-type:inline-size/);
  const page = writerOf("page")(box);
  assert.match(page, /export function sampleToolsApply\(root, \{ label = "" \} = \{\}\)/);
  assert.match(page, /if \(label !== ""\) \{\n {4}root\.setAttribute\("role", "group"\);\n {4}root\.setAttribute\("aria-label", label\);/);
  assert.match(writerOf("mygo")(box), /func \(s \*Shell\) sampleTools\(c \*ui\.Context, label string, children func\(\)\) \{/);
  assert.match(writerOf("mygo")(box), /\.Radius\(s\.metrics\.setBoxR\)\.Role\(ui\.RoleGroup\)\.Label\(label\)\.Children\(children\)/);
  const rust = rustTokens(writerOf("gpuikit")(box));
  assert.match(rust, /crate::components::accessible\(div\(\)\.id\(id\),"group",self\.label\.clone\(\)\)/);
  // A key tells two rows of one label apart (F1987-7.39).
  assert.match(rust, /pubfnkeyed\(mutself,key:implInto<SharedString>\)->Self\{self\.key=Some\(key\.into\(\)\);self\}/);
  assert.match(rust, /letid=ElementId::Name\(self\.key\.unwrap_or_else\(\|\|self\.label\.clone\(\)\)\);/);
  assert.match(rust, /\.rounded\(self\.look\.length\("set-box-r"\)\)\.children\(self\.children\)\}\}/);
  assert.throws(() => readSpec({ components: [{ ...labelledBox(), role: null }] }, DECLARATION), /a row of a label needs the role group or list/);
  assert.throws(() => readSpec({ components: [{ ...labelledBox(), look: { container: false } }] }, DECLARATION), /the look container is not true/);
});

test("controlsBox clips its children at the rounded edge in every generated target", () => {
  const box = repositorySpec().find((component) => component.name === "controlsBox");
  assert.equal(box.look.clip, true);
  assert.match(writerOf("page", 1)(box), /overflow:hidden/);
  assert.match(writerOf("mygo")(box), /\.Clip\(\)/);
  assert.match(rustTokens(writerOf("gpuikit")(box)), /\.overflow_hidden\(\)/);
});

test("settingsPluginOperation and settingsSetRowsCard are complete generated components on every host", () => {
  const operation = repositorySpec().find((component) => component.name === "settingsPluginOperation");
  const operationCss = writerOf("page", 1)(operation);
  assert.match(operationCss, /font-size:var\(--set-text-help\)/);
  assert.match(operationCss, /overflow-wrap:anywhere/);
  assert.match(operationCss, /color:var\(--muted\)/);
  assert.match(writerOf("page")(operation), /textContent = text/);
  // The text writes its line, weight and tracking after its size, its whole typography (F1987-73).
  assert.match(writerOf("mygo")(operation), /FontSize\(s\.metrics\.setTextHelp\)\.FixedLineHeight\(lineBox\(s\.metrics\.setTextHelp, s\.metrics\.lineHeight\)\)\.FontWeight\(s\.weight\("weight-regular"\)\)\.LetterSpacing\(s\.metrics\.setTextHelp \* float32\(s\.options\.Declared\.ChromeNumber\("letter-spacing", "em"\)\)\)\.TextColor\(s\.palette\.Muted\)/);
  assert.match(rustTokens(writerOf("gpuikit")(operation)), new RegExp([
    '.text_size(declarations().length("set-text-help"))', '.letter_spacing(declarations().length("set-text-help")*declarations().unit("letter-spacing","em"))',
    '.line_height(self.look.line(declarations().length("set-text-help")))', '.font_weight(self.look.weight("weight-regular"))',
    ".text_color(self.look.palette.muted)",
  ].join("").replace(/[.*()&]/g, "\\$&")));
  // A settings text that names no family draws the ui-font of the settings tab, the text font of its family (F1987-73.03).
  assert.ok(rustTokens(writerOf("gpuikit")(operation)).includes('div().stack_font(&FontStack::declared(declarations().token("ui-font")))'));
  assert.doesNotMatch(rustTokens(writerOf("gpuikit")(operation)), /font_token\("font"\)/);

  const rowsCard = repositorySpec().find((component) => component.name === "settingsSetRowsCard");
  const rowsCss = writerOf("page", 1)(rowsCard);
  assert.match(rowsCss, /overflow:hidden/);
  assert.match(rowsCss, /border-radius:var\(--r-sm-ratio\)/);
  assert.match(rowsCss, /border-top:var\(--bw\) solid var\(--rule\)/);
  assert.match(writerOf("mygo")(rowsCard), /\.Background\(s\.palette\.Card\).*\.Clip\(\).*\.Dividers\(s\.palette\.BorderWidth, s\.palette\.Rule\)/);
  assert.match(rustTokens(writerOf("gpuikit")(rowsCard)), /\.overflow_hidden\(\).*\.border_color\(p\.rail\).*\.rounded\(self\.look\.length\("r-sm-ratio"\)\)/);
});

/** A column of no element name that is a list named by its label, clipped to its corner, with a rule line between two items (F1987-8.83). */
const labelledList = () => ({ ...labelledBox(), role: "list", look: { direction: "column", width: "fill", border: { sides: ["top", "right", "bottom", "left"], color: "rule" },
  radius: "set-status-r", clip: true, between: "rule" } });

test("a row of the role list is a list of its label, and a row of clip and between clips its items and draws a line between two", () => {
  const [list] = readSpec({ components: [labelledList()] }, DECLARATION);
  const rules = writerOf("page", 1)(list);
  assert.match(rules, /^\.sample-tools\{display:flex;flex-direction:column;[^}]*overflow:hidden[^}]*\}$/m);
  assert.match(rules, /^\.sample-tools>\*\+\*\{border-top:var\(--bw\) solid var\(--rule\)\}$/m);
  assert.match(writerOf("page")(list), /if \(label !== ""\) \{\n {4}root\.setAttribute\("role", "list"\);\n {4}root\.setAttribute\("aria-label", label\);/);
  const go = writerOf("mygo")(list);
  assert.match(go, /\.Clip\(\)/);
  assert.match(go, /\.Gap\(s\.palette\.BorderWidth\)\.Dividers\(s\.palette\.BorderWidth, s\.palette\.Rule\)/);
  assert.match(go, /\.Role\(ui\.RoleList\)\.Label\(label\)\.Children\(children\)/);
  const rust = rustTokens(writerOf("gpuikit")(list));
  assert.match(rust, /crate::components::accessible\(div\(\)\.id\(id\),"list",self\.label\.clone\(\)\)/);
  assert.match(rust, /\.overflow_hidden\(\)/);
  // gpuikit draws the line on the top of each item after the first, in a cell around it, as mygo draws it in the gap between two.
  assert.match(rust, /\.gap\(p\.bw\)|\.when\(at>0,\|cell\|cell\.border_t\(p\.bw\)\.border_color\(p\.rule\)\)/);
  assert.throws(() => readSpec({ components: [{ ...labelledList(), role: null }] }, DECLARATION), /a row of a label needs the role group or list/);
  assert.throws(() => readSpec({ components: [{ ...labelledList(), look: { ...labelledList().look, clip: 1 } }] }, DECLARATION), /the look clip is not true/);
  assert.throws(() => readSpec({ components: [{ ...labelledList(), look: { ...labelledList().look, gap: "u-2" } }] }, DECLARATION), /between .* no gap/);
  assert.throws(() => readSpec({ components: [{ ...labelledList(), look: { between: "rule" } }] }, DECLARATION), /the look between is a line of a column/);
  assert.throws(() => readSpec({ components: [{ ...labelledList(), parts: { kind: "row", children: "children" } }] }, DECLARATION), /a list needs a label/);
});

test("an icon child turns while a flag state is set, and a slot child leads with a text that hides while a flag state is set", () => {
  const spec = repositorySpec().find((component) => component.name === "settingsFold");
  const [fold] = readSpec({ components: [spec] }, DECLARATION);
  const rules = writerOf("page", 1)(fold);
  assert.match(rules, /^button\.set-fold > svg\{width:var\(--set-menu-icon\);height:var\(--set-menu-icon\);flex:none;color:var\(--muted\);transition:transform var\(--set-toggle-transition\)\}$/m);
  assert.match(rules, /^button\.set-fold\[aria-expanded="true"\] > svg\{transform:rotate\(90deg\)\}$/m);
  assert.match(rules, /^\.set-fold__end\{display:flex;align-items:center;margin-inline-start:auto;flex:none;gap:var\(--u-4\)\}$/m);
  assert.match(rules, /^\.set-fold__summary:empty\{display:none\}$/m);
  assert.match(rules, /^button\.set-fold\[aria-expanded="true"\] \.set-fold__summary\{display:none\}$/m);
  assert.match(writerOf("page")(fold), /endEl\.append\(summaryEl, \.\.\.end\);/);
  const go = writerOf("mygo")(fold);
  assert.match(go, /\n\t\tchevronIcon := ui\.Icon\(c, s\.declaredIcon\(chevron, "icon"\)\)[^\n]*\.TextColor\(s\.palette\.Muted\)\n\t\tif expanded \{\n\t\t\tchevronIcon\.Rotate\(90\)\n\t\t\}/);
  assert.match(go, /ui\.Row\(c\)\.Margin\(0, 0, 0, ui\.Auto\)\.Shrink\(0\)\.AlignItems\(ui\.Center\)\.Gap\(s\.step\("u-4"\)\)\.Children\(func\(\) \{\n\t\t\tif !expanded && summary != "" \{/);
  const rust = rustTokens(writerOf("gpuikit")(fold));
  assert.match(rust, /\.turned\(self\.expanded,90\.\)/);
  assert.match(rust, /\.when\(!self\.expanded&&!self\.summary\.is_empty\(\),\|row\|/);
  const turning = { ...spec, parts: { ...spec.parts, children: spec.parts.children.map((child) => (child.kind === "icon" ? { ...child, look: { ...child.look, turn: { state: "checked", angle: 90 } } } : child)) } };
  assert.throws(() => readSpec({ components: [turning] }, DECLARATION), /turn state checked is no state of a flag/);
  const leading = { ...spec, parts: { ...spec.parts, children: spec.parts.children.map((child) => (child.lead === undefined ? child : { ...child, lead: { ...child.lead, unless: "checked" } })) } };
  assert.throws(() => readSpec({ components: [leading] }, DECLARATION), /unless checked is no state of a flag/);
});

test("the hover of a button of children underlines its text children, and after is the space below the button", () => {
  const [link] = readSpec({ components: [repositorySpec().find((component) => component.name === "settingsBackLink")] }, DECLARATION);
  assert.match(writerOf("page", 1)(link), /button\.set-back\{[^}]*margin:0 0 var\(--set-back-space\)/);
  assert.match(writerOf("page", 1)(link), /button\.set-back:hover\{text-decoration:underline\}/);
  const go = writerOf("mygo")(link);
  assert.match(go, /\.Margin\(0, 0, s\.metrics\.setBackSpace, 0\)/);
  assert.match(go, /labelText := ui\.Text\(c, label\)[^\n]*\n\t\tif hovered \{\n\t\t\tlabelText\.Underline\(\)\n\t\t\}/);
  const rust = rustTokens(writerOf("gpuikit")(link));
  assert.match(rust, /\.mb\(declarations\(\)\.length\("set-back-space"\)\)\.hover\(move\|style\|style\.underline\(\)\)/);
  const { components } = JSON.parse(read("docs/spec/components/settings.json"));
  const pressed = { ...components.find((component) => component.name === "settingsBackLink"), states: [{ state: "hover", look: { weight: 600 } }] };
  assert.throws(() => readSpec({ components: [pressed] }, DECLARATION), /the state hover of a button of children draws only color, background, border, underline, dashed, opacity and cursor/);
});

test("a column of scroll scrolls its items in the height of its container, and a row may be as wide as a chrome metric", () => {
  const [menu] = readSpec({ components: [repositorySpec().find((component) => component.name === "settingsMenu")] }, DECLARATION);
  assert.match(writerOf("page", 1)(menu), /width:var\(--set-menu-w\);[^}]*height:var\(--fill\);min-height:0;overflow:auto\}/);
  assert.match(writerOf("mygo")(menu), /ui\.Scroll\(c\)\.Shrink\(0\)\.FillHeight\(\)[^\n]*\.Width\(s\.metrics\.setMenuW\)/);
  const rust = rustTokens(writerOf("gpuikit")(menu));
  assert.match(rust, /div\(\)\.id\("settingsMenu"\)\.flex\(\)\.flex_col\(\)\.flex_none\(\)\.h_full\(\)\.overflow_y_scroll\(\)/);
  assert.match(rust, /\.w\(self\.look\.length\("set-menu-w"\)\)/);
  assert.throws(() => readSpec({ components: [{ ...bareRow({ scroll: true }) }] }, DECLARATION), /the look scroll is true on a column only/);
});

// A column that scrolls and grows starts from the height of its content, flex:1 1 auto, so in a holder of no definite height, the card
// of the debug view that is at most set-card-max-h high, it is as high as its items up to the room and scrolls the rest; from the basis 0
// of a row of grow it took no room there, and the debug pane drew nothing that a press could find (F1987-66.17).
test("a column of scroll and grow grows from the height of its content in every host", () => {
  const pane = { ...bareRow({ direction: "column", grow: true, scroll: true, padding: ["u-8"] }),
    params: [{ name: "children", kind: "children" }, { name: "position", kind: "scroll" }] };
  const [scrolled] = readSpec({ components: [pane] }, DECLARATION);
  const css = writerOf("page", 1)(scrolled);
  assert.match(css, /\.sample-tools\{[^}]*flex:1 1 auto;min-width:0;min-height:0;[^}]*overflow:auto\}/);
  assert.doesNotMatch(css, /flex:1 1 0/);
  const go = writerOf("mygo")(scrolled);
  assert.match(go, /ui\.Scroll\(c\)\.TrackScroll\(position\)\.Grow\(1\)\.Shrink\(1\)\.MinWidth\(0\)\.MinHeight\(0\)\.Padding\(/);
  assert.doesNotMatch(go, /Basis\(0\)/);
  const rust = rustTokens(writerOf("gpuikit")(scrolled));
  assert.match(rust, /div\(\)\.relative\(\)\.flex_auto\(\)\.min_w_0\(\)\.min_h_0\(\)\.child\(div\(\)\.id\("sampleTools"\)/);
  const [plain] = readSpec({ components: [{ ...bareRow({ direction: "column", grow: true, scroll: true }) }] }, DECLARATION);
  assert.match(rustTokens(writerOf("gpuikit")(plain)), /\.flex_auto\(\)\.min_w_0\(\)\.min_h_0\(\)/);
  assert.match(writerOf("mygo")(plain), /ui\.Scroll\(c\)\.Grow\(1\)\.Shrink\(1\)\.MinWidth\(0\)\.MinHeight\(0\)/);
});

test("a row of grow takes the room of its container, and a column of scroll keeps its position in a scroll parameter", () => {
  const [main] = readSpec({ components: [bareRow({ direction: "column", grow: true, fillHeight: true })] }, DECLARATION);
  assert.match(writerOf("page", 1)(main), /\.sample-tools\{display:flex;flex-direction:column;flex:1 1 0;min-width:0;min-height:0;height:var\(--fill\)\}/);
  assert.match(writerOf("mygo")(main), /ui\.Column\(c\)\.Grow\(1\)\.Basis\(0\)\.MinWidth\(0\)\.MinHeight\(0\)\.FillHeight\(\)\.Children\(children\)/);
  assert.match(rustTokens(writerOf("gpuikit")(main)),
    /div\(\)\.flex\(\)\.flex_col\(\)\.flex_grow\(1\.\)\.flex_basis\(gpui_kit::px\(0\.\)\)\.min_w_0\(\)\.min_h_0\(\)\.h_full\(\)/);
  const pane = { ...bareRow({ direction: "column", grow: true, scroll: true, padding: ["u-8"] }),
    params: [{ name: "children", kind: "children" }, { name: "position", kind: "scroll" }] };
  const [scrolled] = readSpec({ components: [pane] }, DECLARATION);
  const go = writerOf("mygo")(scrolled);
  assert.match(go, /func \(s \*Shell\) sampleTools\(c \*ui\.Context, children func\(\), position \*ui\.ScrollState\) \{/);
  // A scroll column grows from its content, Grow(1).Shrink(1) with no basis 0 (F1987-66.17, docs/spec/host-parity.md).
  assert.match(go, /ui\.Scroll\(c\)\.TrackScroll\(position\)\.Grow\(1\)\.Shrink\(1\)\.MinWidth\(0\)/);
  const rust = rustTokens(writerOf("gpuikit")(scrolled));
  assert.match(rust, /position:gpui_kit::ScrollHandle,/);
  // gpuikit scrolls the items in a div inside the box of the row and draws the bar of gpui_base over them, as the pane of the tab did.
  assert.match(rust, /div\(\)\.relative\(\)\.flex_auto\(\)\.min_w_0\(\)\.min_h_0\(\)\.child\(div\(\)\.id\("sampleTools"\)\.size_full\(\)\.overflow_y_scroll\(\)\.track_scroll\(&self\.position\)\.flex\(\)\.flex_col\(\)/);
  assert.match(rust, /\.child\(gpui_kit::base::Scrollbar::vertical\(&self\.position\)\)/);
  assert.throws(() => readSpec({ components: [{ ...pane, look: { direction: "column" } }] }, DECLARATION), /a scroll parameter needs the look scroll/);
  assert.throws(() => readSpec({ components: [bareRow({ grow: 1 })] }, DECLARATION), /the look grow is not true/);
});

test("a row of wrap lays its items on lines that wrap, at least as high as its minHeight", () => {
  const [lab] = readSpec({ components: [bareRow({ align: "center", gap: "set-plugin-lab-gap", wrap: true, minHeight: "set-plugin-lab-min-h" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(lab), /\.sample-tools\{display:flex;align-items:center;gap:var\(--set-plugin-lab-gap\);flex-wrap:wrap;min-height:var\(--set-plugin-lab-min-h\)\}/);
  // mygo stretches the lines of a wrapping row to its height, as WebKit does (align-content: normal), so its items stand in the middle.
  assert.match(writerOf("mygo")(lab), /ui\.Row\(c\)\.MinHeight\(s\.metrics\.setPluginLabMinH\)\.Wrap\(\)\.AlignContent\(ui\.Stretch\)\.AlignItems\(ui\.Center\)\.Gap\(s\.metrics\.setPluginLabGap\)/);
  assert.match(rustTokens(writerOf("gpuikit")(lab)), /div\(\)\.flex\(\)\.items_center\(\)\.flex_wrap\(\)\.min_h\(self\.look\.length\("set-plugin-lab-min-h"\)\)\.gap\(self\.look\.length\("set-plugin-lab-gap"\)\)/);
  assert.throws(() => readSpec({ components: [bareRow({ wrap: true, direction: "column" })] }, DECLARATION), /the look wrap is true on a row only/);
  assert.throws(() => readSpec({ components: [bareRow({ minHeight: "u-9x" })] }, DECLARATION), /minHeight/);
});

test("a slot child holds a children parameter at the end, and a selected button draws its weight and no hover", () => {
  const [item] = readSpec({ components: [repositorySpec().find((component) => component.name === "settingsMenuItem")] }, DECLARATION);
  assert.match(writerOf("page")(item), /endEl\.append\(\.\.\.end\);/);
  const page = writerOf("page", 1)(item);
  assert.match(page, /\.set-menu-item__end\{display:flex;align-items:center;margin-inline-start:auto\}/);
  assert.match(page, /button\.set-menu-item\[data-on="true"\]\{color:var\(--fg\);font-weight:var\(--weight-strong\);background:var\(--acc-soft\)\}/);
  assert.match(page, /button\.set-menu-item:hover:not\(\[data-on="true"\]\)\{/);
  const go = writerOf("mygo")(item);
  assert.match(go, /selected bool, end func\(\)\) ui\.Element \{/);
  assert.match(go, /hovered := button\.Hovered\(\) && !selected/);
  assert.match(go, /ui\.Text\(c, label\)[^\n]*\.FontWeight\(weight\)/);
  assert.match(go, /ui\.Row\(c\)\.Margin\(0, 0, 0, ui\.Auto\)\.AlignItems\(ui\.Center\)\.Children\(end\)/);
  const rust = rustTokens(writerOf("gpuikit")(item));
  assert.match(rust, /\.group\("settingsMenuItem"\)/);
  assert.match(rust, /leticon_hover=\(!self\.selected\)\.then_some\(fg\);/);
  // The block writes the hover color of the icon, as the Icon of components.rs draws no color of its own (F1987-70.10).
  assert.match(rust, /\.when_some\(icon_hover,\|icon,hover\|\{icon\.group_hover\("settingsMenuItem",move\|style\|style\.text_color\(hover\)\)\}\)/);
  assert.match(rust, /\.when\(!self\.selected,\|button\|\{?button\.hover\(/);
  assert.match(rust, /\.child\(div\(\)\.ml_auto\(\)\.flex\(\)\.items_center\(\)\.children\(self\.end\)\)/);
  const { components } = JSON.parse(read("docs/spec/components/settings.json"));
  const early = { ...components.find((component) => component.name === "settingsMenuItem") };
  early.parts = { ...early.parts, children: [early.parts.children[2], ...early.parts.children.slice(0, 2)] };
  assert.throws(() => readSpec({ components: [early] }, DECLARATION), /the slot child is the last child/);
});

test("the mygo writer draws a row of no element name as a ui.Row of the context, with no role and no label", () => {
  const [row] = readSpec({ components: [bareRow({ align: "center", gap: "tabs-gap" })] }, DECLARATION);
  assert.deepEqual(goStatements(writerOf("mygo")(row)), goStatements(`func (s *Shell) sampleTools(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.metrics.tabsGap).Children(children)
}`));
});

// A row whose render reads nothing of its look keeps no look, as rustc warns of a field that is never read; its new still takes the look.
test("the gpuikit writer draws a row of no element name as a div of its look, with no binder, no name and no Bound", () => {
  const [row] = readSpec({ components: [bareRow({ align: "center", gap: "tabs-gap" })] }, DECLARATION);
  // A row reads its chrome lengths through its look, so it keeps the look at the frame factor 1.
  assert.equal(rustTokens(writerOf("gpuikit")(row)), rustTokens(`#[derive(IntoElement)]
pub struct SampleTools {
    look: FrameLook,
    children: Vec<gpui_kit::AnyElement>,
}

impl SampleTools {
    pub fn new(look: FrameLook) -> Self {
        Self {
            look: look.unframed(),
            children: Vec::new(),
        }
    }

    pub fn part(mut self, part: impl IntoElement) -> Self {
        self.children.push(part.into_any_element());
        self
    }

    /// children adds the elements of children as the children of the component, in order, as its ParentElement does.
    pub fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self {
        ParentElement::extend(&mut self, children.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// child adds child as the next child of the component, as its ParentElement does.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        ParentElement::extend(&mut self, [child.into_any_element()]);
        self
    }
}


impl ParentElement for SampleTools {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SampleTools {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(self.look.length("tabs-gap"))
            .children(self.children)
    }
}`));
});

// A fixed row neither grows nor shrinks: flex:0 0 auto on the page, and in mygo, whose rows shrink by 1 when nothing sets it, Shrink(0).
test("the mygo writer keeps a fixed row from shrinking, as flex:0 0 auto keeps it on the page", () => {
  const [row] = readSpec({ components: [bareRow()] }, DECLARATION);
  assert.deepEqual(goStatements(writerOf("mygo")(row)), goStatements(`func (s *Shell) sampleTools(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.metrics.tabsGap).Children(children)
}`));
});

// A row of the title bar follows the frame text factor (docs/spec/text-size.md): the page zooms it by --frame-text while the root
// has data-frame-text, and mygo and gpuikit read its lengths at the frame factor.
test("a row of the look frame zooms by the frame text factor on the page", () => {
  const [row] = readSpec({ components: [bareRow({ align: "center", gap: "tabs-gap", fixed: true, frame: true })] }, DECLARATION);
  assert.equal(writerOf("page", 1)(row), [".sample-tools{display:flex;align-items:center;gap:var(--tabs-gap);flex:0 0 auto}",
    ":root[data-frame-text] .sample-tools{zoom:var(--frame-text)}"].join("\n"));
  assert.throws(() => readSpec({ components: [bareRow({ gap: "tabs-gap", frame: false })] }, DECLARATION), /the look frame is not true/);
});

test("the mygo writer reads the lengths of a row of the look frame at the frame factor", () => {
  const [row] = readSpec({ components: [bareRow({ align: "center", gap: "tabs-gap", padX: "u-2", fixed: true, frame: true })] }, DECLARATION);
  assert.deepEqual(goStatements(writerOf("mygo")(row)), goStatements(`func (s *Shell) sampleTools(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Padding(0, s.frameLength(s.step("u-2")), 0, s.frameLength(s.step("u-2"))).AlignItems(ui.Center).Gap(s.frameLength(s.metrics.tabsGap)).Children(children)
}`));
});

test("the gpuikit writer reads the chrome metrics of a row of the look frame from the frame look", () => {
  const [row] = readSpec({ components: [bareRow({ align: "center", gap: "tabs-gap", padX: "u-2", fixed: true, frame: true })] }, DECLARATION);
  const rust = writerOf("gpuikit")(row);
  // The frame look gives a chrome metric and a step of the scale at its frame factor.
  assert.ok(rust.includes('.gap(self.look.length("tabs-gap"))'), rust);
  assert.ok(rust.includes('.px(self.look.step("u-2"))'), rust);
  assert.ok(!rust.includes("let d = declarations();"), "a row of the frame reads no declared length");
});

/** A text of no element name, as the head of a menu: it shows its text and records no element. */
const bareText = (look = { scale: "text-caption-at-base", color: "muted" }) => ({ ...noticeLike(look, { class: "sample-note" }), name: "sampleNote",
  element: null, params: [{ name: "text", kind: "text" }] });
// The whole typography that a text of the caption scale writes in mygo where its look names only the scale (F1987-73): the font token
// font, the line box of the body line height, the regular weight and the body tracking.
const CAPTION_TYPED = '.Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular"))'
  + '.LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em")))';

test("a text may have no element name, and the page factory then creates the text without data-expose", async () => {
  const [text] = readSpec({ components: [bareText()] }, DECLARATION);
  const { sampleNoteElement } = await import(`data:text/javascript,${encodeURIComponent(writerOf("page")(text))}`);
  assert.equal(String(sampleNoteElement(fakeDocument(), { text: "최근" })), '<span class="sample-note">최근</span>');
  assert.throws(() => readSpec({ components: [{ ...bareText(), role: "button" }] }, DECLARATION), /a text without an element has no role/);
});

test("the mygo writer draws a text of no element name as a ui.Text of the context", () => {
  const [text] = readSpec({ components: [bareText()] }, DECLARATION);
  assert.deepEqual(goStatements(writerOf("mygo")(text)), goStatements(`func (s *Shell) sampleNote(c *ui.Context, text string) {
	ui.Text(c, text)${CAPTION_TYPED}.TextColor(s.palette.Muted)
}`));
});

test("the gpuikit writer draws a text of no element name as a div of its look, with no binder, no name and no Bound", () => {
  const [text] = readSpec({ components: [bareText()] }, DECLARATION);
  // The text draws the font token font, whose stack_font is the trait StackFont of components.rs (F1987-73).
  assert.equal(rustTokens(writerOf("gpuikit")(text)), rustTokens(`use crate::components::StackFont as _;
#[derive(IntoElement)]
pub struct SampleNote {
    text: SharedString,
    look: FrameLook,
}

impl SampleNote {
    pub fn new(text: impl Into<SharedString>, look: FrameLook) -> Self {
        Self {
            text: text.into(),
            look: look.unframed(),
        }
    }
}

impl SampleNote {
    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .text_size(self.look.text("text-caption-at-base"))
            .letter_spacing(self.look.text("text-caption-at-base") * declarations().unit("letter-spacing", "em"))
            .line_height(self.look.line(self.look.text("text-caption-at-base")))
            .font_weight(self.look.weight("weight-regular"))
            .stack_font(&self.look.palette.font_token("font"))
            .text_color(self.look.palette.muted)
            .child(self.text)
    }
}

impl RenderOnce for SampleNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = self.text.clone();
        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)
    }
}`));
});

// chromeTools is the first part of the family menu in the spec: the group of tools at the end of the title bar, a row of no element
// name that follows the frame text factor (docs/spec/external-sidebars.md#window-tools).
test("the writers draw chromeTools with the rules and the chains of the hand-written tools group of the title bar", async () => {
  const tools = repositorySpec().find((component) => component.name === "chromeTools");
  assert.ok(tools !== undefined, "docs/spec/components/menu.json declares no chromeTools");
  // The rules of .chrome-bar__acts in app.css before F1987-4.7: its own rule and the zoom of the frame text, which it shared with
  // the brand, the project tabs and the space tabs. The gap is the step u-1, 2px as the chrome metric title-bar-tools-gap was.
  // The push of the project home is the hand rule body[data-screen=home] .chrome-bar__acts of home.css, a context holder of the spec now
  // (F1987-51.03).
  assert.equal(writerOf("page", 1)(tools), [".chrome-bar__acts{display:flex;align-items:center;gap:var(--u-1);flex:0 0 auto}",
    ":root[data-frame-text] .chrome-bar__acts{zoom:var(--frame-text)}", 'body[data-screen="home"] .chrome-bar__acts{margin-left:auto}'].join("\n"));
  const { chromeToolsApply } = await import(`data:text/javascript,${encodeURIComponent(writerOf("page")(tools))}`);
  const root = fakeDocument().createElement("div");
  assert.equal(String(chromeToolsApply(root)), '<div class="chrome-bar__acts"></div>');
  // The row of drawChrome in components_chrome.go before F1987-4.7, with the gap as the step u-1 at the frame factor and the tools
  // as the children.
  // mygo takes the flag of the project home that the shell passes and pushes the row while it is set (F1987-51.03).
  assert.deepEqual(goStatements(writerOf("mygo")(tools)), goStatements(`func (s *Shell) chromeTools(c *ui.Context, children func(), inbodyscreenhome bool) {
	row := ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.frameLength(s.step("u-1")))
	if inbodyscreenhome {
		row.Margin(0, 0, 0, ui.Auto)
	}
	row.Children(children)
}`));
  // The div of the tools in ChromeBar of components_chrome.rs before F1987-4.7.
  const rust = writerOf("gpuikit")(tools);
  assert.ok(rustTokens(rust).includes(rustTokens(`div()
            .flex()
            .items_center()
            .flex_none()
            .gap(self.look.step("u-1"))
            .when(self.inbodyscreenhome, |row| row.ml_auto())
            .children(self.children)`)), rust);
});

// A paragraph of no element name: the page draws it as p from its role, and mygo and gpuikit draw the text of the paragraph, which
// they record as no role whether it has a name or not, so a paragraph needs no name.
test("a text of no element name may be a paragraph, which the page and mygo draw with the role paragraph", async () => {
  const [paragraph] = readSpec({ components: [{ ...bareText(), role: "paragraph" }] }, DECLARATION);
  assert.equal(paragraph.role, "paragraph");
  const { sampleNoteElement } = await import(`data:text/javascript,${encodeURIComponent(writerOf("page")(paragraph))}`);
  assert.equal(String(sampleNoteElement(fakeDocument(), { text: "설명" })), '<p class="sample-note">설명</p>');
  assert.deepEqual(goStatements(writerOf("mygo")(paragraph)), goStatements(`func (s *Shell) sampleNote(c *ui.Context, text string) {
	ui.Text(c, text)${CAPTION_TYPED}.TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}`));
  // gpuikit records a role only through Bound, on the element of a name, so a paragraph of no element name keeps none there.
  const rust = writerOf("gpuikit")(paragraph);
  assert.ok(!rust.includes("Bound::new") && !rust.includes(".role("), rust);
});

// gpuikit records the role heading and its level only through Bound, on the element of a name; a heading of no element name would be a
// heading on the page and in mygo and none in gpuikit, so the reader refuses it.
test("a text of no element name is no heading, as gpuikit records a heading only on a named element", () => {
  assert.throws(() => readSpec({ components: [{ ...bareText(), role: "heading", level: 2 }] }, DECLARATION), /a heading needs an element name/);
});

// chromeBarAdd is the add button + of the tab strips and of the column of the projects (F1987-4.7). The hosts drew it by hand with
// three differences, which the design decides: the corner is bar-tab-radius of the design .ptab (5px) in place of r-2 of mygo and
// gpuikit, the font is the mono of the design .ptab in place of the UI font of mygo and gpuikit, and the page zooms it once, through the
// strips and the column that hold it. The hover fills bg4 as the ghost buttons of the design do (F1987-6.36). The heights are those of each place: space-tab-h beside the space tabs, project-chip-h beside the
// project tabs of a row, and project-tab-add-h at the width fill in the column.
const barAdd = () => repositorySpec().find((component) => component.name === "chromeBarAdd");

test("the writers draw chromeBarAdd with the corner and the font of the design and the height of each place", () => {
  const add = barAdd();
  assert.ok(add !== undefined, "docs/spec/components/menu.json declares no chromeBarAdd");
  const css = writerOf("page", 1)(add);
  for (const rule of ['button.bar-tab-add[data-place="space"]{height:var(--space-tab-h)}', 'button.bar-tab-add[data-place="project"]{height:var(--project-chip-h)}',
    'button.bar-tab-add[data-place="column"]{height:var(--project-tab-add-h);width:var(--fill)}',
    "button.bar-tab-add:hover{background:var(--bg4)}"]) {
    assert.ok(css.split("\n").includes(rule), `${rule} in ${css}`);
  }
  for (const part of ["font-family:var(--font-mono)", "font-size:var(--size-title)", "padding:0 var(--u-4)", "border-radius:var(--bar-tab-radius)", "color:var(--muted)"]) {
    assert.ok(css.split("\n")[0].includes(part), `${part} in ${css}`);
  }
  assert.ok(!css.includes("zoom"), css);
  const go = writerOf("mygo")(add);
  for (const part of ['.Radius(s.frameLength(s.metrics.barTabRadius))', 'Font(s.fontStack("mono-system"))', '.Height(s.frameLength(s.metrics.spaceTabH))',
    '.Height(s.frameLength(s.metrics.projectChipH))', '.Height(s.frameLength(s.metrics.projectTabAddH)).FillWidth()', "background = s.palette.Bg4"]) {
    assert.ok(go.includes(part), `${part} in ${go}`);
  }
  const rust = rustTokens(writerOf("gpuikit")(add));
  for (const part of ['.rounded(self.look.length("bar-tab-radius"))', 'declarations().font_stack("mono-system")', '.h(self.look.length("space-tab-h"))',
    '.h(self.look.length("project-chip-h"))', '.h(self.look.length("project-tab-add-h")).w_full()']) {
    assert.ok(rust.includes(rustTokens(part)), `${part} in ${writerOf("gpuikit")(add)}`);
  }
});

test("the page draws every add button of the strips and of the column through chromeBarAdd", () => {
  // The module of the hand bar tabs, which held barAddButton, is gone with them (F1987-34.29); the strips and the column draw in bar-tabs.js.
  assert.ok(!read("packages/workbench/bar-tabs.js").includes("barAddButton"), "bar-tabs.js keeps the hand-written barAddButton");
  assert.equal(existsSync(join(REPOSITORY, "packages/workbench/components-bar.js")), false, "the hand-written components-bar.js remains");
  assert.ok(!read("packages/workbench/app.css").includes(".bar-tab--add"), "app.css keeps the rules of .bar-tab--add");
  assert.ok(read("packages/workbench/bar-tabs.js").includes("chromeBarAddElement(document, {"), "bar-tabs.js draws no add button through chromeBarAdd");
});

test("mygo draws every add button of the strips and of the column through chromeBarAdd", () => {
  const files = ["components_chrome.go", "components_spaces.go", "components_projects.go"].map((name) => read(`packages/workbench-mygo/src/${name}`));
  assert.ok(!files.some((text) => text.includes("drawBarAdd")), "mygo keeps the hand-written drawBarAdd");
  assert.ok(!files[2].includes("projectTabAddH)).Radius"), "the column of mygo keeps its hand-written add button");
  for (const place of ['"project")', '"space")', '"column")']) assert.ok(files.join("\n").includes(place), `no add button of mygo takes the place ${place}`);
});

test("gpuikit draws every add button of the strips through ChromeBarAdd and keeps no hand module of the project column", () => {
  const files = ["components_chrome.rs", "chrome.rs", "cards.rs"].map((name) => read(`packages/workbench-gpuikit/src/${name}`));
  assert.ok(!files[0].includes("pub struct BarAdd"), "gpuikit keeps the hand-written BarAdd");
  assert.equal(existsSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components_projects.rs")), false, "gpuikit keeps the hand-written project column module");
  for (const [at, place] of [[1, '"project"'], [2, '"space"']]) assert.ok(files[at].includes("ChromeBarAdd::new(") && files[at].includes(place), `gpuikit draws no add button of the place ${place}`);
});

// F2083: a generated press part of gpuikit holds the command that it runs as data, as MenuItem holds it, lists the control that it shows
// for the status walk of the settings tab, and makes its press from the command when it draws; a press that its caller gives stays.
test("every gpuikit press part holds its command, lists its controls and makes its press from the command at draw", () => {
  const missing = [];
  for (const component of gpuikitSpec()) {
    const rust = writerOf("gpuikit")(component);
    if (!rust.includes("    pub fn on_press(mut self, press: Press) -> Self {") || !component.behaviors.includes("press")) continue;
    for (const line of [
      "    commands: crate::settings_controls::Gestures,",
      "    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {",
      "    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {",
      "        control.command = self.commands.press().cloned();",
      "        if self.press.is_none() {",
    ]) {
      if (!rust.includes(line)) missing.push(`${component.name}: ${line.trim()}`);
    }
    if (!/fn (render|drawn)\(mut self, (window|_): &mut Window, (cx|_): &mut App\)/.test(rust)) missing.push(`${component.name}: render(mut self)`);
  }
  assert.deepEqual(missing, []);
});

test("StatusButton lists the control of its name and label with its command, disabled with neither a press nor a command", () => {
  const rust = writerOf("gpuikit")(repositorySpec().find((component) => component.name === "statusButton"));
  const controls = rust.slice(rust.indexOf("    pub fn controls("), rust.indexOf("\n    }\n", rust.indexOf("    pub fn controls(")) + 6);
  assert.equal(rustTokens(controls), rustTokens(`    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let mut control =
            crate::settings_controls::Control::new(self.name.clone(), self.label.clone());
        control.command = self.commands.press().cloned();
        control.disabled = self.press.is_none() && self.commands.press().is_none();
        vec![control]
    }`));
  assert.ok(rustTokens(rust).includes("ifself.press.is_none(){self.press=self.commands.press().and_then(|command|self.binder.press(command));}"));
});

// F2083: the status walk lists every named element of a settings page, so a named text part of gpuikit lists its control too: its element
// name and its text, with no command; an item of an optional element name and no name lists none.
test("every named gpuikit text part lists the control of its name and its text", () => {
  const missing = [];
  for (const component of gpuikitSpec()) {
    const rust = writerOf("gpuikit")(component);
    if (!rust.includes("gpui_kit::base::TestTextExt::test_text(self.drawn(")) continue;
    if (!rust.includes("    binder: Rc<Binder>,") && !rust.includes("    named: Option<(Rc<Binder>, SharedString)>,")) continue;
    if (!rust.includes("    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {")) missing.push(component.name);
  }
  assert.deepEqual(missing, []);
  const title = writerOf("gpuikit")(repositorySpec().find((component) => component.name === "settingsPageTitle"));
  const controls = title.slice(title.indexOf("    pub fn controls("), title.indexOf("\n    }\n", title.indexOf("    pub fn controls(")) + 6);
  assert.equal(rustTokens(controls), rustTokens(`    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {
        let control = crate::settings_controls::Control::new(self.name.clone(), self.text.clone());
        vec![control]
    }`));
});

// A part placed over its parent at an anchor of its box, with offsets of the scale or chrome metrics, means one placement on every host
// (F1987-14.00); the model is in the comment of PLACE_ANCHORS of the generator. A mygo row of no align stretches its items as the page
// does (F2183).
test("a row of place stands over its parent at its anchor and offsets, and a row of stage anchors its placed items, on every host", () => {
  const [corner] = readSpec({ components: [bareRow({ place: { anchor: "top-right", x: "toast-right", y: "u-2" } })] }, DECLARATION);
  assert.match(writerOf("page", 1)(corner), /^\.sample-tools\{display:flex;position:absolute;top:var\(--u-2\);right:var\(--toast-right\)\}$/m);
  assert.match(writerOf("mygo")(corner), /ui\.Row\(c\)\.AlignItems\(ui\.Stretch\)\.Absolute\(\)\.Top\(s\.step\("u-2"\)\)\.Right\(s\.metrics\.toastRight\)/);
  assert.match(rustTokens(writerOf("gpuikit")(corner)), /div\(\)\.flex\(\)\.absolute\(\)\.top\(self\.look\.step\("u-2"\)\)\.right\(self\.look\.length\("toast-right"\)\)/);
  // Over the window, the page places the part fixed; mygo and gpuikit place it over the window root that the caller draws it in.
  const [fixed] = readSpec({ components: [bareRow({ place: { anchor: "bottom-left", over: "window" } })] }, DECLARATION);
  assert.match(writerOf("page", 1)(fixed), /position:fixed;bottom:0;left:0/);
  assert.match(writerOf("mygo")(fixed), /\.Absolute\(\)\.Bottom\(0\)\.Left\(0\)/);
  assert.match(rustTokens(writerOf("gpuikit")(fixed)), /\.absolute\(\)\.bottom_0\(\)\.left_0\(\)/);
  const [fill] = readSpec({ components: [bareRow({ place: { anchor: "fill" } })] }, DECLARATION);
  assert.match(writerOf("page", 1)(fill), /position:absolute;inset:0/);
  assert.match(writerOf("mygo")(fill), /\.Absolute\(\)\.Top\(0\)\.Right\(0\)\.Bottom\(0\)\.Left\(0\)/);
  assert.match(rustTokens(writerOf("gpuikit")(fill)), /\.absolute\(\)\.inset_0\(\)/);
  // A middle anchor centers the part on its middle axis: by half its own size on the page and in mygo, in a full cell in gpuikit.
  const [middle] = readSpec({ components: [bareRow({ place: { anchor: "top", y: "u-2" } })] }, DECLARATION);
  assert.match(writerOf("page", 1)(middle), /position:absolute;top:var\(--u-2\);left:var\(--center\);transform:translateX\(calc\(0% - var\(--center\)\)\)/);
  assert.match(writerOf("mygo")(middle), /\.Absolute\(\)\.Top\(s\.step\("u-2"\)\)\.LeftPercent\(50\)\.TranslatePercent\(-50, 0\)/);
  assert.match(rustTokens(writerOf("gpuikit")(middle)),
    /letplaced=div\(\)\.flex\(\)\.children\(self\.children\);div\(\)\.absolute\(\)\.inset_0\(\)\.flex\(\)\.justify_center\(\)\.items_start\(\)\.pt\(self\.look\.step\("u-2"\)\)\.child\(placed\)/);
  const [stage] = readSpec({ components: [bareRow({ stage: true })] }, DECLARATION);
  assert.match(writerOf("page", 1)(stage), /^\.sample-tools\{display:flex;position:relative\}$/m);
  assert.doesNotMatch(writerOf("mygo")(stage), /Absolute|Relative/);
  assert.doesNotMatch(writerOf("gpuikit")(stage), /absolute|relative/);
  assert.throws(() => readSpec({ components: [bareRow({ place: { anchor: "middle" } })] }, DECLARATION), /the look place anchor middle is not/);
  assert.throws(() => readSpec({ components: [bareRow({ place: { anchor: "top", x: "u-2" } })] }, DECLARATION), /the look place anchor top takes no x/);
  assert.throws(() => readSpec({ components: [bareRow({ place: { anchor: "top-left", over: "card" } })] }, DECLARATION), /the look place over card/);
  assert.throws(() => readSpec({ components: [bareRow({ place: { anchor: "top-left", y: "u-9x" } })] }, DECLARATION), /y/);
  assert.throws(() => readSpec({ components: [bareRow({ stage: 1 })] }, DECLARATION), /the look stage is not true/);
  assert.throws(() => readSpec({ components: [bareRow({ stage: true, place: { anchor: "fill" } })] }, DECLARATION), /both place and stage/);
});

// The order of a placed part over its siblings and the window is a named level, one number of LAYERS on every host (F1987-14.02).
test("a row of level stands in its named level over its siblings and the window, on every host", () => {
  const [rail] = readSpec({ components: [bareRow({ place: { anchor: "fill" }, level: "rail" })] }, DECLARATION);
  assert.equal(generator.LAYERS.rail, 3);
  assert.deepEqual(Object.keys(generator.LAYERS), ["base", "raised", "grip", "rail", "divider", "drop", "popup", "focus", "toast", "notice", "modal"]);
  assert.match(writerOf("page", 1)(rail), /^\.sample-tools\{display:flex;position:absolute;inset:0;z-index:3\}$/m);
  assert.match(writerOf("mygo")(rail), /ui\.Row\(c\)\.AlignItems\(ui\.Stretch\)\.Absolute\(\)\.Top\(0\)\.Right\(0\)\.Bottom\(0\)\.Left\(0\)\.ZIndex\(3\)/);
  // GPUI has no z-index: a level inside the parent stays there in the order its holder gives (F1987-14.10).
  assert.match(rustTokens(writerOf("gpuikit")(rail)), /div\(\)\.flex\(\)\.absolute\(\)\.inset_0\(\)\.children\(self\.children\)/);
  const [modal] = readSpec({ components: [bareRow({ place: { anchor: "center", over: "window" }, level: "modal" })] }, DECLARATION);
  // The page centers by the chrome metric center, since a stylesheet holds no literal length (docs/spec/settings.md#layout-values).
  assert.match(writerOf("page", 1)(modal), /position:fixed;top:var\(--center\);left:var\(--center\);transform:translate\(calc\(0% - var\(--center\)\),calc\(0% - var\(--center\)\)\);z-index:200/);
  const [side] = readSpec({ components: [bareRow({ place: { anchor: "left" } })] }, DECLARATION);
  assert.match(writerOf("page", 1)(side), /position:absolute;top:var\(--center\);left:0;transform:translateY\(calc\(0% - var\(--center\)\)\)/);
  assert.match(writerOf("mygo")(modal), /\.TranslatePercent\(-50, -50\)\.ZIndex\(200\)/);
  assert.match(rustTokens(writerOf("gpuikit")(modal)),
    /letlayered=div\(\)\.absolute\(\)\.inset_0\(\)\.flex\(\)\.justify_center\(\)\.items_center\(\)\.child\(placed\);gpui_kit::deferred\(layered\)\.with_priority\(200\)/);
  const [base] = readSpec({ components: [bareRow({ stage: true, level: "base" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(base), /^\.sample-tools\{display:flex;position:relative;z-index:0\}$/m);
  assert.match(writerOf("mygo")(base), /\.ZIndex\(0\)/);
  assert.doesNotMatch(writerOf("gpuikit")(base), /deferred/);
  assert.throws(() => readSpec({ components: [bareRow({ place: { anchor: "fill" }, level: "top" })] }, DECLARATION), /the look level top is not one of base/);
  assert.throws(() => readSpec({ components: [bareRow({ level: "rail" })] }, DECLARATION), /the look level needs place or stage/);
});

// A grid track may be a chrome metric, a track of a least width that repeats as often as the room holds it, and a row track of a grid of
// one column (F1987-14.04).
test("a grid takes tracks of chrome metrics, a repeated track of a least width and row tracks, on every host", () => {
  const [label] = readSpec({ components: [bareRow({ columns: ["set-label-w", "fr"] })] }, DECLARATION);
  assert.match(writerOf("page", 1)(label), /^\.sample-tools\{display:grid;grid-template-columns:var\(--set-label-w\) minmax\(0,1fr\)\}$/m);
  assert.match(writerOf("mygo")(label), /ui\.Grid\(c\)\.ColumnTracks\(ui\.Fixed\(float32\(s\.options\.Declared\.ChromeNumber\("set-label-w", "px"\)\)\), ui\.Fr\(1\)\)/);
  // gpuikit lays a grid of the tracks of gpui-pre (fork integrate, GridTrack), each track as the page sizes it (F1987-14.17).
  assert.match(rustTokens(writerOf("gpuikit")(label)),
    /letzero=gpui_kit::TrackSize::Length\(gpui_kit::px\(0\.\)\.into\(\)\);letcols=\[gpui_kit::GridTrack::length\(self\.look\.length\("set-label-w"\)\),gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Fr\(1\.\)\)\];div\(\)\.grid\(\)\.grid_template_cols\(cols\)\.children\(self\.children\)/);
  const [swatches] = readSpec({ components: [bareRow({ columns: [{ fill: "theme-swatch-min-w" }], gap: "u-2" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(swatches), /display:grid;grid-template-columns:repeat\(auto-fill,minmax\(var\(--theme-swatch-min-w\),1fr\)\)/);
  assert.match(writerOf("mygo")(swatches), /\.ColumnTracks\(ui\.Fr\(1\)\.Min\(s\.metrics\.themeSwatchMinW\)\.AutoFill\(\)\)/);
  // gpuikit repeats a track of the least width and a share of the rest as often as the room holds it in AutoFillGrid: one rule, a track
  // list that repeats is an AutoFillGrid and a list of explicit tracks a grid of gpui-pre.
  const fillRust = rustTokens(writerOf("gpuikit")(swatches));
  assert.match(fillRust, /div\(\)\.flex\(\)\.child\(crate::components::AutoFillGrid::new\(self\.children,self\.look\.length\("theme-swatch-min-w"\),self\.look\.step\("u-2"\),?\)\)/);
  assert.doesNotMatch(fillRust, /grid_template_cols|flex_wrap/);
  const [frame] = readSpec({ components: [bareRow({ columns: ["fr"], rows: ["head-h", "fr", "foot-h"] })] }, DECLARATION);
  assert.match(writerOf("page", 1)(frame), /display:grid;grid-template-columns:minmax\(0,1fr\);grid-template-rows:var\(--head-h\) minmax\(0,1fr\) var\(--foot-h\)/);
  assert.match(writerOf("mygo")(frame), /\.ColumnTracks\(ui\.Fr\(1\)\)\.RowTracks\(ui\.Fixed\(s\.metrics\.headH\), ui\.Fr\(1\), ui\.Fixed\(s\.metrics\.footH\)\)/);
  // gpuikit lays the row tracks as the grid template rows.
  const rust = rustTokens(writerOf("gpuikit")(frame));
  assert.match(rust, /letcols=\[gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Fr\(1\.\)\)\];letrows=\[gpui_kit::GridTrack::length\(self\.look\.length\("head-h"\)\),gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Fr\(1\.\)\),gpui_kit::GridTrack::length\(self\.look\.length\("foot-h"\)\)\];/);
  assert.match(rust, /div\(\)\.grid\(\)\.grid_template_cols\(cols\)\.grid_template_rows\(rows\)\.children\(self\.children\)/);
  assert.doesNotMatch(rust, /flex_col|match at/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: [{ fill: "theme-swatch-min-w" }, "fr"] })] }, DECLARATION), /the look columns fill is the one track/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: [{ fill: "nowhere-w" }] })] }, DECLARATION), /nowhere-w/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: ["nowhere-w"] })] }, DECLARATION), /the look columns track nowhere-w/);
  assert.throws(() => readSpec({ components: [bareRow({ rows: ["fr"] })] }, DECLARATION), /the look rows needs columns of one track/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: ["fr", "auto"], rows: ["fr"] })] }, DECLARATION), /the look rows needs columns of one track/);
});

// A track of a metric that shrinks, minmax(0, metric): the metric where there is room, less down to nothing where there is not, columns and
// rows alike (F1987-14.13).
test("a grid takes tracks of a metric that shrink to nothing, on every host", () => {
  const [frame] = readSpec({ components: [bareRow({ columns: ["fr"], rows: [{ shrink: "head-h" }, "fr", { shrink: "foot-h" }] })] }, DECLARATION);
  assert.match(writerOf("page", 1)(frame), /grid-template-rows:minmax\(0,var\(--head-h\)\) minmax\(0,1fr\) minmax\(0,var\(--foot-h\)\)/);
  assert.match(writerOf("mygo")(frame), /\.RowTracks\(ui\.Fixed\(s\.metrics\.headH\)\.Shrink\(\), ui\.Fr\(1\), ui\.Fixed\(s\.metrics\.footH\)\.Shrink\(\)\)/);
  // gpuikit sizes the track minmax(0, metric), so the grid shares the short room as the page and mygo do (F1987-14.17).
  assert.match(rustTokens(writerOf("gpuikit")(frame)),
    /letrows=\[gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Length\(self\.look\.length\("head-h"\)\.into\(\)\)\),gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Fr\(1\.\)\),gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Length\(self\.look\.length\("foot-h"\)\.into\(\)\)\)\];/);
  const [label] = readSpec({ components: [bareRow({ columns: [{ shrink: "set-label-w" }, "fr"] })] }, DECLARATION);
  assert.match(writerOf("page", 1)(label), /grid-template-columns:minmax\(0,var\(--set-label-w\)\) minmax\(0,1fr\)/);
  assert.match(writerOf("mygo")(label), /\.ColumnTracks\(ui\.Fixed\(float32\(s\.options\.Declared\.ChromeNumber\("set-label-w", "px"\)\)\)\.Shrink\(\), ui\.Fr\(1\)\)/);
  assert.match(rustTokens(writerOf("gpuikit")(label)), /letcols=\[gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Length\(self\.look\.length\("set-label-w"\)\.into\(\)\)\),gpui_kit::GridTrack::minmax\(zero,gpui_kit::TrackSize::Fr\(1\.\)\)\];/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: [{ shrink: "nowhere-w" }] })] }, DECLARATION), /the look columns track shrink nowhere-w is no chrome metric/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: [{ shrink: "w-1" }] })] }, DECLARATION), /the look columns track shrink w-1 is no chrome metric/);
  assert.throws(() => readSpec({ components: [bareRow({ columns: ["fr"], rows: [{ shrink: "head-h", fill: "x" }] })] }, DECLARATION), /the look rows track/);
});

// gpuikit floats only the levels over the window (drop and above) by deferred; a level inside its parent stays in the parent, under its
// clip, and its holder adds the siblings in the order of LEVEL, as mygo orders siblings by ZIndex inside their parent (F1987-14.09).
test("gpuikit floats only the window levels, and a level inside the parent keeps its clip and names its order", () => {
  const [rail] = readSpec({ components: [bareRow({ place: { anchor: "fill" }, level: "rail" })] }, DECLARATION);
  const low = rustTokens(writerOf("gpuikit")(rail));
  assert.doesNotMatch(low, /deferred/);
  assert.match(low, /pubconstLEVEL:u8=3;/);
  assert.match(low, /div\(\)\.flex\(\)\.absolute\(\)\.inset_0\(\)\.children\(self\.children\)/);
  const [drop] = readSpec({ components: [bareRow({ place: { anchor: "fill" }, level: "drop" })] }, DECLARATION);
  const high = rustTokens(writerOf("gpuikit")(drop));
  assert.match(high, /gpui_kit::deferred\(layered\)\.with_priority\(40\)/);
  assert.match(high, /pubconstLEVEL:u8=40;/);
  assert.match(writerOf("mygo")(rail), /\.ZIndex\(3\)/);
});

// A text, a button and a button of an icon take place, stage and layer as a row does (F1987-14.11).
const placedNote = (look) => ({ name: "sampleNote", family: "menu", summary: "a sample note", element: null, role: null,
  params: [{ name: "text", kind: "text" }], parts: { kind: "text", text: "text" }, look: { color: "muted", ...look }, states: [], behaviors: [],
  targets: { page: { class: "sample-note" } } });

test("a text and a button of an icon stand placed and layered as a row does, on every host", () => {
  const [note] = readSpec({ components: [placedNote({ place: { anchor: "bottom-right", x: "u-2", y: "u-2" }, level: "rail" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(note), /^\.sample-note\{[^}]*position:absolute;bottom:var\(--u-2\);right:var\(--u-2\);z-index:3\}$/m);
  assert.match(writerOf("mygo")(note), /ui\.Text\(c, text\)[^\n]*\.Absolute\(\)\.Bottom\(s\.step\("u-2"\)\)\.Right\(s\.step\("u-2"\)\)\.ZIndex\(3\)/);
  const rust = rustTokens(writerOf("gpuikit")(note));
  assert.match(rust, /div\(\)\.absolute\(\)\.bottom\(self\.look\.step\("u-2"\)\)\.right\(self\.look\.step\("u-2"\)\)/);
  assert.match(rust, /pubconstLEVEL:u8=3;/);
  assert.doesNotMatch(rust, /deferred/);
  const [staged] = readSpec({ components: [placedNote({ stage: true })] }, DECLARATION);
  assert.match(writerOf("page", 1)(staged), /^\.sample-note\{[^}]*position:relative\}$/m);
  const brand = repositorySpec().find((component) => component.name === "chromeBrand");
  const [popup] = readSpec({ components: [{ ...brand, look: { ...brand.look, place: { anchor: "top-right" }, level: "popup" } }] }, DECLARATION);
  assert.match(writerOf("page", 1)(popup), /position:absolute;top:0;right:0;z-index:41/);
  assert.match(writerOf("mygo")(popup), /\n\tbutton\.Absolute\(\)\.Top\(0\)\.Right\(0\)\.ZIndex\(41\)\n/);
  const icon = rustTokens(writerOf("gpuikit")(popup));
  assert.match(icon, /letbutton=crate::components::accessible\(div\(\)\.id\(id\),"button",self\.label\.clone\(\)\)\.absolute\(\)\.top_0\(\)\.right_0\(\)/);
  assert.match(icon, /gpui_kit::deferred\(layered\)\.with_priority\(41\)/);
  assert.throws(() => readSpec({ components: [placedNote({ level: "rail" })] }, DECLARATION), /the look level needs place or stage/);
  assert.throws(() => readSpec({ components: [placedNote({ place: { anchor: "middle" } })] }, DECLARATION), /the look place anchor middle/);
});

// A part may name its page file by its files map, as components-form.js (F1987-24.00). That file imports nothing, so the factory there takes
// the markup of each declared icon from the caller, as formSection takes fold.chevron (F1987-25.03).
test("a factory in a page file of the files map takes the markup of its icons from the caller", () => {
  const mark = repositorySpec().find((component) => component.name === "toastMark");
  const [moved] = readSpec({ components: [{ ...mark, files: { page: "components-form.js" } }] }, DECLARATION);
  const [js] = generator.TARGETS.filter((entry) => entry.target === "page");
  assert.equal(js.file(moved), "packages/workbench/components-form.js");
  const factory = js.write(moved);
  assert.doesNotMatch(factory, /designIcon\(/);
  assert.match(factory, /^export function toastMarkElement\(doc, \{ [^}]*iconMarkup \} = \{\}\) \{$/m);
  assert.match(factory, /el\.innerHTML = iconMarkup;/);
  assert.match(js.write(mark), /designIcon\(/);
  const kinds = generator.specKindFiles([moved])["packages/workbench/spec-kinds.js"];
  assert.match(kinds, /import \{ toastMarkElement \} from "\.\/components-form\.js";/);
  assert.match(kinds, /iconMarkup: designIcon\(/);
});

// A tab is selected by aria-selected on every host, as the tab pattern of WAI-ARIA names it and as the option of a select hears it
// (docs/spec/host-parity.md); data-on stays the mark of a selected menu item (docs/spec/settings.md#menu). A missing tab names a set that
// is gone, which the page marks by data-missing (F1987-25.05).
test("a tab marks selected by aria-selected and missing by data-missing, on every host", () => {
  const item = repositorySpec().find((component) => component.name === "settingsMenuItem");
  const tab = { ...item, name: "sampleTab", role: "tab", targets: { page: { class: "sample-tab" } },
    params: [...item.params, { name: "missing", kind: "flag" }], states: [...item.states, { state: "missing", look: { color: "muted" } }] };
  const [drawn] = readSpec({ components: [tab] }, DECLARATION);
  const factory = writerOf("page")(drawn);
  assert.match(factory, /el\.setAttribute\("role", "tab"\);/);
  assert.match(factory, /el\.setAttribute\("aria-selected", String\(selected\)\);/);
  assert.match(factory, /el\.toggleAttribute\("data-missing", missing\);/);
  const rules = writerOf("page", 1)(drawn);
  assert.match(rules, /\.sample-tab\[aria-selected="true"\]\{/);
  assert.match(rules, /\.sample-tab\[data-missing\]\{color:var\(--muted\)\}/);
  assert.doesNotMatch(rules, /data-on/);
  const go = writerOf("mygo")(drawn);
  assert.match(go, /\.Role\(ui\.RoleTab\)/);
  assert.match(go, /\.AccessSelected\(selected\)/);
  assert.match(rustTokens(writerOf("gpuikit")(drawn)), /\.aria_selected\(self\.selected\)/);
  assert.match(read("packages/workbench-gpuikit/src/components.rs"), /"tab" => Role::Tab,/);
  assert.match(writerOf("page")(readSpec({ components: [item] }, DECLARATION)[0]), /el\.dataset\.on = String\(selected\);/);
});

// A row is as high as a child of a chrome height, its padding and its line, as .tabs--space holds the space tabs at
// calc(space-tab-h + 2 * space-tabs-pad-y + bw) and stays at that height, flex 0 0 auto (app.css .tabs--space, F1987-25.08).
test("a row takes the height of a chrome metric between its padding and a border line, on every host", () => {
  const [row] = readSpec({ components: [bareRow({ fixed: true, padding: ["space-tabs-pad-y", "space-tabs-pad-x"],
    height: { space: "padding", metric: "space-tab-h", border: "bw" } })] }, DECLARATION);
  const rules = writerOf("page", 1)(row);
  assert.match(rules, /^:root\{--sample-tools-height:calc\(var\(--space-tab-h\) \+ var\(--space-tabs-pad-y\) \+ var\(--space-tabs-pad-y\) \+ var\(--bw\)\)\}$/m);
  assert.match(rules, /^\.sample-tools\{[^}]*flex:0 0 auto[^}]*\}$/m);
  assert.match(rules, /height:var\(--sample-tools-height\)/);
  const go = writerOf("mygo")(row);
  assert.match(go, /func \(s \*Shell\) sampleToolsHeight\(\) float32 \{\n\treturn s\.metrics\.spaceTabH \+ float32\(s\.options\.Declared\.ChromeNumber\("space-tabs-pad-y", "px"\)\) \+ float32\(s\.options\.Declared\.ChromeNumber\("space-tabs-pad-y", "px"\)\) \+ /);
  assert.match(rustTokens(writerOf("gpuikit")(row)),
    /pubfnsample_tools_height\(look:&FrameLook\)->Pixels\{(letlook=look\.unframed\(\);)?look\.length\("space-tab-h"\)\+look\.length\("space-tabs-pad-y"\)\+look\.length\("space-tabs-pad-y"\)\+/);
  assert.throws(() => readSpec({ components: [bareRow({ padding: ["u-1"], height: { space: "padding", metric: "nowhere-h" } })] }, DECLARATION), /the look height metric nowhere-h is no chrome metric/);
  assert.throws(() => readSpec({ components: [bareRow({ padding: ["u-1"], height: { space: "padding", metric: "space-tab-h", text: "small" } })] }, DECLARATION), /names either a text, a line or a metric/);
});

// A row in a grid may span every column, as the confirm of a home row takes the full row (home.css grid-column:1/-1, F1987-25.10).
test("a row spans every column of its grid, on every host", () => {
  const [row] = readSpec({ components: [bareRow({ span: "all" })] }, DECLARATION);
  assert.match(writerOf("page", 1)(row), /^\.sample-tools\{[^}]*grid-column:1\/-1[^}]*\}$/m);
  assert.match(writerOf("mygo")(row), /ui\.Row\(c\)[^\n]*\.ColumnSpan\(-1\)/);
  assert.match(rustTokens(writerOf("gpuikit")(row)), /div\(\)\.flex\(\)[^;]*\.col_span_full\(\)/);
  assert.throws(() => readSpec({ components: [bareRow({ span: 2 })] }, DECLARATION), /the look span 2 is not all/);
});

// A button whose caller passes a press may still name its command in the spec, so the element tree of gpuikit records it as mygo's
// Press does, as the overlay toggle of a card head runs core.tab.overlay (F1987-25.14).
test("a button of a spec command records the command on its bound element in gpuikit", () => {
  const toggle = repositorySpec().find((component) => component.name === "controlsOverlayToggle");
  assert.equal(toggle.parts.command, "core.tab.overlay");
  assert.match(rustTokens(writerOf("gpuikit")(toggle)), /Bound::new\(self\.binder,self\.name,button\)[^;]*\.command\("core\.tab\.overlay"\)/);
  const bare = { ...toggle, parts: { ...toggle.parts, command: undefined } };
  delete bare.parts.command;
  assert.doesNotMatch(writerOf("gpuikit")(readSpec({ components: [bare] }, DECLARATION)[0]), /\.command\("/);
  assert.throws(() => readSpec({ components: [{ ...toggle, parts: { ...toggle.parts, command: "Tab Overlay" } }] }, DECLARATION), /the command Tab Overlay is no command name/);
});

// A row may take its height from a length parameter that the caller measures, as the tab strip of a sidebar is as high as its wrapped
// chips (tabStripHeight of components_sidebar.go). The page lays the wrap out itself, so its rule names no height (F1987-25.17).
test("a row takes the height of a length parameter that its caller measures, in mygo and gpuikit", () => {
  const strip = { ...bareRow({ height: "height" }), params: [{ name: "children", kind: "children" }, { name: "height", kind: "length" }] };
  const [row] = readSpec({ components: [strip] }, DECLARATION);
  assert.doesNotMatch(writerOf("page", 1)(row), /height/);
  const go = writerOf("mygo")(row);
  assert.match(go, /height float32/);
  assert.match(go, /ui\.Row\(c\)[^\n]*\.Height\(height\)/);
  assert.match(rustTokens(writerOf("gpuikit")(row)), /div\(\)\.flex\(\)[^;]*\.h\(self\.height\)/);
  assert.throws(() => readSpec({ components: [{ ...strip, params: [{ name: "children", kind: "children" }, { name: "height", kind: "text" }] }] }, DECLARATION), /height/);
});

// A part of a disabled flag is disabled in the accessibility tree of gpuikit too, as the page's disabled and mygo's Disabled tell it
// (aria_disabled of the gpui-pre fork, F1987-25.19).
test("gpuikit marks a part of a disabled flag disabled in its accessibility tree", () => {
  const button = repositorySpec().find((component) => component.name === "genericButton");
  const flag = button.params.find((param) => param.kind === "flag" && (param.state ?? param.name) === "disabled").name;
  assert.match(rustTokens(writerOf("gpuikit")(button)), new RegExp(`\\.aria_disabled\\(self\\.${flag}\\)`));
  const plain = repositorySpec().find((component) => component.name === "controlsOverlayToggle");
  assert.doesNotMatch(writerOf("gpuikit")(plain), /aria_disabled/);
});

// A row may draw a branch line before its items: from the line above the row down to its middle, turning toward the row, as the sub row
// of a box draws it (settingsRowBranch of the settings spec; F1987-25.21).
test("a row draws a branch line before its items, on every host", () => {
  const branch = { x: "set-row-sub-branch-x", width: "set-row-sub-branch-w", radius: "set-row-sub-branch-r", color: "edge" };
  const [row] = readSpec({ components: [bareRow({ branch })] }, DECLARATION);
  const rules = writerOf("page", 1)(row);
  assert.match(rules, /^\.sample-tools\{[^}]*position:relative[^}]*\}$/m);
  assert.match(rules, /^\.sample-tools::before\{content:"";position:absolute;left:var\(--set-row-sub-branch-x\);top:calc\(0px - var\(--bw\)\);height:calc\(var\(--center\) \+ var\(--bw\)\);width:var\(--set-row-sub-branch-w\);border-left:var\(--bw\) solid var\(--edge\);border-bottom:var\(--bw\) solid var\(--edge\);border-bottom-left-radius:var\(--set-row-sub-branch-r\);pointer-events:none\}$/m);
  const go = writerOf("mygo")(row);
  assert.match(go, /ui\.Box\(c\)\.Absolute\(\)\.Left\(s\.metrics\.setRowSubBranchX\)\.Top\(-s\.palette\.BorderWidth\)\.BottomPercent\(50\)\.Width\(s\.metrics\.setRowSubBranchW\)\.BorderWidth\(0, 0, s\.palette\.BorderWidth, s\.palette\.BorderWidth\)\.BorderColor\(s\.palette\.Edge\)\.Radius\(0, 0, 0, s\.metrics\.setRowSubBranchR\)/);
  const rust = rustTokens(writerOf("gpuikit")(row));
  assert.match(rust, /\.relative\(\)\.child\(div\(\)\.absolute\(\)\.left\(self\.look\.length\("set-row-sub-branch-x"\)\)\.top\(-self\.look\.palette\.bw\)\.bottom\(gpui_kit::relative\(0\.5\)\)\.w\(self\.look\.length\("set-row-sub-branch-w"\)\)\.border_l\(self\.look\.palette\.bw\)\.border_b\(self\.look\.palette\.bw\)\.border_color\([^)]*\)\.rounded_bl\(self\.look\.length\("set-row-sub-branch-r"\)\)\)/);
  assert.throws(() => readSpec({ components: [bareRow({ branch: { ...branch, x: "nowhere-x" } })] }, DECLARATION), /the look branch x nowhere-x is no chrome metric/);
  assert.throws(() => readSpec({ components: [bareRow({ branch: { ...branch, color: "nocolor" } })] }, DECLARATION), /nocolor/);
});

// A flag modifier of a row may fade it, strike its text through in a color and shorten its end padding, as a chip of a missing plugin
// is faded and struck through and a removable chip ends closer to its remove button (.set-chip--missing, .set-chip--rm; F1987-25.24).
test("a row modifier fades, strikes through and shortens the end padding, on every host", () => {
  const chip = { ...bareRow({ border: { color: "rule", sides: ["top", "right", "bottom", "left"] }, padding: ["u-0", "u-4"] }),
    params: [{ name: "children", kind: "children" }, { name: "missing", kind: "flag" }, { name: "removable", kind: "flag" }],
    modifiers: [{ modifier: "missing", look: { dashed: true, opacity: "set-miss-opacity", strike: { alpha: "set-miss-line-mix", of: "fg" } } },
      { modifier: "removable", look: { padEnd: "set-chip-rm-pad" } }] };
  const [row] = readSpec({ components: [chip] }, DECLARATION);
  const rules = writerOf("page", 1)(row);
  assert.match(rules, /\{border-style:dashed;opacity:var\(--set-miss-opacity\);text-decoration:line-through;text-decoration-color:[^;}]*var\(--fg\)[^;}]*\}/);
  assert.match(rules, /\{padding-right:var\(--set-chip-rm-pad\)\}/);
  const go = writerOf("mygo")(row);
  assert.match(go, /if missing \{\n\t\trow\.BorderStyle\(ui\.BorderDashed\)\.Opacity\(float32\(s\.options\.Declared\.ChromeNumber\("set-miss-opacity", ""\)\)\)\.Strikethrough\(\)\.DecorationColor\([^\n]*\)\n\t\}/);
  assert.match(go, /if removable \{\n\t\trow\.PaddingEnd\(s\.metrics\.setChipRmPad\)\n\t\}/);
  const rust = rustTokens(writerOf("gpuikit")(row));
  assert.match(rust, /\.when\(self\.missing,\|row\|\{?row\.border_dashed\(\)\.opacity\(d\.number\("set-miss-opacity"\)\)\.line_through\(\)\.text_decoration_color\(crate::components::mix\(p\.fg,/);
  assert.match(rust, /\.when\(self\.removable,\|row\|\{row\.pr\(self\.look\.length\("set-chip-rm-pad"\)\)\}\)/);
  assert.throws(() => readSpec({ components: [{ ...chip, modifiers: [{ modifier: "missing", look: { opacity: "nowhere" } }] }] }, DECLARATION), /opacity nowhere/);
});

// A named row takes a title that may be absent, its tooltip while it is given, as a chip of a missing plugin names the plugin
// (F1987-25.32); and a block of when that is wider than its line breaks as rustfmt breaks it.
test("a named row shows its optional title as its tooltip on every host", () => {
  const chip = { ...bareRow({ padding: ["u-0", "u-4"] }), element: "name", role: "group",
    params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "tip", kind: "text", optional: true, into: ["title"] },
      { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children", label: "label" } };
  const [row] = readSpec({ components: [chip] }, DECLARATION);
  assert.match(writerOf("page")(row), /\{ name, label = "", tip = "" \} = \{\}\) \{[^]*if \(tip !== ""\) root\.title = tip;/);
  assert.match(writerOf("mygo")(row), /\.Role\(ui\.RoleGroup\)\.Label\(label\)\.Tooltip\(tip\)/);
  const rust = writerOf("gpuikit")(row);
  assert.ok(rust.includes("tip: impl Into<SharedString>,"), rust);
  assert.ok(rust.includes(".when(!self.tip.is_empty(), |row| {\n                row.tipped(self.tip.clone(), self.look.look())\n            })"), rust);
  const unnamed = { ...bareRow(), params: [{ name: "tip", kind: "text", optional: true, into: ["title"] }, { name: "children", kind: "children" }] };
  assert.throws(() => readSpec({ components: [unnamed] }, DECLARATION), /a parameter into title needs an element name/);
});

// A look may name the color none, the transparent color, as the ghost button of the component set draws no frame and no fill at rest
// (.set-btn[data-variant="ghost"] of settings.css): the page writes transparent, mygo ui.Transparent and gpuikit transparent()
// (F1987-7.90).
test("the color none is transparent on every host", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.look = { ...chip.look, background: "none" };
  chip.states = [{ ...chip.states[0], look: { color: "fg", background: "none" } }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".css")), /background:transparent/);
  assert.doesNotMatch(block(text(".css")), /var\(--none\)/);
  assert.match(block(text(".go")), /ui\.Transparent/);
  assert.match(block(text(".rs")), /crate::components::transparent\(\)/);
});

// An icon child of a button takes the hover color of the button on every host: gpuikit draws the icon in the color of the part before the
// hover of the style, so the icon reads the hover of the part as a color of its own (F1987-7.91).
test("an icon child takes the hover color on every host", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.states = [...chip.states.filter((state) => state.state !== "hover"), { state: "hover", look: { color: "fg" } }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".css")), /:hover/);
  assert.match(block(text(".go")), /Hovered\(\)/);
  assert.match(block(text(".rs")), /crate::components::hovered\(/);
});

// A disabled button of children dims at its disabled opacity and shows the cursor not-allowed, as a plain button does on every host
// (F1987-7.93).
test("a disabled button of children dims and shows not-allowed on every host", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.states = [...chip.states.filter((state) => state.state !== "disabled"), { state: "disabled", look: { opacity: "set-disabled-opacity", cursor: "not-allowed" } }];
  chip.params = [...chip.params, { name: "disabled", kind: "flag" }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".css")), /opacity:var\(--set-disabled-opacity\)/);
  assert.match(block(text(".css")), /cursor:not-allowed/);
  assert.match(block(text(".go")), /\.Opacity\(/);
  assert.match(block(text(".go")), /ui\.CursorNotAllowed/);
  assert.match(block(text(".rs")), /\.opacity\(/);
  assert.match(block(text(".rs")), /cursor_not_allowed\(\)/);
});

// A size modifier of a button of children draws its text size on the text child of the button on every host, as the small button of the
// design sets the size of its text (.set-btn[data-size="sm"] of settings.css) (F1987-7.95).
test("a size modifier of a button of children sets its text size on every host", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.params = [...chip.params, { name: "size", kind: "choice", values: ["md", "sm"], default: "md" }];
  chip.modifiers = [{ modifier: "size", value: "sm", look: { size: "set-text-sm" } }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".css")), /font-size:var\(--set-text-sm\)/);
  // The parameter size is the choice, so the text size is the variable textSize, which no parameter shadows.
  assert.match(block(text(".go")), /textSize = s\.frameLength\(s\.metrics\.setTextSm\)/);
  assert.match(block(text(".go")), /\.FontSize\(textSize\)/);
  assert.match(block(text(".rs")), /text_size = declarations\(\)\.length\("set-text-sm"\);/);
  assert.match(block(text(".rs")), /\.text_size\(text_size\)/);
});

// A disabled button of children shows the default arrow, as the design gives its disabled button cursor default: mygo ui.CursorDefault and
// gpuikit the arrow cursor (F1987-7.96).
test("a disabled button of children shows the default cursor on every host", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.states = [...chip.states.filter((state) => state.state !== "disabled"), { state: "disabled", look: { opacity: "set-disabled-opacity", cursor: "default" } }];
  chip.params = [...chip.params, { name: "disabled", kind: "flag" }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".css")), /cursor:default/);
  assert.match(block(text(".go")), /ui\.CursorDefault/);
  assert.match(block(text(".rs")), /cursor\(gpui_kit::CursorStyle::Arrow\)/);
});

// The hover color of an icon child follows the hover of the part under its state of a flag, as the hover of a text draws none while the
// flag holds: the icon takes the hover color only while the flag is not set (F1987-7.98).
test("an icon child takes the hover color only while no flag state holds", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.states = [...chip.states.filter((state) => state.state !== "hover"), { state: "hover", look: { color: "fg" } }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  const rs = Object.entries(files).filter(([path]) => path.endsWith(".rs")).map(([, body]) => block(body)).join("\n");
  assert.match(rs, /let hover = hovered && !self\.active;/);
});

// An optional icon parameter draws its icon child only while it has a value: the page draws no icon, mygo draws the icon when it is not
// empty and gpuikit draws it when the optional icon is set (F1987-7.101).
test("an optional icon child is drawn only while the icon is set", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.params = chip.params.map((param) => (param.name === "icon" ? { ...param, optional: true } : param));
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".js")), /if \(icon\) el\.insertAdjacentHTML/);
  assert.match(block(text(".go")), /if icon != "" \{/);
  assert.match(block(text(".rs")), /when_some\(self\.icon/);
});

// A modifier with textAs label of a button of children draws no text child, and the label is the accessible name of the button: the page
// gives the button aria-label and title, mygo labels the pressed element and gpuikit gives it the accessible name (F1987-7.103).
test("a textAs label modifier draws no text and names the button on every host", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.params = [...chip.params, { name: "iconOnly", kind: "flag" }];
  chip.modifiers = [{ modifier: "iconOnly", look: { square: true }, textAs: "label" }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin chromeSettingsChipOpen"), body.indexOf("generated:end chromeSettingsChipOpen"));
  assert.match(block(text(".js")), /aria-label/);
  assert.match(block(text(".js")), /title/);
  assert.match(block(text(".go")), /\.Label\(label\)/);
  assert.match(block(text(".rs")), /accessible\(/);
});

// The label of a button whose modifier of textAs label hides its text is its title on every host, as the page writes el.title = label:
// mygo gives the pressed element the tooltip of its label while the flag is set, and gpuikit tips it with the label (F1987-47.10).
test("a textAs label modifier tips the button with its label on every host", () => {
  const controls = JSON.parse(read("docs/spec/components/controls.json"));
  const button = controls.components.find((component) => component.name === "controlsButton");
  const [component] = readSpec({ ...controls, components: [button] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const text = (end) => Object.entries(files).filter(([path]) => path.endsWith(end)).map(([, body]) => body).join("\n");
  const block = (body) => body.slice(body.indexOf("generated:begin controlsButton"), body.indexOf("generated:end controlsButton"));
  assert.match(block(text(".js")), /el\.title = label/);
  assert.match(block(text(".go")), /if iconOnly \{\s*button\.Tooltip\(label\)/);
  assert.match(block(text(".rs")), /if self\.icon_only \{\s*self\.label\.clone\(\)/);
});

// A long let of a mix splits its arguments at the commas outside the quotes, so a quoted argument with a comma stays one argument
// (F1987-7.108).
test("a long mix let keeps a quoted argument with a comma whole", async () => {
  const { rustLet } = await import("../generate-components.mjs");
  const lines = rustLet("n".repeat(80), 'crate::components::mix(self.look.palette.no, "a, b", self.look.palette.edge)');
  assert.equal(lines.length, 5, JSON.stringify(lines));
  assert.equal(lines[2], '            "a, b",');
});

// The Rust identifiers of a flag are snake_case, as clippy requires (non_snake_case): the flag iconOnly is icon_only in the struct, the
// arguments and the conditions of gpuikit (F1987-7.110).
test("a flag of a gpuikit part has a snake_case identifier", () => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const chip = structuredClone(menu.components.find((component) => component.name === "chromeSettingsChipOpen"));
  chip.params = [...chip.params, { name: "iconOnly", kind: "flag" }];
  chip.modifiers = [{ modifier: "iconOnly", look: { square: true }, textAs: "label" }];
  const [component] = readSpec({ ...menu, components: [chip] }, DECLARATION);
  const { files } = componentOutputs([component]);
  const rs = Object.entries(files).filter(([path]) => path.endsWith(".rs")).map(([, body]) => body).join("\n");
  const block = rs.slice(rs.indexOf("generated:begin chromeSettingsChipOpen"), rs.indexOf("generated:end chromeSettingsChipOpen"));
  assert.doesNotMatch(block, /\biconOnly\b/);
  assert.match(block, /\bicon_only\b/);
});

// The page file of the controls family imports nothing, so an icon child of its generated code takes the markup of its caller and no
// designIcon call is written there (F1987-7.112).
test("the import-free controls page calls no designIcon", () => {
  assert.doesNotMatch(read("packages/workbench/components-form.js"), /\bdesignIcon\(/);
});

// The plugin copy of the controls button hands its icon to the page factory as markup, which the element draws with iconOf of the plugin,
// since the page file imports nothing (F1987-7.114).
test("the plugin Button passes its icon as markup from iconOf", () => {
  const block = read("packages/plugin-api/ui-elements.js");
  const start = block.indexOf("generated:begin controlsButton");
  const end = block.indexOf("generated:end controlsButton");
  assert.match(block.slice(start, end), /icon: this\.icon === null \? null : this\.iconOf\(this\.icon, "design"\)/);
});

// The controls button takes an item key on every host, as the select and the switch do, so its element id tells the buttons of one name
// apart (F1987-7.118).
test("controlsButton takes an item key on every host", () => {
  const block = (path, name) => {
    const text = read(path);
    return text.slice(text.indexOf(`generated:begin ${name}`), text.indexOf(`generated:end ${name}`));
  };
  assert.match(block("packages/workbench/components-form.js", "controlsButton"), /dataset\.key = item/);
  assert.match(block("packages/workbench/components-form.js", "controlsButton"), /export function controlsButtonElement\(doc, \{[^}]*\bitem = ""/);
  assert.match(block("packages/workbench-gpuikit/src/components_controls.rs", "controlsButton"), /^    item: SharedString,$/m);
  assert.match(block("packages/workbench-mygo/src/components_controls.go", "controlsButton"), /func \(s \*Shell\) controlsButton\(c \*ui\.Context, [^)]*\bitem\b/);
});

// A press of a mygo button with no command runs no command: the controls button of a row without one binds none, as the spec allows a
// button without a command (F1987-7.121).
test("a mygo press with no command runs no command", () => {
  const source = read("packages/workbench-mygo/src/binder.go");
  const press = source.slice(source.indexOf("func (b *Binder) Press("), source.indexOf("// PressWith is Press"));
  assert.match(press, /if command != "" \{\n\t\t\tif read, ok := params\.\(func\(\) map\[string\]any\); ok \{/);
  assert.doesNotMatch(press, /^\t\tb\.run\(command, params\)$/m);
});

// The controls button draws its selected state as the chip fill of a chosen button on every host, from the flag selected of its spec,
// so mygo no longer draws a chosen button by hand in drawButton (F1987-7.123).
test("controlsButton takes the selected flag on every host", () => {
  const block = (path, name) => {
    const text = read(path);
    return text.slice(text.indexOf(`generated:begin ${name}`), text.indexOf(`generated:end ${name}`));
  };
  assert.match(block("packages/workbench/components-form.js", "controlsButton"), /export function controlsButtonElement\(doc, \{[^}]*\bselected = false/);
  assert.match(block("packages/workbench-gpuikit/src/components_controls.rs", "controlsButton"), /^    selected: bool,$/m);
  assert.match(block("packages/workbench-mygo/src/components_controls.go", "controlsButton"), /func \(s \*Shell\) controlsButton\(c \*ui\.Context, [^)]*\bselected\b/);
});

// The settings buttons of the undo, the open and the row actions draw through the generated controlsButton, so drawButton stays only in
// drawControl, which keeps the draft button of a secret (F1987-7.125).
test("the settings buttons draw through controlsButton", () => {
  const source = read("packages/workbench-mygo/src/components_settings.go");
  assert.match(source, /s\.settingsButton\(c, &SettingsControl\{Name: "core\.settings-tab\.undo"/);
  assert.match(source, /s\.settingsButton\(c, row\.action\)/);
  assert.doesNotMatch(source, /core\.settings-tab\.reopen/);
  assert.equal(source.match(/s\.drawButton\(c,/g), null);
});

// The secret set button submits the typed text of its field at the press, so drawControl draws every button through settingsButton, and
// drawButton is gone. The press reads a parameter function at the click (docs/spec/settings.md#secret-settings, F1987-7.128).
test("the secret set button submits the draft through settingsButton", () => {
  const source = read("packages/workbench-mygo/src/components_settings.go");
  assert.doesNotMatch(source, /func \(s \*Shell\) drawButton\(/);
  assert.match(source, /case controlButton:\n\t\ts\.settingsButton\(c, control\)/);
  assert.match(source, /if control\.draftValue \{\n\t\tparams = func\(\) map\[string\]any \{ return s\.draftParams\(control\) \}/);
  assert.match(read("packages/workbench-mygo/src/binder.go"), /params\.\(func\(\) map\[string\]any\)/);
});

// A tone of objects may set its border with its fill and its color, as a button of the home actions does (F1987-23).
test("a tone of objects sets its border with its fill and its color", () => {
  const more = JSON.parse(read("docs/spec/components/toast.json")).components.find((component) => component.name === "toastMore");
  const bordered = {
    ...more,
    params: more.params.map((param) => (param.kind === "tone"
      ? { ...param, tones: { error: { fill: "no", color: "bg", border: "no" } }, default: { fill: "card", color: "muted", border: "edge" } }
      : param)),
    look: { ...more.look, border: "tone" },
  };
  assert.doesNotThrow(() => readSpec({ components: [bordered] }, DECLARATION));
});

// Each option of a select is an element of the spec's item element (controls.json, item.element option), named with the value of the
// option, so the debug view's options are the elements core.debug.option that docs/spec/debug.md names (F1987-7.06).
test("mygo names each option of controlsSelect with the element of its item", () => {
  const go = read("packages/workbench-mygo/src/components_controls.go");
  const start = go.indexOf("func (s *Shell) controlsSelect(");
  const block = go.slice(start, go.indexOf("// generated:end controlsSelect", start));
  assert.match(block, /s\.binder\.Name\(c, option, choice\.Value\)\n\t+row := selector\.Item\(choice\.Value\)/);
});

// The list closes as the focus leaves the box and its list for anything but its own options, as by Tab, Shift+Tab or a command, in place of
// the Tab key alone, and a press inside the box or its list holds it open until its option chooses (F1987-25.61, F1987-25.62). Tab leaves the
// box and the list, so it closes the list; the focus that leaves the box for the list of the box closes nothing.
test("mygo closes the select list on Tab, not when the focus leaves the box", () => {
  const go = read("packages/workbench-mygo/src/components_controls.go");
  const start = go.indexOf("func (s *Shell) controlsSelect(");
  const block = go.slice(start, go.indexOf("// generated:end controlsSelect", start));
  assert.match(block, /within := trigger\.Focused\(\) \|\| panel\.FocusWithin\(\) \|\| \*pressing\n\tif selector\.Open\(\) && \*focused && !within && !trigger\.Changed\(\) \{\n\t\tselector\.SetOpen\(false\)\n\t\}/);
  assert.doesNotMatch(block, /ui\.KeyTab/);
});

// The key line of the controls has a column gap, gap, and a row gap, gapY, which every host writes as its two gaps: CSS column-gap and
// row-gap, Go GapX and GapY, Rust gap_x and gap_y (F1987-25.34).
test("a row with a gapY writes its column gap and its row gap on every host", () => {
  const [row] = readSpec({ components: [{ name: "sampleGapRow", family: "controls", summary: "a row with a column gap and a row gap",
    element: null, role: null, params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" },
    look: { gap: "set-keys-gap-x", gapY: "set-keys-gap-y" }, states: [], behaviors: [], targets: { page: { class: "sample-gap-row" } } }] }, DECLARATION);
  const css = writerOf("page", 1)(row);
  assert.match(css, /column-gap:var\(--set-keys-gap-x\)/);
  assert.match(css, /row-gap:var\(--set-keys-gap-y\)/);
  assert.match(writerOf("mygo")(row), /\.GapX\(.*\)\.GapY\(/);
  assert.match(writerOf("gpuikit")(row), /\.gap_x\(.*\)\s*\n?\s*\.gap_y\(/);
});

// The top line of a choice row is no line of the first row of its holder when skipFirst is set, as the box of the design draws its
// rows, the first one without a top line (docs/spec/settings.md#controls); the page writes the rule of the first child (F1987-25.36).
test("a top line with skipFirst is no line of the first child on the page", () => {
  const [row] = readSpec({ components: [{ name: "sampleTopRow", family: "controls", summary: "a row with a top line but its first child",
    element: null, role: null, params: [{ name: "topLine", kind: "length", default: "bw" }, { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children" }, look: { borderTop: { width: "topLine", color: "rule", skipFirst: true } },
    states: [], behaviors: [], targets: { page: { class: "sample-top-row" } } }] }, DECLARATION);
  const css = writerOf("page", 1)(row);
  assert.match(css, /\.sample-top-row:first-child\{border-top-style:none\}/);
});

test("a row of scroll x scrolls its items along its line with no bar and keeps its position in a scroll parameter", () => {
  const strip = { ...bareRow({ align: "center", gap: "card-tabs-gap", grow: true, scroll: "x" }),
    params: [{ name: "children", kind: "children" }, { name: "strip", kind: "scroll" }] };
  const [row] = readSpec({ components: [strip] }, DECLARATION);
  const page = writerOf("page", 1)(row);
  assert.match(page, /flex:1 1 0;min-width:0;min-height:0[^}]*overflow-x:auto;overflow-y:hidden;scrollbar-width:none\}/);
  assert.match(page, /\.sample-tools::-webkit-scrollbar\{display:none\}/);
  const go = writerOf("mygo")(row);
  assert.match(go, /ui\.ScrollHorizontal\(c\)\.Scrollbars\(false\)\.TrackScroll\(strip\)\.Grow\(1\)\.Basis\(0\)\.MinWidth\(0\)\.MinHeight\(0\)\.Children\(func\(\) \{\n\t\tui\.Row\(c\)[^\n]*\.Gap\(s\.metrics\.cardTabsGap\)\.FillHeight\(\)\.Children\(children\)\n\t\}\)/);
  const rust = rustTokens(writerOf("gpuikit")(row));
  assert.match(rust, /div\(\)\.id\("sampleTools"\)\.flex\(\)\.items_center\(\)\.flex_grow\(1\.\)[^;]*\.overflow_x_scroll\(\)\.track_scroll\(&self\.strip\)/);
  assert.throws(() => readSpec({ components: [{ ...strip, look: { ...strip.look, direction: "column" } }] }, DECLARATION), /the look scroll x is a flex row/);
  assert.throws(() => readSpec({ components: [{ ...strip, params: [{ name: "children", kind: "children" }] }] }, DECLARATION), /a row of scroll x needs one scroll parameter/);
});

test("a row takes the colors of its caller and a padding of its metric and the border of a card, none at the seam", () => {
  const spec = { name: "sampleHead", family: "card", summary: "a head", element: "name", role: "group",
    params: [{ name: "name", kind: "element" }, { name: "item", kind: "item" }, { name: "height", kind: "length" }, { name: "head", kind: "color" },
      { name: "line", kind: "color" }, { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children" },
    look: { align: "center", gap: "card-head-gap", fixed: true, padX: { metric: "card-head-pad", border: "card" }, clip: true, height: "height",
      background: "head", border: { sides: ["bottom"], color: "line" } },
    states: [], behaviors: [], targets: { page: { class: "sample-head" } } };
  const [head] = readSpec({ components: [spec] }, DECLARATION);
  const page = writerOf("page", 1)(head);
  // A color parameter of a row with no default is the custom property of its caller, which the factory sets on the element (F1987-40.01),
  // so the rule reads the line and the head of the element and names no null.
  assert.match(page, /\.sample-head\{[^}]*padding:0 calc\(var\(--card-head-pad\) \+ var\(--bw\)\);border-bottom:var\(--bw\) solid var\(--sample-head-line\);background:var\(--sample-head-head\)\}/);
  assert.doesNotMatch(page, /null/);
  assert.match(page, /:root\[data-seam=line\] \.sample-head\{padding:0 var\(--card-head-pad\)\}/);
  const go = writerOf("mygo")(head);
  assert.match(go, /func \(s \*Shell\) sampleHead\(c \*ui\.Context, name, item string, height float32, head, line ui\.Color, children func\(\)\)/);
  assert.match(go, /\.Padding\(0, s\.metrics\.cardHeadPad\W+s\.palette\.CardBorder\(\), 0, s\.metrics\.cardHeadPad\W+s\.palette\.CardBorder\(\)\)/);
  assert.match(go, /\.Background\(head\)\.BorderWidth\(0, 0, s\.palette\.BorderWidth, 0\)\.BorderColor\(line\)/);
  const rust = rustTokens(writerOf("gpuikit")(head));
  assert.match(rust, /head:Rgba,line:Rgba,seam:bool,look:FrameLook/);
  assert.match(rust, /\.px\(self\.look\.length\("card-head-pad"\)\+ifself\.seam\{px\(0\.\)\}else\{p\.bw\}\)/);
  assert.match(rust, /\.bg\(self\.head\)\.border_b\(p\.bw\)\.border_color\(self\.line\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, padX: { metric: "card-head-pad", border: "bw" } } }] }, DECLARATION),
    /the look padX border bw is not card, the border of a card/);
});

test("a border of a seam color takes that color while the cards share one line", () => {
  const spec = { name: "sampleFoot", family: "card", summary: "a foot", element: "name", role: "status",
    params: [{ name: "name", kind: "element" }, { name: "item", kind: "item" }, { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children" }, look: { align: "center", border: { sides: ["top"], color: "edge", seam: "rule" } },
    states: [], behaviors: [], targets: { page: { class: "sample-foot" } } };
  const [foot] = readSpec({ components: [spec] }, DECLARATION);
  const page = writerOf("page", 1)(foot);
  assert.match(page, /\.sample-foot\{[^}]*border-top:var\(--bw\) solid var\(--edge\)/);
  assert.match(page, /:root\[data-seam=line\] \.sample-foot\{border-color:var\(--rule\)\}/);
  assert.match(writerOf("mygo")(foot), /\.BorderColor\(s\.palette\.SeamColor\(s\.palette\.Edge, s\.palette\.Rule\)\)/);
  const rust = rustTokens(writerOf("gpuikit")(foot));
  assert.match(rust, /seam:bool,look:FrameLook/);
  assert.match(rust, /\.border_color\(ifself\.seam\{p\.rule\}else\{p\.edge\}\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, border: { ...spec.look.border, seam: "nothing" } } }] }, DECLARATION), /seam/);
});

test("a frame of a card has the card border and the theme radius, and neither while the cards share one line", () => {
  const spec = { name: "sampleFrame", family: "sidebar", summary: "a frame", element: "name", role: "group",
    params: [{ name: "name", kind: "element" }, { name: "item", kind: "item" }, { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children" },
    look: { direction: "column", background: "card", border: { sides: ["top", "right", "bottom", "left"], color: "edge", width: "card" }, radius: "card", clip: true },
    states: [], behaviors: [], targets: { page: { class: "sample-frame" } } };
  const [frame] = readSpec({ components: [spec] }, DECLARATION);
  const page = writerOf("page", 1)(frame);
  assert.match(page, /\.sample-frame\{[^}]*border:var\(--bw\) solid var\(--edge\);border-radius:var\(--r\)/);
  assert.match(page, /:root\[data-seam=line\] \.sample-frame\{border-width:0;border-radius:0\}/);
  const go = writerOf("mygo")(frame);
  assert.match(go, /\.BorderWidth\(s\.palette\.CardBorder\(\), s\.palette\.CardBorder\(\), s\.palette\.CardBorder\(\), s\.palette\.CardBorder\(\)\)\.BorderColor\(s\.palette\.Edge\)/);
  assert.match(go, /\.Radius\(s\.palette\.CardRadius\(\)\)/);
  const rust = rustTokens(writerOf("gpuikit")(frame));
  assert.match(rust, /seam:bool,look:FrameLook/);
  assert.match(rust, /\.border_t\(ifself\.seam\{px\(0\.\)\}else\{p\.bw\}\)/);
  assert.match(rust, /\.rounded\(ifself\.seam\{px\(0\.\)\}else\{p\.r\}\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, radius: "r" } }] }, DECLARATION), /radius r/);
});

test("a placed row that clips keeps the position of its place, and a row of report records its bounds for its item", () => {
  const spec = { name: "samplePlaced", family: "sidebar", summary: "a placed frame", element: "name", role: "group",
    params: [{ name: "name", kind: "element" }, { name: "item", kind: "item" }, { name: "children", kind: "children" },
      { name: "left", kind: "length" }, { name: "top", kind: "length" }],
    parts: { kind: "row", children: "children" }, look: { direction: "column", clip: true, report: true },
    place: { position: "absolute", left: "left", top: "top" },
    states: [], behaviors: [], targets: { page: { class: "sample-placed" } } };
  const [placed] = readSpec({ components: [spec] }, DECLARATION);
  const page = writerOf("page", 1)(placed);
  assert.match(page, /\.sample-placed\{[^}]*position:absolute/);
  assert.doesNotMatch(page, /position:relative/);
  const rust = rustTokens(writerOf("gpuikit")(placed));
  assert.doesNotMatch(rust, /\.relative\(\)/);
  assert.match(rust, /\.report\(self\.item\.to_string\(\),serde_json::Value::Null\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, report: "yes" } }] }, DECLARATION), /report/);
});

test("an outline strokes the path of its caller in a line of the theme border width over the plane", () => {
  const spec = { name: "sampleRail", family: "card", summary: "a rail", element: null, role: null, params: [], parts: { kind: "outline" },
    look: { color: "rail", layer: "rail-z" }, states: [], behaviors: [], targets: { page: { class: "sample-rail" } } };
  const [rail] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page")(rail), /createElementNS\("http:\/\/www\.w3\.org\/2000\/svg", "path"\)/);
  const page = writerOf("page", 1)(rail);
  assert.match(page, /\.sample-rail\{position:absolute;inset:0;z-index:var\(--rail-z\);pointer-events:none;overflow:visible\}/);
  assert.match(page, /\.sample-rail path\{fill:none;stroke:var\(--rail\);stroke-width:var\(--bw\)/);
  assert.match(writerOf("mygo")(rail), /p\.StrokePath\(path, s\.palette\.BorderWidth, s\.palette\.Rail\)/);
  const rust = rustTokens(writerOf("gpuikit")(rail));
  assert.match(rust, /PathBuilder::stroke\(width\);build\(&mutpath,bounds\.origin\);/);
  assert.match(rust, /window\.paint_path\(path,color\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, layer: "bw" } }] }, DECLARATION), /the look layer bw is no chrome z-index/);
});

test("a body is the slot of a card, whose page target draws the simulated surface and its stand-in in one look", () => {
  const spec = { name: "sampleBody", family: "card", summary: "a body", element: null, role: null, params: [{ name: "children", kind: "children" }],
    parts: { kind: "body", children: "children" },
    look: { fill: "card", color: "fg", text: "text-small", padding: ["surface-pad-y", "surface-pad-x"], layer: "surface-z", dim: "dim-opacity" },
    states: [], behaviors: [], targets: { page: { class: "sample-slot", surface: "sample-surface", standIn: "sample-standin" } } };
  const [body] = readSpec({ components: [spec] }, DECLARATION);
  const factory = writerOf("page")(body);
  assert.match(factory, /export function sampleBodySurfaceElement\(doc, \{ id \}\)/);
  assert.match(factory, /export function sampleBodyStandInElement\(doc, \{ html \}\)/);
  const page = writerOf("page", 1)(body);
  assert.match(page, /\.sample-surface\{position:absolute;z-index:var\(--surface-z\);background:var\(--card\);color:var\(--fg\);font-size:var\(--text-small\)/);
  assert.match(page, /\.sample-standin\{position:absolute;inset:0;background:var\(--card\)/);
  assert.match(writerOf("mygo")(body), /ui\.Box\(c\)\.Size\(width, height\)\.Children\(children\)/);
  assert.match(rustTokens(writerOf("gpuikit")(body)), /div\(\)\.relative\(\)\.w_full\(\)\.flex_grow\(1\.\)\.min_h\(px\(0\.\)\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, targets: { page: { class: "sample-slot" } } }] }, DECLARATION), /names its surface and its standIn/);
});

test("a button of an icon fills the half of a split icon, dims while disabled, keeps a pressed color over the hover and hides", () => {
  const spec = { name: "sampleTool", family: "card", summary: "a tool", element: "name", role: "button",
    params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "tip", kind: "text", optional: true, into: ["title"] },
      { name: "icon", kind: "icon" }, { name: "item", kind: "item" }, { name: "pressed", kind: "flag" }, { name: "disabled", kind: "flag" }],
    parts: { kind: "button", text: "label", icon: "icon" },
    look: { icon: { size: "card-icon", stroke: "icon", width: "card-button", height: "card-button", half: "card-act-half-opacity" }, radius: "r-2", color: "muted", hidden: true },
    states: [{ state: "pressed", look: { color: "focus" }, over: "hover" }, { state: "hover", look: { color: "fg", background: "inset" } },
      { state: "disabled", look: { opacity: "disabled-opacity", cursor: "not-allowed" } }],
    behaviors: ["press"], targets: { page: { class: "sample-tool" } } };
  const [tool] = readSpec({ components: [spec] }, DECLARATION);
  const page = writerOf("page", 1)(tool);
  assert.match(page, /button\.sample-tool\[hidden\]\{display:none\}/);
  assert.match(page, /button\.sample-tool:disabled\{opacity:var\(--disabled-opacity\);cursor:not-allowed\}/);
  assert.match(page, /button\.sample-tool:hover:not\(:disabled\)\{color:var\(--fg\);background:var\(--inset\)\}\nbutton\.sample-tool\[aria-pressed="true"\]:hover\{color:var\(--focus\)\}/);
  assert.match(page, /button\.sample-tool \.half\{fill:currentColor;stroke:none;opacity:var\(--card-act-half-opacity\)\}/);
  assert.match(writerOf("page")(tool), /el\.title = tip \|\| label;/);
  const go = writerOf("mygo")(tool);
  assert.match(go, /if disabled \{\n\t\tbutton\.Opacity\(float32\(s\.options\.Declared\.ChromeNumber\("disabled-opacity", ""\)\)\)\.Cursor\(ui\.CursorNotAllowed\)\n\t\}/);
  assert.match(go, /if button\.Hovered\(\) && !disabled \{[^}]*\}\n\tif pressed \{\n\t\tcolor = s\.palette\.Focus\n\t\}\n\tbutton\.Children/);
  assert.match(go, /s\.halfIcon\(icon, "icon", "card-act-half-opacity"\)/);
  assert.match(go, /tooltip := label\n\tif tip != "" \{/);
  const rust = rustTokens(writerOf("gpuikit")(tool));
  assert.match(rust, /letcolor=ifself\.pressed\{self\.look\.palette\.focus\}elseifhover\{self\.look\.palette\.fg\}/);
  assert.match(rust, /\.head\("icon"\)/);
  assert.match(rust, /\.when\(self\.disabled,\|button\|\{button\.opacity\(declarations\(\)\.number\("disabled-opacity"\)\)\.cursor_not_allowed\(\)\}\)/);
  assert.match(rust, /\.tipped\(ifself\.tip\.is_empty\(\)\{self\.label\.clone\(\)\}else\{self\.tip\.clone\(\)\},self\.look\.look\(\)\)/);
  const refused = (change, pattern) => assert.throws(() => readSpec({ components: [{ ...spec, ...change }] }, DECLARATION), pattern);
  refused({ look: { ...spec.look, icon: { ...spec.look.icon, half: "card-icon" } } }, /the look icon half card-icon is no chrome ratio/);
  refused({ states: [{ state: "hover", look: { color: "fg" }, over: "hover" }, spec.states[0], spec.states[2]] }, /the state hover over hover is no colored flag state/);
  refused({ look: { ...spec.look, hidden: 1 } }, /the look hidden is not true/);
});

test("a row of the look hidden keeps its hidden attribute over its display on the page", () => {
  const spec = { name: "sampleState", family: "card", summary: "a state", element: null, role: null,
    params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" },
    look: { align: "center", hidden: true }, states: [], behaviors: [], targets: { page: { class: "sample-state" } } };
  const [state] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page", 1)(state), /^\.sample-state\[hidden\]\{display:none\}$/m);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, hidden: false } }] }, DECLARATION), /the look hidden of a row is not true/);
});

test("a rename commits on Enter and on the loss of the focus and cancels on Escape in its hosts", () => {
  const spec = { name: "sampleRename", family: "card", summary: "a rename", element: "name", role: "textbox",
    params: [{ name: "name", kind: "element" }, { name: "value", kind: "text" }], parts: { kind: "rename", value: "value" },
    look: { height: "bar-tab-root-h", width: "bar-tab-root-w", padX: "bar-tab-root-pad", border: "focus", radius: "r-2", background: "bg", color: "fg",
      text: "text-control", selection: "focus", selectionMix: "rename-selection-mix", grow: { start: "tab-pad-x", text: "text-small" } },
    states: [], behaviors: [], targets: { page: { class: "sample-rename", grow: "sample-rename--grow" } } };
  const [rename] = readSpec({ components: [spec] }, DECLARATION);
  const factory = writerOf("page")(rename);
  assert.match(factory, /if \(event\.key === "Enter"\) commit\(\);/);
  assert.match(factory, /else if \(event\.key === "Escape"\) cancel\(\);/);
  assert.match(factory, /el\.addEventListener\("focusout", \(\) => commit\(\)\);/);
  const page = writerOf("page", 1)(rename);
  assert.match(page, /\.sample-rename::selection\{background:color-mix\(in srgb,var\(--focus\) var\(--rename-selection-mix\),var\(--bg\)\)/);
  assert.match(page, /\.sample-rename--grow\{flex:1 1 0px;min-width:0;width:auto;font-size:var\(--text-small\);margin-left:calc\(var\(--tab-pad-x\) - var\(--bw\) - var\(--bar-tab-root-pad\)\)\}/);
  assert.match(writerOf("mygo")(rename), /event\.Key != ui\.KeyEscape[\s\S]*cancel\(\)/);
  const rust = rustTokens(writerOf("gpuikit")(rename));
  assert.match(rust, /InputEvent::PressEnter\{\.\.\}\|InputEvent::Blur=>/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, radius: "r-3" } }] }, DECLARATION), /the look radius of a rename is r-2/);
});

test("a chip is the button of a tab of a bar with its close control over its end, inside the scope of its strip", () => {
  const close = { name: "sampleClose", family: "card", summary: "a close", element: "name", role: "button", behaviors: ["press"],
    params: [{ name: "name", kind: "element" }], parts: { kind: "chipClose" }, look: { gap: "bar-tab-gap", padX: "bar-tab-x-pad", opacity: "bar-tab-x-opacity" },
    states: [], targets: { page: { class: "sample-x", scope: "sample-strip" } } };
  const chip = { name: "sampleChip", family: "card", summary: "a chip", element: "name", role: "button", behaviors: ["press"],
    params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "on", kind: "flag" }], parts: { kind: "chip", text: "text", on: "on", close: "sampleClose" },
    look: { height: "space-tab-h", pad: "space-tab-pad", gap: "bar-tab-gap", radius: "bar-tab-radius", maxWidth: "bar-tab-max-w", color: "fg3", on: { color: "fg", fill: "acc-soft" }, hover: "chip" },
    states: [], targets: { page: { class: "sample-chip", scope: "sample-strip", name: "sample-chip__name" } } };
  const [tab, x] = readSpec({ components: [chip, close] }, DECLARATION);
  const page = writerOf("page", 1)(tab);
  assert.match(page, /^\.sample-strip \.sample-chip\[data-on=true\]\{background:var\(--acc-soft\);color:var\(--fg\)\}$/m);
  assert.match(writerOf("page", 1)(x), /^\.sample-strip \.sample-x:hover\{opacity:var\(--opaque\)\}$/m);
  assert.match(writerOf("mygo")(tab), /s\.sampleClose\(c, close\(\), color, size, high, pad\)/);
  assert.match(rustTokens(writerOf("gpuikit")(tab)), /close:Option<SampleClose>/);
  assert.match(rustTokens(writerOf("gpuikit")(x)), /cx\.stop_propagation\(\);press\(window,cx\)/);
  assert.throws(() => readSpec({ components: [{ ...chip, parts: { ...chip.parts, close: "nothing" } }, close] }, DECLARATION), /its close nothing is no chipClose/);
});

test("a gutter pads the stage by the gap less its line and puts the plane at the gap, at the line at the seam", () => {
  const spec = { name: "sampleGutter", family: "card", summary: "a gutter", element: null, role: null, params: [], parts: { kind: "gutter" },
    look: { gap: "half-gap" }, states: [], behaviors: [], targets: { page: { class: "sample-plane", stage: "sample-stage" } } };
  const [gutter] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page", 1)(gutter), /^\.sample-stage\{--stage-pad:calc\(var\(--half-gap\) \+ var\(--half-gap\) - var\(--bw\)\);/m);
  assert.match(writerOf("mygo")(gutter), /if s\.palette\.Seam\(\) \{\n\t\treturn s\.palette\.BorderWidth\n\t\}\n\treturn s\.palette\.Gap/);
  assert.match(rustTokens(writerOf("gpuikit")(gutter)), /0\.=>f32::from\(palette\.bw\),gap=>gap\}/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { gap: "gap" } }] }, DECLARATION), /the look gap of a gutter is half-gap/);
});

test("a frame boxes a content card in its border and rings its focus, by the outline at the seam", () => {
  const spec = { name: "sampleFrame", family: "card", summary: "a frame", element: null, role: null, params: [], parts: { kind: "frame" },
    look: { fill: "card", edge: "edge", focus: "focus", rows: ["head-h", "foot-h"] }, states: [], behaviors: [], targets: { page: { class: "sample-card", focused: "focused" } } };
  const [frame] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page", 1)(frame), /^:root\[data-seam=line\]\[data-focus-ind=border\] \.sample-card\[data-focused=true\]\{outline:var\(--bw\) solid var\(--focus\)\}$/m);
  assert.match(writerOf("mygo")(frame), /if !s\.palette\.Seam\(\) \{\n\t\treturn\n\t\}/);
  assert.match(rustTokens(writerOf("gpuikit")(frame)), /border:ifseam\{px\(0\.\)\}else\{palette\.bw\}/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, rows: ["head-h"] } }] }, DECLARATION), /the look rows of a frame/);
});

test("a tab of a card head takes its colors in front, under the pointer and at rest, and draws no focus of its card", () => {
  // Only the card shows the focus: the tab in front is the design .tab.on of Main.dc.html, the fill bg and a border of the theme width
  // in rule inside the tab, on every card (F2177-1, which supersedes F1798-405).
  const spec = { name: "sampleTab", family: "card", summary: "a tab", element: null, role: null, params: [], parts: { kind: "tab", close: "cardTabClose" },
    look: { color: "fg2", hover: "fg", on: { color: "fg", fill: "bg", border: "rule" }, padY: "tab-pad-y", padX: "tab-pad-x", gap: "tab-gap",
      radius: "r-2", maxWidth: "tab-max-w", text: "card-tab-at-base", dragging: "tab-dragging-opacity" },
    states: [], behaviors: [], targets: { page: { class: "sample-tab", name: "sample-tab__name", card: "sample-card" } } };
  const [tab] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page", 1)(tab), /^\.sample-tab\[data-active=true\]\{color:var\(--fg\);background:var\(--bg\);box-shadow:inset 0 0 0 var\(--bw\) var\(--rule\)\}$/m);
  assert.doesNotMatch(writerOf("page", 1)(tab), /data-focused|var\(--focus\)/);
  assert.doesNotMatch(writerOf("mygo")(tab), /s\.focused|palette\.Focus/);
  assert.match(writerOf("mygo")(tab), /if look\.filled \{\n\t+ui\.Box\(c\)\.Absolute\(\)\.Left\(0\)\.Top\(0\)\.Fill\(\)\.Radius\(look\.radius\)\.Border\(s\.palette\.BorderWidth, look\.border\)/);
  assert.match(writerOf("mygo")(tab), /border: s\.palette\.Rule, filled: true/);
  assert.doesNotMatch(rustTokens(writerOf("gpuikit")(tab)), /focused|\.focus\b|"ring"/);
  // The border lies over the tab, as the inset shadow of the page, so it takes no room from the name.
  assert.match(rustTokens(writerOf("gpuikit")(tab)), /\.when\(self\.on,\|tab\|tab\.bg\(p\.bg\)\)/);
  assert.match(rustTokens(writerOf("gpuikit")(tab)), /\.when\(self\.on,\|tab\|\{tab\.child\(div\(\)\.absolute\(\)\.top_0\(\)\.left_0\(\)\.size_full\(\)\.rounded\(radius\)\.border\(p\.bw\)\.border_color\(p\.rule\),?\)\}\)/);
  assert.match(writerOf("mygo")(tab), /case hovered:\n\t\treturn s\.palette\.Fg\n\t\}\n\treturn s\.palette\.Fg2/);
  assert.match(rustTokens(writerOf("gpuikit")(tab)), /letcolor=ifself\.on\{p\.fg\}elseifhover\{p\.fg\}else\{p\.fg2\};/);
  // The close stands the gap of the look after the title, as the page lays the tab out with gap (.tab gap:var(--tab-gap)) and the width
  // of the tab that the fold reads counts it (F1987-58.14).
  assert.match(rustTokens(writerOf("gpuikit")(tab)), /\.children\(closing\.map\(\|close\|\{?div\(\)\.flex_none\(\)\.ml\(d\.length\("tab-gap"\)\)\.child\(close\)\}?\)\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, radius: "r-3" } }] }, DECLARATION), /the look radius of a tab is r-2/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, focus: "focus" } }] }, DECLARATION), /focus/);
});

test("frame, group and head components create their tagged page elements", () => {
  const tags = { cardFrame: "article", cardHead: "header", groupCard: "section", groupHead: "header" };
  const components = repositorySpec().filter((component) => Object.hasOwn(tags, component.name))
    .map((component) => ({ ...component, targets: { ...component.targets, page: { ...component.targets.page, tag: tags[component.name] } } }));
  for (const component of components) {
    const page = writerOf("page")(component);
    assert.match(page, new RegExp(`export function ${component.name}Element\\(doc\\b`));
    assert.match(page, new RegExp(`doc\\.createElement\\("${tags[component.name]}"\\)`));
  }
});


test("plugin captions reuse the generated controls caption", () => {
  const source = read("packages/workbench/components-plugins.js");
  assert.match(source, /formCaption\(document, \{ text \}\)/);
  assert.doesNotMatch(source, /export function plugCaption[\s\S]*?element\("p", "set-caption"/);
});

test("a named icon declares its page inline layout", () => {
  const activity = repositorySpec().find((component) => component.name === "activityIcon");
  const component = { ...activity, look: { ...activity.look, display: "inline-grid" } };
  const output = writerOf("page", 1)(component);
  assert.match(output, /\.activity\{[^}]*display:inline-grid;/);
  assert.throws(() => readSpec({ components: [{ ...component, look: { ...component.look, display: "block" } }] }, DECLARATION), /display block is not inline-flex or inline-grid/);
});



test("sidebarCard selection none is emitted by shared page, mygo and gpuikit looks", () => {
  const sidebar = repositorySpec().find((component) => component.name === "sidebarCard");
  const component = { ...sidebar, look: { ...sidebar.look, shrink: "both", selection: "none" } };
  assert.match(writerOf("page", 1)(component), /\.card-sidebar\{[^}]*user-select:none[^}]*min-width:0[^}]*min-height:0/);
  assert.match(writerOf("mygo")(component), /\.Unselectable\(\)/);
  assert.doesNotMatch(rustTokens(writerOf("gpuikit")(component)), /\.selectable\(/);
});
test("a group card fills its body by its level and fades the focus mark of its frame by the levels up to the focused card", () => {
  const spec = { name: "sampleGroup", family: "card", summary: "a group", element: null, role: null, params: [], parts: { kind: "group" },
    look: { head: "card", line: { gap: "edge", seam: "rule" }, body: { of: "bg", into: "card", fade: "group-fill-fade" }, frame: "edge", owned: "rail", focus: "focus", focusFade: "group-focus-fade" },
    states: [], behaviors: [], targets: { page: { class: "sample-group", focus: "sample-focus" } } };
  const [group] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page", 1)(group), /\.sample-group\[data-owned=true\]::after\{border-color:var\(--rail\)\}/);
  assert.match(writerOf("mygo")(group), /return mixed\(s\.palette\.Focus, s\.palette\.Edge, float32\(math\.Pow\(float64\(s\.metrics\.groupFocusFade\), float64\(\*d\)\)\)\)/);
  assert.match(rustTokens(writerOf("gpuikit")(group)), /mix\(palette\.focus,fade\.powi\(depth\),palette\.edge\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, frame: "fg" } }] }, DECLARATION), /none of the group tokens/);
});



test("a head is the row of a content card with its line, its dot first and the stages of its fold", () => {
  const spec = { name: "sampleHead", family: "card", summary: "a head", element: null, role: null, params: [], parts: { kind: "head", dot: "cardHeadDot" },
    look: { pad: "card-head-pad", gap: "card-head-gap", line: "line" }, states: [], behaviors: [], targets: { page: { class: "sample-head", card: "sample-card" } } };
  const [head] = readSpec({ components: [spec] }, DECLARATION);
  assert.match(writerOf("page", 1)(head), /^\.sample-head\[data-fit=ham\] \.sample-head__tabs\{display:none\}$/m);
  assert.match(writerOf("mygo")(head), /BorderColor\(s\.palette\.Line\)/);
  assert.match(rustTokens(writerOf("gpuikit")(head)), /\.child\(CardHeadDot::new\(head_dot_look\(look\)\)\)/);
  assert.throws(() => readSpec({ components: [{ ...spec, look: { ...spec.look, line: "nothing" } }] }, DECLARATION), /the look line nothing is no theme token/);
});

// A generated gpuikit block never stops a frame: it calls no unwrap, expect, panic or unreachable on data of a spec or a state, as the
// reads of the declarations fall back with an error record (docs/spec/hosts.md#gpuikit-component-set).
test("the generated gpuikit blocks call no unwrap, expect, panic or unreachable", () => {
  const folder = fileURLToPath(new URL("../../packages/workbench-gpuikit/src/", import.meta.url));
  const found = [];
  let blocks = 0;
  for (const file of readdirSync(folder).filter((name) => name.endsWith(".rs"))) {
    const text = readFileSync(join(folder, file), "utf8");
    const lines = text.split("\n");
    for (const [name, { start, end }] of blocksOf(text, file)) {
      blocks += 1;
      lines.slice(start, end).forEach((line, index) => {
        if (/\.unwrap\(\)|\.expect\(|\bpanic!|\bunreachable!/.test(line.replace(/\/\/.*$/, ""))) found.push(`${file}:${start + index + 1} (${name}): ${line.trim()}`);
      });
    }
  }
  assert.ok(blocks > 0, "the gpuikit sources hold generated blocks");
  assert.deepEqual(found, []);
});

// F2083: the chips and the tab of a card head declare the command of their press in every host: the page binds it on the chip, mygo
// presses it through its binder, and gpuikit holds it as data, lists the control of the chip and makes the press from it (F1987-34.36).
test("the chips and the card tab declare the command of their press in every host", () => {
  const missing = [];
  for (const name of ["spaceTab", "cardTab", "projectTab", "projectColumnTab"]) {
    const rust = writerOf("gpuikit")(repositorySpec().find((component) => component.name === name));
    assert.match(rust, /activity\.clone\(\),\s+declarations\(\)\.activity_name\(&activity\)\.to_string\(\),/,
      `${name}: the activity label reads the activity after passing a clone to ActivityIcon`);
    for (const line of ["    commands: crate::settings_controls::Gestures,", "    pub fn command(mut self, command: crate::settings_controls::Command) -> Self {",
      "    pub fn controls(&self) -> Vec<crate::settings_controls::Control> {", "        control.command = self.commands.press().cloned();", "        if self.press.is_none() {"]) {
      if (!rust.includes(line)) missing.push(`${name}: ${line.trim()}`);
    }
  }
  const page = read("packages/workbench/bar-tabs.js");
  if (!page.includes("bind(el, pick.command, pick.params);")) missing.push("page: the chip binds its command");
  const mygo = ["components_spaces.go", "chrome.go", "cards.go"].map((file) => read(`packages/workbench-mygo/src/${file}`)).join("\n")
    + read("packages/workbench-mygo/src/components_cards.go");
  for (const command of ["core.space.activate", "core.project.activate", "core.tab.select"]) {
    if (!new RegExp(`s\\.binder\\.Press\\(c, "[^"]+", "${command.replaceAll(".", "\\.")}"`).test(mygo)) missing.push(`mygo: ${command}`);
  }
  const gpuikit = ["cards.rs", "chrome.rs"].map((file) => read(`packages/workbench-gpuikit/src/${file}`)).join("\n");
  for (const command of ["core.space.activate", "core.project.activate", "core.tab.select"]) {
    // The formatter may break the call after its open parenthesis.
    if (!new RegExp(`\\.command\\(\\s*Command::new\\(\\s*"${command.replaceAll(".", "\\.")}"`).test(gpuikit)) missing.push(`gpuikit: .command(Command::new("${command}"`);
    if (gpuikit.includes(`.on_press(draw.press("${command}"`)) missing.push(`gpuikit: on_press of ${command}`);
  }
  assert.deepEqual(missing, []);
});

// The icon of an activity is a named icon of a table (F1987-34.37): the image of its element name and item, its label as its name and
// its tooltip, at the share activity-icon-em of the text of its holder, in the color of its activity, in every host.
test("activityIcon is a named icon of a table of its activity in every host", () => {
  const component = repositorySpec().find((each) => each.name === "activityIcon");
  assert.ok(component, "the spec has no activityIcon");
  const page = writerOf("page")(component);
  for (const line of ['el.setAttribute("role", "img");', "el.dataset.expose = name;", 'el.setAttribute("aria-label", label);', "el.title = label;"]) {
    assert.ok(page.includes(line), `page: ${line}`);
  }
  const rules = writerOf("page", 1)(component);
  for (const rule of [".activity{", "width:var(--activity-icon-em)", "font-size:var(--activity-text)", ".tab .activity{--activity-text:var(--text-small);--activity-holder-gap:var(--tab-gap)}",
    '.activity[data-activity="failed"]{color:var(--fail)}']) {
    assert.ok(rules.includes(rule), `page rules: ${rule} in ${rules}`);
  }
  const go = writerOf("mygo")(component);
  for (const line of ["func (s *Shell) activityIcon(c *ui.Context, name, item, activity, label string, text float32) ui.Element {", ".Role(ui.RoleImage).Label(label).Tooltip(label)", "s.binder.Name(c, name, item)"]) {
    assert.ok(go.includes(line), `mygo: ${line}`);
  }
  const rust = writerOf("gpuikit")(component);
  for (const line of ["pub struct ActivityIcon {", ".role(\"img\")", ".tipped(", "activity_mark(self.text)"]) assert.ok(rust.includes(line), `gpuikit: ${line}`);
});
// A component whose part holds children takes them through the builders children and child of its generated impl, as its ParentElement
// does, so a page passes children without a hand impl beside the generated block (F1987-45.16).
test("every gpuikit component that holds children has its children and child builders in its generated impl", () => {
  const sources = readdirSync(join(REPOSITORY, "packages/workbench-gpuikit/src")).filter((name) => /^components_.*\.rs$/.test(name));
  const builders = /pub fn children\(mut self, children: impl IntoIterator[\s\S]*?pub fn child\(mut self, child: impl IntoElement\)/;
  const misses = [];
  for (const file of sources) {
    const text = read(`packages/workbench-gpuikit/src/${file}`);
    const spans = [];
    for (const begin of text.matchAll(/^\/\/ generated:begin (\w+)/gm)) {
      const end = text.indexOf(`// generated:end ${begin[1]}\n`, begin.index);
      if (end < 0) misses.push(`${file}: the generated block ${begin[1]} has no end`);
      else spans.push([begin.index, end]);
    }
    const inSpan = (index) => spans.some(([from, to]) => index >= from && index < to);
    const impls = [...text.matchAll(/^impl (\w+) \{\n([\s\S]*?)\n\}\n/gm)].map((match) => ({ type: match[1], index: match.index, body: match[2] }));
    for (const [, type] of text.matchAll(/^impl ParentElement for (\w+) \{/gm)) {
      const index = text.indexOf(`impl ParentElement for ${type} {`);
      if (!inSpan(index)) continue;
      const held = impls.some((block) => block.type === type && inSpan(block.index) && builders.test(block.body));
      if (!held) misses.push(`${file} ${type}: its generated impl holds no children and child builders`);
    }
    for (const block of impls) {
      if (builders.test(block.body) && !inSpan(block.index)) misses.push(`${file} ${block.type}: a hand impl holds the children and child builders outside the generated blocks`);
    }
  }
  assert.deepEqual(misses, []);
});

// The box kind holds one children part at a placed inset in a size, as the plane rail box does: the spec gives the box part of
// planeRail, and each host writes the box from it, so no hand function places the rail (F1987-45.16).
test("the box kind places the children of planeRail in every host, and no hand function places the rail", () => {
  const spec = JSON.parse(read("docs/spec/components/card.json"));
  const box = spec.components.find((component) => component.name === "planeRailBox");
  assert.ok(box, "docs/spec/components/card.json holds no planeRailBox");
  assert.equal(box.parts.kind, "box");
  assert.equal(box.parts.children, "rail");
  assert.deepEqual(box.params.map((param) => param.kind).sort(), ["children", "length", "size"]);
  const rust = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.match(rust, /^pub struct PlaneRailBox \{/m);
  assert.ok(blocksOf(rust, "components_cards.rs").has("planeRailBox"), "the gpuikit box is not in a generated block");
  assert.match(read("packages/workbench/components-card.js"), /export function planeRailBoxApply\(/);
  assert.match(read("packages/workbench-mygo/src/components_cards.go"), /func \(s \*Shell\) planeRailBox\(/);
  const cards = read("packages/workbench-gpuikit/src/cards.rs");
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_cards.rs"), /pub fn plane_rail_box\(/);
  assert.match(cards, /PlaneRailBox::new\(/);
  assert.doesNotMatch(cards, /plane_rail_box\(/);
});

// The keep wrap of a text look draws keep-all on its element in gpuikit, and the surface of the settings tab, whose text names the wrap
// keep, gives it to its subtree: its container draws word_break_keep_all, which its texts inherit (F1987-40).
const keepText = {
  name: "sampleKeepText",
  family: "settings",
  summary: "a sample text that keeps its words whole",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "set-text", wrap: "keep", color: "fg" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-keep-text", reason: "a sample of the keep wrap" } },
};

test("the settings surface container draws word_break_keep_all, which its texts inherit", () => {
  const surface = repositorySpec().find((component) => component.name === "settingsSurface");
  assert.notEqual(surface, undefined);
  const render = generator.TARGETS.find((entry) => entry.target === "gpuikit").write(surface).split("impl RenderOnce for SettingsSurface")[1];
  assert.ok(render, "the surface has a RenderOnce impl");
  assert.match(render, /\.line_height\(gpui_kit::relative\(d\.number\("line-height"\)\)\)\n\s*\.word_break_keep_all\(\)/);
});

test("a text whose look wraps keep draws word_break_keep_all on its element", () => {
  const text = generator.TARGETS.find((entry) => entry.target === "gpuikit").write(readSpec({ components: [keepText] }, DECLARATION)[0]);
  assert.match(text, /\.word_break_keep_all\(\)/);
});

// A press part of an icon states the command that it holds on its element, pressed or disabled, as the page writes data-command on the
// button and an item of a window snapshot carries the command of its element (docs/spec/exposure.md#window-snapshot, F1987-58.16).
test("a gpuikit icon button states the command that it holds", () => {
  const rust = writerOf("gpuikit")(repositorySpec().find((component) => component.name === "cardHeadButton"));
  assert.ok(rustTokens(rust).includes('.text(self.label).held(self.commands.press()).disabled(self.disabled||self.press.is_none());'), rust);
});

// A press button of children states the command that it holds too, as the swatch of a theme runs core.settings.theme from the command of
// its swatch (docs/spec/settings.md#theme, F1987-58.18).
test("a gpuikit button of children states the command that it holds", () => {
  const rust = writerOf("gpuikit")(repositorySpec().find((component) => component.name === "settingsThemeSwatch"));
  assert.ok(rustTokens(rust).includes(".held(self.commands.press()).disabled(self.disabled||self.press.is_none());"), rust);
});

// The rule line of an Order row is the top line of the row itself, inside its set-order-row-h, as every element of the design sizes by
// its border box: the rows are set-order-row-h apart and the first row draws no line (docs/spec/settings.md#order-rows, F1987-63.01).
test("a gpuikit order row draws its top line inside its height and its list draws no line of its own", () => {
  const spec = repositorySpec();
  const row = rustTokens(writerOf("gpuikit")(spec.find((component) => component.name === "settingsOrderRow")));
  assert.ok(row.includes('.h(self.look.length("set-order-row-h"))'), row);
  assert.ok(row.includes(".border_t(self.top_line).border_color(p.rule)"), row);
  const list = rustTokens(writerOf("gpuikit")(spec.find((component) => component.name === "settingsOrderList")));
  assert.ok(!list.includes(".border_t(p.bw).border_color(p.rule)"), list);
});

// The number of an Order row is the design's .c-order-n, an element set-order-n wide, so the text of the number fills its column
// (docs/design/settings-projects-plugins.html .c-order-n, F1987-63.02).
test("the number of a gpuikit order row fills its column", () => {
  const row = rustTokens(writerOf("gpuikit")(repositorySpec().find((component) => component.name === "settingsOrderRow")));
  assert.match(row, /\.w\(self\.look\.length\("set-order-n"\)\)\.flex_none\(\)\.child\(div\(\)[^;]*\.w_full\(\)[^;]*\.test_text\(self\.number\.clone\(\)\)/, row);
});

// A text child of a button of children records the text that it shows, where it paints it, as a text of a row does (F1987-58.09); the
// button records none of its own, so the name of a theme swatch is the line under its preview (F1987-63.03).
test("a gpuikit button of children records its text on the text child that shows it", () => {
  const rust = writerOf("gpuikit")(repositorySpec().find((component) => component.name === "settingsThemeSwatch"));
  const tokens = rustTokens(rust);
  // The text writes its tracking and its line after its size (F1987-73); its weight stays with the button, whose checked state sets it.
  assert.ok(tokens.includes('.text_size(declarations().length("set-text-xs")).letter_spacing(declarations().length("set-text-xs")*declarations().unit("letter-spacing","em"))'
    + '.line_height(self.look.line(declarations().length("set-text-xs"))).child(self.label.clone()).test_text(self.label.clone())'), rust);
  assert.ok(!tokens.includes("TestTextExt::test_text(self.drawn(window,cx),shown)"), rust);
});

test("the document root keeps every word whole on the page, in mygo and in gpuikit (F2152)", () => {
  const chrome = read("packages/workbench-gpuikit/src/components_chrome.rs");
  const block = chrome.slice(chrome.indexOf("// generated:begin documentRoot"), chrome.indexOf("// generated:end documentRoot"));
  assert.match(block, /\.stack_font\(font\)\s*\.word_break_keep_all\(\)/);
  assert.match(read("packages/workbench/app.css"), /body\{[^}]*word-break:keep-all/);
  const go = readdirSync(join(REPOSITORY, "packages/workbench-mygo/src")).filter((f) => f.endsWith(".go")).map((f) => read(`packages/workbench-mygo/src/${f}`)).join("\n");
  assert.match(go, /func \(s \*Shell\) documentRoot\([^)]*\) ui\.Element \{\n\treturn ui\.Column\(c\)[^\n]*\.KeepAll\(\)/);
});

