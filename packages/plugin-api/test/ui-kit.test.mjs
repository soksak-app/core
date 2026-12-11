// Checks the view component kit @soksak/plugin-api/ui (docs/spec/plugins.md#view-component-kit) in jsdom: each component draws the shape of
// the form component set in the document or the shadow root that it is given, binds every operable element to a command with its element
// name, runs the command of a press or a value with the params of its props, and installs its stylesheet once per root. The binder is the
// binder of the SDK (createBinder), and the last test runs a press through the exposure of a view over the view bridge of the test host.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createBinder } from "../binder.js";
import { openView, turn } from "../testing.js";
import { DESIGN_ICON_NAMES, ICON_NAMES, UI_STYLE, createUi, designIcon, icon, viewBinder } from "../ui.js";
import { DESIGN_ICONS, ICON_STROKES } from "../ui-icons.js";

/** A view document with a binder whose runs the test reads, and the kit of root (the document, or a shadow root when shadow is true). */
function kit({ shadow = false } = {}) {
  const { window } = new JSDOM("<!doctype html><html><head></head><body></body></html>", { url: "soksak://probe/", pretendToBeVisual: true });
  window.Element.prototype.scrollIntoView ??= function scrollIntoView() {};
  // jsdom has no ResizeObserver and lays out nothing, so the observer of a field of several lines takes its target and reports nothing.
  window.ResizeObserver = class { observe() {} disconnect() {} };
  const runs = [];
  const binder = createBinder((name, params) => { runs.push({ name, params }); return Promise.resolve(null); }, { check: () => {} });
  const host = window.document.body.appendChild(window.document.createElement("div"));
  const root = shadow ? host.attachShadow({ mode: "open" }) : window.document;
  const reports = [];
  const ui = createUi({ root, binder, report: (error) => reports.push(error) });
  const place = (node) => { (shadow ? root : window.document.body).append(node); return node; };
  return { window, ui, runs, binder, root, place, reports };
}

const click = (window, el) => el.dispatchEvent(new window.MouseEvent("click", { bubbles: true, composed: true }));

test("createUi installs the stylesheet of the kit once in the document and once in each shadow root", () => {
  const { window, ui, binder } = kit();
  const styles = () => [...window.document.head.querySelectorAll("style")];
  assert.equal(styles().length, 1);
  assert.equal(styles()[0].textContent, UI_STYLE);
  // The style element is the generated style sheet controlsKitSheet of docs/spec/components/controls.json (F1987-71.44).
  assert.equal(styles()[0].className, "set-kit-sheet");
  createUi({ root: window.document, binder, report: () => {} });
  assert.equal(styles().length, 1, "a second kit of the same document installs the stylesheet again");
  const shadow = window.document.body.appendChild(window.document.createElement("div")).attachShadow({ mode: "open" });
  createUi({ root: shadow, binder, report: () => {} });
  assert.equal(shadow.querySelectorAll("style").length, 1);
  assert.equal(shadow.querySelector("style").className, "set-kit-sheet");
  assert.ok(ui.Surface().classList.contains("set-surface"));
  // A root with adoptedStyleSheets, as the document of the WebKit of the application, adopts one constructed sheet.
  const { window: other } = new JSDOM("<!doctype html><body></body>");
  let adopted = [];
  Object.defineProperty(other.document, "adoptedStyleSheets", { get: () => adopted, set: (value) => { adopted = value; } });
  createUi({ root: other.document, binder: createBinder(() => null, { check: () => {} }), report: () => {} });
  assert.equal(adopted.length, 1);
  assert.ok(adopted[0] instanceof other.CSSStyleSheet);
  assert.equal(other.document.querySelectorAll("style").length, 0);
});

test("createUi refuses a root that is no document or shadow root, a binder without bind and a missing report", () => {
  const { window, binder } = kit();
  assert.throws(() => createUi({ root: window.document.body, binder, report: () => {} }), /document of the view or a shadow root/);
  assert.throws(() => createUi({ root: window.document, binder: {}, report: () => {} }), /binder of the view/);
  assert.throws(() => createUi({ root: window.document, binder }), /report function/);
});

test("Button and IconButton draw the variants, sizes, icons and the icon-only form, and a press runs their command", () => {
  const { window, ui, runs } = kit();
  const primary = ui.Button({ label: "보내기", variant: "primary", command: "probe.send", params: { id: 1 }, expose: "probe.send" });
  assert.equal(primary.className, "set-btn");
  assert.equal(primary.dataset.variant, "primary");
  assert.equal(primary.textContent, "보내기");
  assert.equal(primary.dataset.expose, "probe.send");
  click(window, primary);
  assert.deepEqual(runs, [{ name: "probe.send", params: { id: 1 } }]);
  const small = ui.Button({ label: "새로", size: "sm", icon: "settings-plus", command: "probe.new", expose: "probe.new" });
  assert.equal(small.dataset.size, "sm");
  assert.equal(small.querySelector("svg").outerHTML, new JSDOM(designIcon("settings-plus")).window.document.body.innerHTML);
  const iconOnly = ui.IconButton({ icon: "settings-close", label: "닫기", command: "probe.close", expose: "probe.close" });
  assert.deepEqual([...iconOnly.classList], ["set-btn", "set-btn--iconOnly"]);
  assert.equal(iconOnly.dataset.size, "sm");
  assert.equal(iconOnly.dataset.variant, "ghost");
  assert.equal(iconOnly.getAttribute("aria-label"), "닫기");
  assert.equal(iconOnly.title, "닫기");
  assert.equal(iconOnly.textContent, "");
  const disabled = ui.Button({ label: "끄기", variant: "danger", disabled: true, command: "probe.off", expose: "probe.off" });
  assert.equal(disabled.disabled, true);
  assert.throws(() => ui.Button({ label: "x", variant: "loud", command: "probe.x", expose: "probe.x" }), /button variant loud is not one of primary, secondary, ghost, danger/);
  assert.throws(() => ui.Button({ label: "x", size: "lg", command: "probe.x", expose: "probe.x" }), /button size lg/);
  assert.throws(() => ui.Button({ label: "x", command: "probe.x" }), /Button requires expose/);
  assert.throws(() => ui.Button({ label: "x", expose: "probe.x" }), /Button requires command/);
});

