// The rows of the notice center from the spec (F1987-7.61, docs/spec/notifications.md#notice-center): the head, the label of a group,
// the meta row and the action row of an entry, the side column of an entry, the empty state with its mark, the foot and the space of
// a row are components of docs/spec/components/notice.json in the page, mygo and gpuikit. A row may align its items at its end, as the
// side column holds its time and its close control at the right of the entry.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const ROWS = ["noticeHead", "noticeSpacer", "noticeGroupLabel", "noticeMeta", "noticeEntryActions", "noticeSide", "noticeEmpty", "noticeEmptyMark",
  "noticeFoot"];

const sampleSide = (align) => ({
  name: "sampleSide",
  family: "notice",
  summary: "a sample side column",
  element: null,
  role: null,
  params: [{ name: "items", kind: "children" }],
  parts: { kind: "row", children: "items" },
  look: { direction: "column", align, gap: "toast-gap" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-side" } },
});
const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION)[0];
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const written = (target, component, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write(component);

test("a row aligns its items at its end in every host, and the reader refuses another align", () => {
  const component = readOne(sampleSide("end"));
  assert.equal(typeof component, "object", component);
  assert.match(String(readOne(sampleSide("stretch"))), /the look align stretch is not center, start or end/);
  assert.ok(written("page", component, 1).includes("align-items:flex-end"), written("page", component, 1));
  assert.ok(written("mygo", component).includes(".AlignItems(ui.End)"), written("mygo", component));
  assert.ok(written("gpuikit", component).includes(".items_end()"), written("gpuikit", component));
});

test("the rows of the notice center are components of the spec in every host, and no host draws them by hand", () => {
  const names = JSON.parse(read("docs/spec/components/notice.json")).components.map((component) => component.name);
  for (const name of ROWS) assert.ok(names.includes(name), `notice.json has no ${name}`);
  const css = read("packages/workbench/app.css");
  for (const rule of ["head", "head strong", "spacer", "label", "meta", "actions", "side", "empty", "foot"]) {
    assert.ok(!css.includes(`\n.notice-center__${rule} {`), `app.css draws .notice-center__${rule} by hand`);
  }
  const page = read("packages/workbench/notice-view.js");
  for (const name of ROWS) assert.ok(page.includes(`${name}Element(`), `the page does not draw ${name}`);
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  for (const call of ["s.noticeHead(c,", "s.noticeGroupLabel(c,", "s.noticeMeta(c,", "s.noticeEntryActions(c,", "s.noticeSide(c,", "s.noticeEmpty(c,",
    "s.noticeEmptyMark(c,", "s.noticeFoot(c,"]) assert.ok(go.includes(call), `mygo does not draw ${call}`);
  const goParts = read("packages/workbench-mygo/src/components_notice.go");
  for (const hand of ["func noticeBar(", "func noticeRow(", "func noticeActionRow(", "func noticeFootRow(", "func noticeSideColumn(", "func noticeEmpty("]) {
    assert.ok(!goParts.includes(hand), `mygo keeps ${hand}`);
  }
  const rust = read("packages/workbench-gpuikit/src/screens.rs");
  for (const part of ["NoticeHead::new(", "NoticeSpacer", "NoticeGroupLabel::new(", "NoticeMeta::new(", "NoticeEntryActions::new(", "NoticeSide::new(",
    "NoticeEmpty::new(", "NoticeEmptyMark::new(", "NoticeFoot::new("]) assert.ok(rust.includes(part), `gpuikit does not draw ${part}`);
  const rustParts = read("packages/workbench-gpuikit/src/components_notice.rs");
  for (const hand of ["pub fn notice_spacer(", "pub fn notice_empty(", "pub fn notice_meta_row(", "pub enum Section"]) {
    assert.ok(!rustParts.includes(hand), `gpuikit keeps ${hand}`);
  }
});

// F1987-7.62: the button 지우기 of a group and the button 모두 지우기 of the foot are noticeClearButton and noticeClearAllButton of the spec
// in every host; no host draws them as a text button of its own.
test("the clear buttons of the notice center are noticeClearButton and noticeClearAllButton of the spec in every host", () => {
  const names = JSON.parse(read("docs/spec/components/notice.json")).components.map((component) => component.name);
  for (const name of ["noticeClearButton", "noticeClearAllButton"]) assert.ok(names.includes(name), `notice.json has no ${name}`);
  const css = read("packages/workbench/app.css");
  for (const rule of [".notice-center__label button {", ".notice-center__foot button {"]) assert.ok(!css.includes(rule), `app.css keeps ${rule}`);
  const page = read("packages/workbench/notice-view.js");
  assert.ok(page.includes("noticeClearButtonElement(") && page.includes("noticeClearAllButtonElement("), "the page draws its own clear buttons");
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  assert.ok(go.includes("s.noticeClearButton(c,") && go.includes("s.noticeClearAllButton(c,"), "mygo draws its own clear buttons");
  assert.ok(!read("packages/workbench-mygo/src/components_notice.go").includes("func noticeTextButton("), "mygo keeps noticeTextButton");
  const rust = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(rust.includes("NoticeClearButton::new(") && rust.includes("NoticeClearAllButton::new("), "gpuikit draws its own clear buttons");
  assert.ok(!read("packages/workbench-gpuikit/src/components_notice.rs").includes("pub fn notice_text_button("), "gpuikit keeps notice_text_button");
});

/** Radios of text: no border, radius or background, and a text that follows the size setting by its scale. */
const sampleTextRadios = (change = {}) => ({
  name: "sampleTextRadios",
  family: "notice",
  summary: "sample text radios",
  element: "name",
  role: "radiogroup",
  params: [
    { name: "name", kind: "element" },
    { name: "choice", kind: "element" },
    { name: "options", kind: "options" },
    { name: "now", kind: "value", optional: true },
  ],
  parts: { kind: "radios", options: "options", now: "now", item: { element: "choice", look: { scale: "text-caption-at-base", color: "muted", padding: ["u-0", "notice-filter-pad-x"] },
    states: [{ state: "checked", look: { color: "fg", weight: "weight-strong" } }] } },
  look: { height: "notice-seg-h", padding: ["u-0"], gap: "toast-gap", fixed: true },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-radios" } },
  ...change,
});

test("radios may draw no border, radius or background and a text of a scale in every host, and the reader needs a size or a scale", () => {
  const component = readOne(sampleTextRadios());
  const css = written("page", component, 1);
  assert.match(css, /^\.sample-radios\{display:inline-flex;flex:none;gap:var\(--toast-gap\);box-sizing:border-box;height:var\(--notice-seg-h\);padding-top:0;padding-right:0;padding-bottom:0;padding-left:0\}$/m);
  assert.match(css, /font-size:var\(--text-caption\)/);
  const go = written("mygo", component);
  assert.match(go, /\tsize := s\.textCaption\(\)\n/);
  assert.match(go, /\.AlignItems\(ui\.Stretch\)\n/);
  assert.doesNotMatch(go, /\.Border\(|\.Background\(/);
  const rust = written("gpuikit", component);
  assert.match(rust, /\.text_size\(self\.look\.text\("text-caption-at-base"\)\)/);
  assert.doesNotMatch(rust, /\.border\(p\.bw\)|\.rounded\(d\.length/);
  const { look, ...item } = component.parts.item;
  const { scale, ...rest } = look;
  assert.match(String(readOne(sampleTextRadios({ parts: { ...component.parts, item: { ...item, look: rest } } }))), /the item look needs a size or a scale/);
});

test("the filters of the notice center are noticeFilters and noticeFilterGroup of the spec in every host, and no host draws them by hand", () => {
  const names = JSON.parse(read("docs/spec/components/notice.json")).components.map((component) => component.name);
  for (const name of ["noticeFilters", "noticeFilterGroup"]) assert.ok(names.includes(name), `notice.json has no ${name}`);
  assert.ok(!read("packages/workbench/app.css").includes(".notice-center__filters button"), "app.css draws the filter buttons by hand");
  const page = read("packages/workbench/notice-view.js");
  for (const call of ["noticeFiltersElement(", "noticeFilterGroupElement("]) assert.ok(page.includes(call), `the page does not draw ${call}`);
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  for (const call of ["s.noticeFilters(c,", "s.noticeFilterGroup(c,"]) assert.ok(go.includes(call), `mygo does not draw ${call}`);
  assert.ok(!read("packages/workbench-mygo/src/components_notice.go").includes("func noticeFilterRow("), "mygo keeps noticeFilterRow");
  const rust = read("packages/workbench-gpuikit/src/components_notice.rs");
  for (const hand of ["pub fn notice_bar(", "pub fn notice_filters(", "pub fn notice_filter_look("]) assert.ok(!rust.includes(hand), `gpuikit keeps ${hand}`);
});

// F1987-7.65: the icon buttons of the head of the notice center are noticeHeadButton (read all and close) and noticeSettingsButton (the
// gear) of the spec in every host. The read-all button is disabled while no notice is unread, which a button of an icon draws at an alpha
// step with the cursor not-allowed and without its hover.
const sampleIcon = {
  name: "sampleIcon",
  family: "notice",
  summary: "a sample icon button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "icon", kind: "icon", default: "close" }, { name: "disabled", kind: "flag" }],
  parts: { kind: "button", text: "text", icon: "icon" },
  look: { icon: { size: "notice-glyph", stroke: "icon", width: "notice-icon-box", height: "notice-icon-box" }, radius: "notice-radius-sm", color: "fg2" },
  states: [{ state: "disabled", look: { opacity: "alpha-4", cursor: "not-allowed" } }, { state: "hover", look: { color: "fg", background: "inset" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-icon" } },
};

test("a disabled button of an icon draws an alpha step and the cursor not-allowed in every host", () => {
  const component = readOne(sampleIcon);
  assert.equal(typeof component, "object", component);
  assert.match(written("page", component, 1), /button\.sample-icon:disabled\{opacity:var\(--alpha-4\);cursor:not-allowed\}/);
  const go = written("mygo", component);
  assert.match(go, /if disabled \{\n\t\tbutton\.Opacity\([^\n]*alpha-4[^\n]*\)\.Cursor\(ui\.CursorNotAllowed\)/);
  const rust = written("gpuikit", component);
  assert.match(rust, /\.when\(self\.disabled, \|button\| \{\n\s+button\n\s+\.opacity\(self\.look\.opacity\("alpha-4"\)\)\n\s+\.cursor_not_allowed\(\)\n\s+\}\)/);
});

test("the icon buttons of the head of the notice center are noticeHeadButton and noticeSettingsButton of the spec in every host", () => {
  const names = JSON.parse(read("docs/spec/components/notice.json")).components.map((component) => component.name);
  for (const name of ["noticeHeadButton", "noticeSettingsButton"]) assert.ok(names.includes(name), `notice.json has no ${name}`);
  const css = read("packages/workbench/app.css");
  for (const rule of [".notice-center__head button,", ".notice-center__read:disabled {", ".notice-center__settings svg {"]) assert.ok(!css.includes(rule), `app.css keeps ${rule}`);
  const page = read("packages/workbench/notice-view.js");
  assert.ok(page.includes("noticeHeadButtonElement(") && page.includes("noticeSettingsButtonElement("), "the page draws its own head buttons");
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  assert.ok(go.includes("s.noticeHeadButton(c,") && go.includes("s.noticeSettingsButton(c,"), "mygo draws its own head buttons");
  const goParts = read("packages/workbench-mygo/src/components_notice.go");
  for (const hand of ["func noticeHeadButton(", "func noticeReadIcon("]) assert.ok(!goParts.includes(hand), `mygo keeps ${hand}`);
  const rust = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(rust.includes("NoticeHeadButton::new(") && rust.includes("NoticeSettingsButton::new("), "gpuikit draws its own head buttons");
  const rustParts = read("packages/workbench-gpuikit/src/components_notice.rs");
  for (const hand of ["pub fn notice_head_button(", "pub struct HeadButton"]) assert.ok(!rustParts.includes(hand), `gpuikit keeps ${hand}`);
});

// F1987-7.66: the close control of an entry of the notice center is noticeRemove of the spec in every host: the close icon at
// notice-glyph in muted, fg under the pointer, labelled with the title of the entry and 지우기. It shows in every host; the page no longer
// hides it until the pointer is over the entry, which kept a key press and a touch from finding it.
test("the close control of an entry of the notice center is noticeRemove of the spec in every host", () => {
  const names = JSON.parse(read("docs/spec/components/notice.json")).components.map((component) => component.name);
  assert.ok(names.includes("noticeRemove"), "notice.json has no noticeRemove");
  const css = read("packages/workbench/app.css");
  for (const rule of [".notice-center__remove {", ".notice-center__entry:hover .notice-center__remove", ".notice-center__remove svg {"]) assert.ok(!css.includes(rule), `app.css keeps ${rule}`);
  assert.ok(read("packages/workbench/notice-view.js").includes("noticeRemoveElement("), "the page draws its own close control of an entry");
  assert.ok(read("packages/workbench-mygo/src/notice_center_draw.go").includes("s.noticeRemove(c,"), "mygo draws its own close control of an entry");
  assert.ok(!read("packages/workbench-mygo/src/components_notice.go").includes("func noticeRemove("), "mygo keeps noticeRemove by hand");
  const rust = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(rust.includes("NoticeRemove::new("), "gpuikit draws its own close control of an entry");
  for (const declaration of ["packages/workbench/workbench.json", "packages/workbench-mygo/src/workbench.json", "packages/workbench-gpuikit/src/workbench.json"]) {
    assert.equal(JSON.parse(read(declaration)).chrome["notice-remove-shown-opacity"], undefined, `${declaration} keeps notice-remove-shown-opacity`);
  }
});

// F1987-7.67: the mark of an entry of the notice center is noticeEntryMark of the spec in every host: the glyph of its kind at
// notice-glyph in the tone of its kind (focus for info and progress), turning while the entry is in progress. The hosts drew info in rail
// (the page, gpuikit) or focus (mygo); every host now draws focus, as a toast does.
test("the mark of an entry of the notice center is noticeEntryMark of the spec in every host", () => {
  const spec = JSON.parse(read("docs/spec/components/notice.json")).components.find((component) => component.name === "noticeEntryMark");
  assert.ok(spec, "notice.json has no noticeEntryMark");
  assert.equal(spec.params.find((param) => param.name === "kind")?.default, "focus");
  const css = read("packages/workbench/app.css");
  for (const rule of [".notice-center__mark {", '.notice-center__entry[data-kind="error"] .notice-center__mark {']) assert.ok(!css.includes(rule), `app.css keeps ${rule}`);
  assert.ok(read("packages/workbench/notice-view.js").includes("noticeEntryMarkElement("), "the page draws its own mark of an entry");
  assert.ok(!read("packages/workbench/components-notice.js").includes("export function noticeCenterMark("), "the page keeps noticeCenterMark");
  assert.ok(read("packages/workbench-mygo/src/notice_center_draw.go").includes("s.noticeEntryMark("), "mygo draws its own mark of an entry");
  assert.ok(read("packages/workbench-gpuikit/src/screens.rs").includes("NoticeEntryMark::new("), "gpuikit draws its own mark of an entry");
});

// F1987-7.68: a group of the notice center and the body of an entry are noticeGroup and noticeEntryBody of the spec in every host: columns
// without a gap, since the label of a group, the rule of an entry and the rows of a body hold their own space, as the page draws them;
// mygo and gpuikit put toast-gap between them too, and gpuikit drew the groups as one flat list with a clear button on the progress group.
test("a group of the notice center and the body of an entry are noticeGroup and noticeEntryBody of the spec in every host", () => {
  const components = JSON.parse(read("docs/spec/components/notice.json")).components;
  for (const name of ["noticeGroup", "noticeEntryBody"]) {
    const component = components.find((each) => each.name === name);
    assert.ok(component, `notice.json has no ${name}`);
    assert.equal(component.look.gap, undefined, `${name} has a gap`);
  }
  const js = read("packages/workbench/components-notice.js");
  for (const hand of ["export function noticeCenterGroup(", "export function noticeCenterBody("]) assert.ok(!js.includes(hand), `the page keeps ${hand}`);
  const page = read("packages/workbench/notice-view.js");
  assert.ok(page.includes("noticeGroupElement(") && page.includes("noticeEntryBodyElement("), "the page draws its own groups and bodies");
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  assert.ok(go.includes("s.noticeGroup(c,") && go.includes("s.noticeEntryBody(c,"), "mygo draws its own groups and bodies");
  assert.ok(!read("packages/workbench-mygo/src/components_notice.go").includes("func noticeColumn("), "mygo keeps noticeColumn");
  const rust = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(rust.includes("NoticeGroup::new(") && rust.includes("NoticeEntryBody::new("), "gpuikit draws its own groups and bodies");
  assert.ok(!read("packages/workbench-gpuikit/src/components_notice.rs").includes("pub fn notice_column("), "gpuikit keeps notice_column");
});

// F1987-9.00: the parts of the status line of a card notice are components of the spec in every host: the mark of the kind
// (noticeCardMark, the icon of the kind as the line reads `● <title> · <text> · [<action>] · ×`), the tab name and title
// (noticeCardTitle), the text (noticeCardText), the middot between them (noticeCardSeparator), the first action (noticeCardAction) and the
// close control (noticeCardClose), in the caption of the card status line. The page drew a dot of notice-dot-size and the text × as its
// close, mygo a framed button for the action and one text of title and text, gpuikit the action in rail and the close of a toast.
test("the parts of the status line of a card notice are components of the spec in every host", () => {
  const components = JSON.parse(read("docs/spec/components/notice.json")).components;
  const of = (name) => {
    const component = components.find((each) => each.name === name);
    assert.ok(component, `notice.json has no ${name}`);
    return component;
  };
  assert.equal(of("noticeCardMark").parts.kind, "mark");
  assert.equal(of("noticeCardMark").look.size, "notice-glyph");
  for (const name of ["noticeCardTitle", "noticeCardText", "noticeCardSeparator"]) assert.equal(of(name).look.scale, "text-caption-at-base", name);
  assert.equal(of("noticeCardText").look.color, "muted");
  assert.equal(of("noticeCardAction").look.color, "focus");
  assert.equal(of("noticeCardClose").params.find((param) => param.name === "icon").default, "close");
  const js = read("packages/workbench/components-notice.js");
  for (const hand of ["export function noticeDot(", "export function noticeTab(", "export function noticeTitle(", "export function noticeText(",
    "export function noticeSeparator("]) assert.ok(!js.includes(hand), `the page keeps ${hand}`);
  const css = read("packages/workbench/app.css");
  for (const rule of [".notice-line__dot", ".notice-line__text {", ".notice-line__action, .notice-line__close"]) assert.ok(!css.includes(rule), `the page keeps ${rule}`);
  const page = read("packages/workbench/notice-view.js");
  for (const call of ["noticeCardMarkElement(", "noticeCardTitleElement(", "noticeCardTextElement(", "noticeCardSeparatorElement(",
    "noticeCardActionElement(", "noticeCardCloseElement("]) assert.ok(page.includes(call), `the page does not call ${call}`);
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  for (const call of ["s.noticeCardMark(", "s.noticeCardTitle(", "s.noticeCardText(", "s.noticeCardSeparator(", "s.noticeCardAction(",
    "s.noticeCardClose("]) assert.ok(go.includes(call), `mygo does not call ${call}`);
  const goHand = read("packages/workbench-mygo/src/components_notice.go");
  for (const hand of ["func noticeCardTitle(", "func noticeCloseButton(", "func noticeCloseIcon("]) assert.ok(!goHand.includes(hand), `mygo keeps ${hand}`);
  const rust = read("packages/workbench-gpuikit/src/cards.rs");
  for (const call of ["NoticeCardMark::new(", "NoticeCardTitle::new(", "NoticeCardText::new(", "NoticeCardSeparator::new(", "NoticeCardAction::new(",
    "NoticeCardClose::new("]) assert.ok(rust.includes(call), `gpuikit does not call ${call}`);
  const rustHand = read("packages/workbench-gpuikit/src/components_notice.rs");
  for (const hand of ["pub fn notice_action(", "pub fn notice_button_look(", "pub fn notice_icon("]) assert.ok(!rustHand.includes(hand), `gpuikit keeps ${hand}`);
});

// F1987-10.00: the status line of a card notice is noticeCardLine of the spec in every host: a row of the element core.card.notice keyed
// by its card, whose background is the light tone of its kind (warn for a warning, no for an error, at notice-tone-mix; none otherwise)
// and whose role is alert for an error and status for the other kinds. The page tinted a warning with no and keyed no card, mygo and
// gpuikit gave an error the role status, and gpuikit keyed no card.
const sampleLine = (fields = {}) => ({
  name: "sampleLine",
  family: "notice",
  summary: "a sample status line",
  element: "name",
  role: "status",
  params: [{ name: "name", kind: "element" }, { name: "card", kind: "item" }, { name: "label", kind: "text" },
    { name: "kind", kind: "tone", tones: { warning: { alpha: "notice-tone-mix", of: "warn" }, error: { alpha: "notice-tone-mix", of: "no" } }, default: null },
    { name: "items", kind: "children" }],
  parts: { kind: "row", children: "items", label: "label", alert: "error" },
  look: { height: "notice-line-h", padX: "notice-line-gap", gap: "notice-line-gap", align: "center", background: "kind" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-line" } },
  ...fields,
});

test("a row takes an item, a background of a tone of no default fill and the role alert for one value of that tone in every host", () => {
  const component = readOne(sampleLine());
  assert.equal(typeof component, "object", component);
  assert.match(String(readOne(sampleLine({ parts: { kind: "row", children: "items", label: "label", alert: "fatal" } }))),
    /the alert fatal is no value of the tone kind/);
  const factory = written("page", component, 0);
  assert.ok(factory.includes('root.setAttribute("role", kind === "error" ? "alert" : "status");'), factory);
  assert.ok(factory.includes("if (kind !== null) root.dataset.kind = kind;"), factory);
  const css = written("page", component, 1);
  assert.ok(!/\.sample-line\{[^}]*background/.test(css), css);
  assert.ok(css.includes('.sample-line[data-kind="warning"]{background:color-mix(in srgb, var(--warn) var(--notice-tone-mix), transparent)}'), css);
  assert.ok(css.includes('.sample-line[data-kind="error"]{background:color-mix(in srgb, var(--no) var(--notice-tone-mix), transparent)}'), css);
  const go = written("mygo", component);
  assert.ok(go.includes("s.binder.Name(c, name, card)"), go);
  assert.ok(go.includes('case "warning":') && go.includes("faded(s.palette.Warn, s.chromePercent(\"notice-tone-mix\"))"), go);
  assert.ok(go.includes('if kind == "error" {') && go.includes("row.Role(ui.RoleAlert)"), go);
  const rust = written("gpuikit", component);
  assert.ok(rust.includes('ElementId::Name(format!("{}/{}", self.name, self.card).into())'), rust);
  assert.ok(rust.includes('let role = if self.kind.as_ref() == "error" {\n            "alert"\n        } else {\n            "status"\n        };'), rust);
  assert.ok(rust.includes(".role(role)"), rust);
  assert.ok(rust.includes('"warning" => Some(') && rust.includes(".when_some(fill, |row, fill| row.bg(fill))"), rust);
});

test("the status line of a card notice is noticeCardLine of the spec in every host, and no host draws it by hand", () => {
  const line = JSON.parse(read("docs/spec/components/notice.json")).components.find((each) => each.name === "noticeCardLine");
  assert.ok(line, "notice.json has no noticeCardLine");
  assert.equal(line.parts.alert, "error");
  const tone = line.params.find((param) => param.name === line.look.background);
  assert.deepEqual(tone.tones.warning, { alpha: "notice-tone-mix", of: "warn" });
  assert.deepEqual(tone.tones.error, { alpha: "notice-tone-mix", of: "no" });
  assert.ok(line.params.some((param) => param.kind === "item"), "noticeCardLine keys no card");
  assert.ok(!read("packages/workbench/components-notice.js").includes("export function noticeLine("), "the page keeps noticeLine");
  assert.ok(!read("packages/workbench/app.css").includes(".notice-line { display: flex"), "app.css draws .notice-line by hand");
  assert.ok(read("packages/workbench/notice-view.js").includes("noticeCardLineElement("), "the page does not draw noticeCardLine");
  assert.ok(read("packages/workbench-mygo/src/notice_center_draw.go").includes("s.noticeCardLine(c,"), "mygo does not draw noticeCardLine");
  assert.ok(!read("packages/workbench-mygo/src/components_notice.go").includes("func noticeCardLine("), "mygo keeps its hand noticeCardLine");
  assert.ok(read("packages/workbench-gpuikit/src/cards.rs").includes("NoticeCardLine::new("), "gpuikit does not draw NoticeCardLine");
  assert.ok(!read("packages/workbench-gpuikit/src/components_notice.rs").includes("pub fn notice_card_line("), "gpuikit keeps notice_card_line");
});