test("OverlayToggle draws the toggle of a tab overlay and runs its command with the other state as shown", () => {
  const { window, ui, runs } = kit();
  assert.equal(typeof ui.OverlayToggle, "function", "the kit has no OverlayToggle");
  const toggle = ui.OverlayToggle({ label: "LOG", shown: false, command: "probe.overlay", params: { tab: "t" }, expose: "probe.overlay" });
  // The text of the button is its accessible name, the label in its span (controlsOverlayToggle of docs/spec/components/controls.json).
  assert.deepEqual([toggle.tagName, toggle.className, toggle.type, toggle.textContent, toggle.firstElementChild.className,
    toggle.getAttribute("aria-pressed"), toggle.title], ["BUTTON", "set-overlay-toggle", "button", "LOG", "set-overlay-toggle__label", "false", "LOG 보기"]);
  click(window, toggle);
  assert.deepEqual(runs, [{ name: "probe.overlay", params: { tab: "t", shown: true } }]);
  assert.equal(ui.OverlayToggle({ label: "LOG", shown: true, command: "probe.overlay", expose: "probe.overlay" }).title, "LOG 닫고 탭 보기");
  // The look is the rule of the kit on declared chrome metrics and theme tokens, with no value of its own.
  for (const rule of ["button.set-overlay-toggle {", "height: var(--card-button);", "button.set-overlay-toggle:hover {",
    'button.set-overlay-toggle[aria-pressed="true"] {', "background: color-mix(in srgb, var(--rail) var(--mix-3), var(--bg));",
    ".set-overlay-toggle__label {", "font-size: var(--text-small);",
    "--card-button: 20px;", "--mix-3: 25%;"]) {
    assert.ok(UI_STYLE.includes(rule), `the stylesheet of the kit lacks ${rule}`);
  }
});

test("Toggle runs its command with the other state, and Segmented runs it with the value of the pressed segment", () => {
  const { window, ui, runs } = kit();
  const toggle = ui.Toggle({ now: false, label: "자동", command: "probe.auto", params: { key: "auto" }, expose: "probe.auto" });
  assert.equal(toggle.getAttribute("role"), "switch");
  assert.equal(toggle.getAttribute("aria-checked"), "false");
  assert.equal(toggle.getAttribute("aria-label"), "자동");
  click(window, toggle);
  const segmented = ui.Segmented({ options: [["a", "가"], ["b", "나"], ["c", "다"]], now: "b", label: "방식", command: "probe.mode", expose: "probe.mode", valueName: "mode" });
  assert.equal(segmented.className, "set-segmented");
  assert.equal(segmented.getAttribute("role"), "radiogroup");
  const segments = [...segmented.children];
  assert.deepEqual(segments.map((el) => [el.className, el.getAttribute("role"), el.getAttribute("aria-checked"), el.tabIndex, el.textContent]),
    [["set-segmented__b", "radio", "false", -1, "가"], ["set-segmented__b", "radio", "true", 0, "나"], ["set-segmented__b", "radio", "false", -1, "다"]]);
  click(window, segments[2]);
  assert.deepEqual(runs, [{ name: "probe.auto", params: { key: "auto", value: true } }, { name: "probe.mode", params: { mode: "c" } }]);
  assert.throws(() => ui.Toggle({ now: "on", label: "x", command: "probe.x", expose: "probe.x" }), /not a boolean/);
  assert.throws(() => ui.Segmented({ options: [["a", "가"]], now: "a", command: "probe.x", expose: "probe.x" }), /at least 2 options/);
});

for (const shadow of [false, true]) {
  test(`Select opens its list, moves the highlight, and a chosen option runs the command with its value${shadow ? " inside a shadow root" : ""}`, () => {
    const { window, ui, runs, place } = kit({ shadow });
    const select = place(ui.Select({ options: [["s", "작게"], ["m", "보통", "기본"], ["l", "크게"]], now: "m", label: "크기", command: "probe.size",
      params: { key: "size" }, expose: "probe.size" }));
    const box = select.querySelector(".set-select");
    assert.equal(box.getAttribute("aria-haspopup"), "listbox");
    assert.equal(select.querySelector(".set-select__v").textContent, "보통");
    click(window, box);
    assert.equal(box.getAttribute("aria-expanded"), "true");
    const list = select.querySelector(".set-pop");
    assert.equal(list.getAttribute("role"), "listbox");
    assert.deepEqual([...list.children].map((item) => [item.getAttribute("aria-selected"), item.classList.contains("set-opt--hi")]),
      [["false", false], ["true", true], ["false", false]]);
    assert.equal(list.children[1].querySelector(".set-opt__hint").textContent, "기본");
    assert.deepEqual(runs, [], "opening the list runs a command");
    box.dispatchEvent(new window.KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    assert.ok(list.children[2].classList.contains("set-opt--hi"));
    // A press inside the list does not close it before the click of the option, also when the press crosses a shadow root.
    list.children[2].dispatchEvent(new window.MouseEvent("mousedown", { bubbles: true, composed: true }));
    assert.equal(box.getAttribute("aria-expanded"), "true");
    click(window, list.children[2]);
    assert.deepEqual(runs, [{ name: "probe.size", params: { key: "size", value: "l" } }]);
    assert.equal(box.getAttribute("aria-expanded"), "false");
    assert.equal(select.querySelector(".set-pop"), null);
    click(window, box);
    box.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    assert.equal(select.querySelector(".set-pop"), null);
  });
}

// The maxLength of a Text counts characters, Unicode scalar values (docs/spec/text-limits.md#unit), so the field cuts a typed text
// after its last whole character instead of the UTF-16 count of the maxlength attribute, and it cuts no text that an input method
// still composes, which would break a Hangul syllable in the middle: the cut runs when the composition ends.
test("Text cuts a typed text at maxLength characters, and only after the composition of an input method ends", () => {
  const { window, ui } = kit();
  const field = ui.Text({ now: "", label: "이름", maxLength: 3, command: "probe.name", expose: "probe.name" });
  const input = field.querySelector("input");
  const type = (value, init = {}) => {
    input.value = value;
    input.dispatchEvent(new window.InputEvent("input", { bubbles: true, ...init }));
  };
  assert.equal(input.getAttribute("maxlength"), null, "the field counts UTF-16 units with the maxlength attribute");
  type("\u{1F600}\u{1F600}\u{1F600}");
  assert.equal(input.value, "\u{1F600}\u{1F600}\u{1F600}", "three wide characters are cut");
  type("\u{1F600}\u{1F600}\u{1F600}\u{1F600}");
  assert.equal(input.value, "\u{1F600}\u{1F600}\u{1F600}", "a fourth wide character is kept");
  input.dispatchEvent(new window.CompositionEvent("compositionstart", { bubbles: true }));
  type("가나다ㄹ", { isComposing: true });
  assert.equal(input.value, "가나다ㄹ", "the text of an open composition is cut");
  type("가나다라", { isComposing: true });
  assert.equal(input.value, "가나다라", "the text of an open composition is cut");
  input.dispatchEvent(new window.CompositionEvent("compositionend", { bubbles: true, data: "라" }));
  assert.equal(input.value, "가나다", "the end of the composition leaves the text longer than maxLength");
});

test("Text runs its command with the text on change, and a text that validate refuses shows its message and runs nothing", () => {
  const { window, ui, runs } = kit();
  const field = ui.Text({ now: "a", label: "이름", placeholder: "이름", maxLength: 40, command: "probe.name", params: { id: 7 }, expose: "probe.name",
    validate: (value) => (value === "" ? "비어 있다" : null) });
  const input = field.querySelector("input");
  assert.equal(field.className, "set-text-w");
  assert.equal(input.className, "set-input");
  assert.equal(input.type, "text");
  assert.equal(field.querySelector(".set-help").getAttribute("role"), "status");
  input.value = "";
  input.dispatchEvent(new window.Event("input", { bubbles: true }));
  input.dispatchEvent(new window.Event("change", { bubbles: true }));
  assert.equal(input.getAttribute("aria-invalid"), "true");
  assert.ok(input.classList.contains("set-input--invalid"));
  assert.equal(field.querySelector(".set-help").textContent, "비어 있다");
  assert.deepEqual(runs, []);
  input.value = "b";
  input.dispatchEvent(new window.Event("change", { bubbles: true }));
  assert.deepEqual(runs, [{ name: "probe.name", params: { id: 7, value: "b" } }]);
  assert.equal(field.querySelector(".set-help").textContent, "");
  const many = ui.Text({ now: "첫 줄\n둘째 줄", multiline: true, rows: 4, mono: true, label: "메모", command: "probe.note", expose: "probe.note" });
  const area = many.querySelector("textarea");
  assert.equal(area.className, "set-input set-input--mono");
  assert.equal(area.rows, 4);
  assert.equal(area.value, "첫 줄\n둘째 줄");
  area.dispatchEvent(new window.Event("change", { bubbles: true }));
  assert.deepEqual(runs.at(-1), { name: "probe.note", params: { value: "첫 줄\n둘째 줄" } });
  assert.throws(() => ui.Text({ multiline: true, rows: 0, label: "x", command: "probe.x", expose: "probe.x" }), /at least 1 row/);
});

test("Badge draws its tones, and Chip draws the missing form and the remove button, whose press runs its command", () => {
  const { window, ui, runs } = kit();
  for (const tone of ["ok", "warn", "err", "acc", "neutral"]) assert.equal(ui.Badge({ text: "3", tone }).dataset.tone, tone);
  assert.throws(() => ui.Badge({ text: "3", tone: "loud" }), /badge tone loud is not one of ok, warn, err, acc, neutral/);
  const badge = ui.Badge({ text: "완료", tone: "ok", icon: "badge-ok", title: "다 끝났다" });
  assert.equal(badge.className, "set-badge");
  assert.equal(badge.title, "다 끝났다");
  assert.ok(badge.querySelector("svg"));
  const chip = ui.Chip({ text: "src/app.js", remove: { command: "probe.drop", params: { path: "src/app.js" }, expose: "probe.drop", label: "src/app.js 빼기" } });
  assert.deepEqual([...chip.classList], ["set-chip", "set-chip--removable"]);
  const x = chip.querySelector(".set-chip__x");
  assert.equal(x.getAttribute("aria-label"), "src/app.js 빼기");
  click(window, x);
  assert.deepEqual(runs, [{ name: "probe.drop", params: { path: "src/app.js" } }]);
  const missing = ui.Chip({ text: "files", missing: "files 플러그인 필요" });
  assert.ok(missing.classList.contains("set-chip--missing"));
  assert.equal(missing.title, "files 플러그인 필요");
});

test("Section draws the title and description outside the box and the rows in one box, and its fold toggles the box from the whole head", () => {
  const { window, ui, runs } = kit();
  // A row is settingsRow, which carries the padding of a row in the box (F1987-31.16).
  const row = ui.Row({ label: "모델", description: "답하는 모델", control: ui.Badge({ text: "기본" }) });
  assert.equal(row.className, "set-row");
  assert.equal(row.querySelector(".set-row__name").textContent, "모델");
  // The description of a row is the paragraph controlsRowDescription of the spec (F1987-7.32).
  assert.equal(row.querySelector(".set-row__label > p.set-row__desc").textContent, "답하는 모델");
  assert.ok(row.querySelector(".set-row__control > .set-badge"));
  const plain = ui.Section({ label: "세션", description: "지금 열린 세션", rows: [row] });
  assert.deepEqual([...plain.children].map((child) => child.className), ["set-group__name", "set-group__desc", "set-box"]);
  assert.equal(plain.querySelector(".set-box").children[0], row);
  const count = ui.Badge({ text: "12" });
  const folded = ui.Section({ label: "도구 호출", rows: [ui.Row({ label: "읽기" })],
    fold: { folded: false, command: "probe.fold", params: { id: "tools" }, expose: "probe.fold", end: [count], summary: ui.Caption({ text: "12개" }) } });
  const title = folded.children[0];
  assert.equal(title.tagName, "H3");
  // The title is settingsFoldTitle and the box stands in settingsFoldBox of the spec, which shows it while the section is open.
  assert.equal(title.className, "set-fold-title");
  const head = title.querySelector(".set-fold");
  const box = folded.querySelector(".set-fold-box");
  assert.equal(box.firstElementChild.className, "set-box");
  assert.equal(box.dataset.open, "true");
  assert.equal(head.tagName, "BUTTON");
  assert.equal(head.getAttribute("aria-expanded"), "true");
  assert.equal(head.getAttribute("aria-controls"), box.id);
  assert.notEqual(box.id, "");
  // The chevron is the design icon at the stroke icon, which settingsFold of the spec draws in every workbench (F1987-8.84).
  assert.equal(head.querySelector("svg").outerHTML, new JSDOM(designIcon("chevron-right", "icon")).window.document.body.innerHTML);
  assert.equal(head.querySelector(".set-fold__label").textContent, "도구 호출");
  const end = head.querySelector(".set-fold__end");
  assert.equal(end.querySelector(".set-fold__summary").textContent, "12개");
  assert.equal(end.lastElementChild, count);
  assert.equal(folded.dataset.folded, "false");
  click(window, head);
  assert.deepEqual(runs, [{ name: "probe.fold", params: { id: "tools", folded: true } }]);
  ui.setFolded(folded, true);
  assert.equal(folded.dataset.folded, "true");
  assert.equal(head.getAttribute("aria-expanded"), "false");
  assert.equal(box.dataset.open, "false");
  click(window, head);
  assert.deepEqual(runs.at(-1), { name: "probe.fold", params: { id: "tools", folded: false } });
  // The rule of the stylesheet hides the box of a folded section only, and the head shows the summary only while folded.
  assert.match(UI_STYLE, /\.set-fold-box \{[^}]*display: none;/);
  assert.match(UI_STYLE, /\.set-fold-box\[data-open="true"\] \{\n {2}display: flex;/);
  assert.match(UI_STYLE, /button\.set-fold\[aria-expanded="true"\] \.set-fold__summary \{\n {2}display: none;/);
  const other = ui.Section({ label: "둘째", rows: [ui.Row({ label: "x" })], fold: { folded: true, command: "probe.fold", expose: "probe.fold" } });
  assert.notEqual(other.querySelector(".set-fold-box").id, box.id, "two folded sections control the same box id");
  assert.equal(other.querySelector(".set-fold").getAttribute("aria-expanded"), "false");
  assert.throws(() => ui.Section({ rows: [row], fold: { folded: false, command: "probe.fold", expose: "probe.fold" } }), /a folded Section has a title/);
  assert.throws(() => ui.Section({ label: "x", rows: [row], content: row }), /one of rows, a card or a content/);
});

test("Caption, Toast, KeyLine, Path, Icon and DesignIcon draw their shapes", () => {
  const { ui } = kit();
  const caption = ui.Caption({ text: "도움말", help: true });
  assert.deepEqual([caption.tagName, caption.className], ["P", "set-caption set-caption--help"]);
  const undo = ui.Button({ label: "되돌리기", variant: "ghost", size: "sm", command: "probe.undo", expose: "probe.undo" });
  const toast = ui.Toast({ text: "저장했다", actions: [undo] });
  assert.equal(toast.getAttribute("role"), "status");
  assert.equal(toast.querySelector(".set-toast__text").textContent, "저장했다");
  assert.equal(toast.lastElementChild, undo);
  const keys = ui.KeyLine({ pairs: [["⌘K", "찾기"], ["⎋", "닫기"]] });
  assert.equal(keys.className, "set-keys");
  assert.deepEqual([...keys.querySelectorAll("kbd")].map((kbd) => kbd.textContent), ["⌘K", "⎋"]);
  assert.equal(keys.children[0].textContent, "⌘K 찾기");
  const path = ui.Path({ text: "/projects/core/packages/plugin-api/ui.js" });
  assert.equal(path.className, "set-path set-path--elide");
  assert.equal(path.title, "/projects/core/packages/plugin-api/ui.js");
  assert.equal(path.firstElementChild.tagName, "BDI");
  assert.equal(path.firstElementChild.dir, "ltr");
  for (const name of ICON_NAMES) {
    const svg = ui.Icon(name);
    assert.equal(svg.namespaceURI, "http://www.w3.org/2000/svg");
    assert.equal(svg.getAttribute("viewBox"), "0 0 24 24");
    assert.ok(svg.classList.contains("set-icon"));
  }
  // A design icon is drawn in the box of its declaration (F1987-6.9).
  for (const name of DESIGN_ICON_NAMES) assert.equal(ui.DesignIcon(name).getAttribute("viewBox"), DESIGN_ICONS[name].box, name);
  assert.throws(() => ui.Icon("no-such-icon"), /unknown icon: no-such-icon/);
  assert.throws(() => icon("settings-close"), /unknown icon: settings-close/, "a design icon is no core icon");
});

// designIcon(name, stroke) names a stroke of iconStrokes since F1987-6.9; the width that it took before (a number or its text, such as
// 1.6 or "1.6") is a stroke of another kind, which it refuses with the TypeError of the kit instead of drawing the icon at no stroke.
test("designIcon refuses a stroke that is no name of iconStrokes, such as the width that it took before", () => {
  const refused = /^TypeError: designIcon requires stroke as a name of iconStrokes$/;
  for (const stroke of [1.6, "1.6", 2, null, "bold", ""]) {
    assert.throws(() => designIcon("settings-plus", stroke), (error) => refused.test(String(error)), String(stroke));
  }
  for (const stroke of Object.keys(ICON_STROKES)) assert.match(designIcon("settings-plus", stroke), new RegExp(`stroke-width="${ICON_STROKES[stroke]}"`));
  assert.equal(designIcon("settings-plus"), designIcon("settings-plus", "design"));
});

// A prop of a component is checked at the boundary: a value of another kind is refused with a TypeError that names the component and
// the prop, and never drawn as its text, such as a list given as the content of a Section (docs/spec/plugins.md#view-component-kit).
test("each component refuses a prop of another kind by name instead of drawing it as text", () => {
  const { window, ui } = kit();
  const node = () => ui.Button({ label: "B", command: "probe.run", expose: "probe.run" });
  const refuses = (make, message) => assert.throws(make, (error) => error instanceof TypeError && error.message === message, `not refused: ${message}`);
  refuses(() => ui.Section({ content: [node(), node()] }), "Section requires content as a node");
  refuses(() => ui.Section({ content: "text" }), "Section requires content as a node");
  refuses(() => ui.Section({ card: [node()] }), "Section requires card as a node");
  refuses(() => ui.Section({ rows: ["a"] }), "Section requires rows as a list of nodes");
  refuses(() => ui.Section({ rows: [node()], before: [{}] }), "Section requires before as a list of nodes");
  refuses(() => ui.Section({ rows: [node()], after: [1] }), "Section requires after as a list of nodes");
  refuses(() => ui.Section({ label: 5, rows: [node()] }), "Section requires label as a text or null");
  refuses(() => ui.Section({ description: [], rows: [node()] }), "Section requires description as a text or null");
  refuses(() => ui.Section({ label: "S", rows: [node()], fold: { folded: false, command: "probe.fold", expose: "probe.fold", summary: "s" } }),
    "Section requires fold.summary as a node or null");
  refuses(() => ui.Section({ label: "S", rows: [node()], fold: { folded: false, command: "probe.fold", expose: "probe.fold", end: ["x"] } }),
    "Section requires fold.end as a list of nodes");
  refuses(() => ui.Surface({ children: ["text"] }), "Surface requires children as a list of nodes");
  refuses(() => ui.Row({ label: "R", control: "x" }), "Row requires control as a node or null");
  refuses(() => ui.Row({ label: 3 }), "Row requires label as a text");
  refuses(() => ui.Row({ label: "R", description: 7 }), "Row requires description as a text, a node or null");
  refuses(() => ui.Row({ label: "R", extras: [null] }), "Row requires extras as a list of nodes");
  refuses(() => ui.Row({ label: "R", wide: "yes" }), "Row requires wide as a boolean");
  refuses(() => ui.Toast({ text: "t", actions: ["a"] }), "Toast requires actions as a list of nodes");
  refuses(() => ui.KeyLine({ pairs: [["k"]] }), "KeyLine requires pairs as a list of [key, label] texts");
  refuses(() => ui.KeyLine({ pairs: [["k", "l"]], controls: ["c"] }), "KeyLine requires controls as a list of nodes");
  refuses(() => ui.Caption({ text: "c", help: 1 }), "Caption requires help as a boolean");
  refuses(() => ui.Button({ label: "B", disabled: "no", command: "probe.run", expose: "probe.run" }), "Button requires disabled as a boolean");
  refuses(() => ui.Button({ label: "B", title: 1, command: "probe.run", expose: "probe.run" }), "Button requires title as a text or null");
  refuses(() => ui.Button({ label: "B", iconOnly: 1, icon: "settings-close", command: "probe.run", expose: "probe.run" }), "Button requires iconOnly as a boolean");
  refuses(() => ui.Toggle({ now: true, label: "T", disabled: 0, command: "probe.run", expose: "probe.run" }), "Toggle requires disabled as a boolean");
  refuses(() => ui.Segmented({ options: [["a", "A"], ["b", 2]], now: "a", command: "probe.run", expose: "probe.run" }),
    "Segmented requires options as a list of [value, text]");
  refuses(() => ui.Segmented({ options: [["a", "A"], ["b", "B"]], now: "a", label: 1, command: "probe.run", expose: "probe.run" }),
    "Segmented requires label as a text or null");
  refuses(() => ui.Segmented({ options: [["a", "A"], ["b", "B"]], now: "a", icons: [], command: "probe.run", expose: "probe.run" }),
    "Segmented requires icons as an object");
  refuses(() => ui.Select({ options: [["a", 1]], now: "a", command: "probe.run", expose: "probe.run" }),
    "Select requires options as a list of [value, label] or [value, label, hint] with texts");
  refuses(() => ui.Text({ label: "T", placeholder: 1, command: "probe.run", expose: "probe.run" }), "Text requires placeholder as a text or null");
  refuses(() => ui.Text({ label: "T", maxLength: "9", command: "probe.run", expose: "probe.run" }), "Text requires maxLength as a positive integer or null");
  refuses(() => ui.Text({ label: "T", multiline: "yes", command: "probe.run", expose: "probe.run" }), "Text requires multiline as a boolean");
  refuses(() => ui.Text({ label: "T", mono: 1, command: "probe.run", expose: "probe.run" }), "Text requires mono as a boolean");
  refuses(() => ui.Badge({ text: "b", title: [] }), "Badge requires title as a text or null");
  refuses(() => ui.Chip({ text: "c", missing: 1 }), "Chip requires missing as a text or null");
  refuses(() => ui.Chip({ text: "c", remove: "x" }), "Chip requires remove as an object or null");
  refuses(() => ui.Path({ text: ["a"] }), "Path requires text as a non-empty text");
  refuses(() => ui.setFolded(node(), true), "setFolded requires a folded Section");
  // The contract holds for a node of the view: a Section takes one node as content and draws it outside the box.
  const content = window.document.createElement("p");
  content.textContent = "본문";
  const section = ui.Section({ label: "S", content });
  assert.equal(section.lastElementChild, content);
  assert.ok(!section.textContent.includes("[object"), "a node is drawn as itself");
});

test("Choice draws the text, the description and the small Button of a choice, primary when current, and its press runs its command", () => {
  const { window, ui, runs, place } = kit();
  const current = place(ui.Choice({ text: "claude-opus-5-5-with-a-very-long-name", current: true, description: "기본 모델", command: "probe.pick", params: { id: "opus" }, expose: "probe.pick" }));
  assert.equal(current.className, "set-choice");
  assert.equal(current.dataset.current, "true");
  assert.deepEqual([...current.children].map((child) => child.className), ["set-choice__body", "set-btn"]);
  assert.equal(current.querySelector(".set-btn").dataset.size, "sm");
  assert.equal(current.querySelector(".set-choice__text").textContent, "claude-opus-5-5-with-a-very-long-name");
  assert.equal(current.querySelector(".set-caption.set-caption--help").textContent, "기본 모델");
  const button = current.querySelector("button");
  assert.deepEqual([button.textContent, button.dataset.variant, button.dataset.expose], ["선택", "primary", "probe.pick"]);
  click(window, button);
  assert.deepEqual(runs, [{ name: "probe.pick", params: { id: "opus" } }]);
  const other = ui.Choice({ text: "Haiku", current: false, label: "쓰기", command: "probe.pick", expose: "probe.pick" });
  assert.deepEqual([other.querySelector("button").dataset.variant, other.querySelector("button").textContent], ["secondary", "쓰기"]);
  assert.equal(other.querySelector(".set-caption"), null);
  // Every rule whose selector list holds selector, as a selector stands in a list such as the font of the controls and in its own rule.
  const rule = (selector) => {
    const bodies = [...UI_STYLE.matchAll(/\n([^\n{}]+(?:,\n[^\n{}]+)*) \{\n([^}]*)\n\}/g)]
      .filter((match) => match[1].split(",\n").includes(selector)).map((match) => `\n${match[2]}`);
    assert.ok(bodies.length > 0, `the kit has no rule ${selector}`);
    return bodies.join("\n");
  };
  assert.match(rule(".set-choice__body"), /flex: 1 1 0;[\s\S]*min-width: 0;/);
  assert.match(rule(".set-choice__text"), /overflow-wrap: anywhere;/);
  assert.doesNotMatch(rule(".set-choice__text"), /text-overflow|white-space: nowrap/);
  assert.throws(() => ui.Choice({ text: "a", current: "yes", command: "probe.pick", expose: "probe.pick" }), /Choice requires current as a boolean/);
  assert.throws(() => ui.Choice({ text: "a", current: true, description: 1, command: "probe.pick", expose: "probe.pick" }), /Choice requires description as a text or null/);
  assert.throws(() => ui.Choice({ text: "", current: true, command: "probe.pick", expose: "probe.pick" }), /Choice requires text as a non-empty text/);
});

test("a Text of several lines never scrolls: it hides its overflow and its height follows its content at each input", () => {
  const { window, ui, place } = kit();
  const text = place(ui.Text({ now: "한 줄", multiline: true, rows: 3, label: "메모", command: "probe.note", expose: "probe.note" }));
  const field = text.querySelector("textarea");
  const at = UI_STYLE.indexOf("\ntextarea.set-input {\n");
  assert.match(UI_STYLE.slice(at, UI_STYLE.indexOf("\n}", at)), /overflow: hidden;\n {2}resize: vertical;/);
  field.value = "한 줄\n둘\n셋\n넷";
  field.dispatchEvent(new window.Event("input"));
  assert.notEqual(field.style.minHeight, "", "the input sets the height of the content as the least height of the field");
  assert.equal(field.style.height, "", "the fit keeps the height that the handle gave");
});

test("Value draws a read-only value of a row in the text color at the size of the rows, which elides in one line and keeps its title", () => {
  const { ui, place } = kit();
  const plain = place(ui.Value({ text: "claude-haiku-5-5" }));
  assert.equal(plain.tagName, "SPAN");
  assert.equal(plain.className, "set-value");
  assert.equal(plain.textContent, "claude-haiku-5-5");
  assert.equal(plain.title, "claude-haiku-5-5");
  const mono = ui.Value({ text: "main", mono: true });
  assert.equal(mono.className, "set-value set-value--mono");
  // Every rule whose selector list holds selector, as a selector stands in a list such as the font of the controls and in its own rule.
  const rule = (selector) => {
    const bodies = [...UI_STYLE.matchAll(/\n([^\n{}]+(?:,\n[^\n{}]+)*) \{\n([^}]*)\n\}/g)]
      .filter((match) => match[1].split(",\n").includes(selector)).map((match) => `\n${match[2]}`);
    assert.ok(bodies.length > 0, `the kit has no rule ${selector}`);
    return bodies.join("\n");
  };
  for (const declaration of ["color: var(--fg);", "font-size: var(--set-text);", "min-width: 0;"]) assert.ok(rule(".set-value").includes(declaration), declaration);
  assert.match(rule(".set-value"), /overflow: hidden;\n {2}text-overflow: ellipsis;\n {2}white-space: nowrap;/);
  assert.match(rule(".set-value--mono"), /font-family: var\(--ui-mono-font\);/);
  assert.throws(() => ui.Value({ text: "" }), /Value requires text as a non-empty text/);
  assert.throws(() => ui.Value({ text: "v", mono: "yes" }), /Value requires mono as a boolean/);
});

test("every operable element that the kit draws is bound to a command and carries its element name, so the audit of the view is empty", () => {
  const { ui, binder, root, place } = kit();
  const surface = place(ui.Surface({ children: [
    ui.Section({ label: "모두", rows: [
      ui.Row({ label: "a", control: ui.Button({ label: "b", command: "probe.b", expose: "probe.b" }) }),
      ui.Row({ label: "c", control: ui.Toggle({ now: true, label: "c", command: "probe.c", expose: "probe.c" }) }),
      ui.Row({ label: "d", control: ui.Segmented({ options: [[1, "1"], [2, "2"]], now: 1, command: "probe.d", expose: "probe.d" }) }),
      ui.Row({ label: "e", control: ui.Select({ options: [["x", "x"], ["y", "y"]], now: "x", command: "probe.e", expose: "probe.e" }) }),
      ui.Row({ label: "f", control: ui.Text({ label: "f", command: "probe.f", expose: "probe.f" }) }),
      ui.Row({ label: "g", control: ui.Chip({ text: "g", remove: { command: "probe.g", expose: "probe.g", label: "g 빼기" } }) }),
    ], fold: { folded: false, command: "probe.fold", expose: "probe.fold" } }),
  ] }));
  assert.equal(surface.querySelectorAll("button, input, textarea").length, 8);
  assert.deepEqual(binder.audit(root), []);
});

test("the text layout rules hold in the stylesheet of the kit: labels keep one line, titles and paths elide, content wraps", () => {
  // A selector may have a hand rule and a generated rule, so the declarations of every rule of the selector are read together.
  const rule = (selector) => {
    const blocks = [];
    for (let at = UI_STYLE.indexOf(`\n${selector} {\n`); at >= 0; at = UI_STYLE.indexOf(`\n${selector} {\n`, at + 1)) {
      blocks.push(UI_STYLE.slice(at, UI_STYLE.indexOf("\n}", at)));
    }
    assert.ok(blocks.length > 0, `the kit has no rule ${selector}`);
    return blocks.join("\n");
  };
  for (const selector of [".set-btn__label", ".set-badge__text", ".set-chip__text", ".set-segmented__b", ".set-opt"]) assert.match(rule(selector), /white-space: nowrap;/);
  for (const selector of ["button.set-btn", ".set-badge", ".set-segmented", ".set-fold__end"]) assert.match(rule(selector), /flex: (none|0 0 auto);/);
  // A chip is a fixed row of the spec, which neither grows nor shrinks (controlsChip).
  assert.match(rule(".set-chip"), /flex: 0 0 auto;/);
  for (const selector of [".set-group__name", ".set-fold__label", ".set-row__name", ".set-select__v", ".set-path--elide", ".set-toast__text"]) {
    assert.match(rule(selector), /overflow: hidden;\n {2}text-overflow: ellipsis;\n {2}white-space: nowrap;/);
  }
  assert.match(rule(".set-path--elide"), /direction: rtl;/);
  for (const selector of [".set-caption", ".set-group__desc", "textarea.set-input"]) assert.match(rule(selector), /overflow-wrap: anywhere;/);
  // The mono font is the font of code only: a path, a key box, the hint of an option, and a field and a value marked mono.
  const mono = [...UI_STYLE.matchAll(/\n([^\n{}]+) \{\n(?:[^}]*\n)?\s*font-family: var\(--ui-mono-font\);/g)].map((match) => match[1]);
  assert.deepEqual(mono.sort(), [".set-input.set-input--mono", ".set-keys__key", ".set-opt__hint", ".set-path", ".set-value--mono"]);
});

test("a press of a kit component runs a command of the view through the view bridge", { timeout: 5000 }, async () => {
  const start = { surface: "probe-surface", params: null, origin: { directory: null }, project: null, section: null };
  const declarations = {
    status: [],
    commands: [{ name: "probe.fold", description: "Folds a section.", params: { type: "object" }, result: { type: "null" } }],
    element: [{ name: "probe.fold", description: "The head of a folded section." }],
  };
  // The host runs a command of the plugin that the view names through runtime.command; its fixture records each run.
  const pressed = [];
  const view = await openView("probe", {
    start,
    host: { surface: "probe-surface", declarations, contributions: [], project: null, data: {}, sidecars: [],
      commands: { "probe.fold": (params) => { pressed.push(params); return null; } } },
    declarations,
  });
  // The binder of the view runs each command through the view bridge, the one route of a view to run a command (runtime.command).
  const binder = viewBinder(view.bridge, { declarations: view.window.sokSurface.declarations });
  const reports = [];
  const ui = createUi({ root: view.window.document, binder: {
    // A binder whose bind settles later, as the exposure of a view does, reports a refused binding through report.
    bind: (...args) => Promise.resolve().then(() => binder.bind(...args)),
  }, report: (error) => reports.push(error) });
  const section = ui.Section({ label: "도구", rows: [ui.Row({ label: "읽기" })], fold: { folded: false, command: "probe.fold", params: { id: "t" }, expose: "probe.fold" } });
  view.window.document.body.append(section);
  const refused = ui.Button({ label: "x", command: "probe.undeclared", expose: "probe.undeclared" });
  await turn();
  const head = section.querySelector(".set-fold");
  assert.equal(head.dataset.command, "probe.fold");
  head.dispatchEvent(new view.window.MouseEvent("click", { bubbles: true }));
  for (let i = 0; i < 20 && pressed.length === 0; i++) await turn();
  assert.deepEqual(pressed, [{ id: "t", folded: true }]);
  assert.equal(refused.dataset.command, undefined);
  assert.deepEqual(reports.map((error) => error.message), ["command probe.undeclared is not declared"]);
  assert.throws(() => viewBinder({}), /requires the view bridge/);
  await view.settled();
  await view.close();
});

test("a press whose command fails reaches report with the failure", async () => {
  const { window } = new JSDOM("<!doctype html><body></body>", { url: "soksak://probe/" });
  const reports = [];
  const binder = createBinder(() => Promise.reject(new Error("probe.send failed")), { check: () => {} });
  const ui = createUi({ root: window.document, binder, report: (error) => reports.push(error.message) });
  click(window, ui.Button({ label: "보내기", command: "probe.send", expose: "probe.send" }));
  await turn();
  assert.deepEqual(reports, ["probe.send failed"]);
});
