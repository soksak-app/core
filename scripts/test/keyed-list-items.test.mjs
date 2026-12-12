// Every row of a keyed list exposes the same item on page, mygo and gpuikit (F2117): the page sets data-key on the element of its
// name, mygo keys it Exposed{Name, Item} by binder.Name(c, name, item), and gpuikit gives its Bound the item. An index of the binder
// never identifies a row.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const gpuikit = (file) => read(`packages/workbench-gpuikit/src/${file}`);
const mygo = (file) => read(`packages/workbench-mygo/src/${file}`);
const page = (file) => read(`packages/workbench/${file}`);
const block = (text, name) => text.slice(text.indexOf(`// generated:begin ${name} `), text.indexOf(`// generated:end ${name}`));

/** close returns the index after the parenthesis that closes the one open at open in text. */
function close(text, open) {
  let depth = 0;
  for (let at = open; at < text.length; at++) {
    if (text[at] === "(") depth++;
    else if (text[at] === ")" && --depth === 0) return at + 1;
  }
  throw new Error(`no closing parenthesis after ${open}`);
}

/** chain returns the names of the methods called on the value that ends at end in text: `.a(..)\n.b(..)` gives [a, b]. */
function chain(text, end) {
  const names = [];
  for (let at = end; ;) {
    const call = /^\s*\.([a-z_]+)\(/.exec(text.slice(at));
    if (call === null) return names;
    names.push(call[1]);
    at = close(text, at + call[0].length - 1);
  }
}

/** bounds returns, for each Bound::new or Bound::absent of the element name in text, the methods of its chain. */
function bounds(text, name) {
  const found = [];
  for (const call of text.matchAll(/Bound::(new|absent)\(/g)) {
    const end = close(text, call.index + call[0].length - 1);
    const args = text.slice(call.index, end - 1);
    const first = args.indexOf(",");
    const second = args.indexOf(",", first + 1);
    const named = args.slice(first + 1, second === -1 ? undefined : second).trim();
    if (named === name) found.push(chain(text, end));
  }
  return found;
}

/** keyedIn asserts that every Bound of the element name in text records an item, and that there is one. */
function keyedIn(text, name, where) {
  const found = bounds(text, name);
  assert.ok(found.length > 0, `${where} binds ${name}`);
  for (const calls of found) assert.ok(calls.includes("item"), `${where}: a Bound of ${name} records no item (${calls.join(", ")})`);
}

/** mygoKeyed asserts that every binder.Name of the element name in text gives a non-empty item. */
function mygoKeyed(text, name, where) {
  const found = [...text.matchAll(new RegExp(`\\.Name\\(c, "${name.replaceAll(".", "\\.")}", ([^)]*)\\)`, "g"))].map((match) => match[1].trim());
  assert.ok(found.length > 0, `${where} names ${name}`);
  for (const item of found) assert.notEqual(item, '""', `${where}: ${name} has no item`);
}

test("a picker item and a picker group key their named parts by their item on every host", () => {
  const chrome = block(gpuikit("components_chrome.rs"), "pickerItem");
  keyedIn(chrome, '"core.picker.item-icon"', "gpuikit pickerItem");
  keyedIn(chrome, '"core.picker.item-name"', "gpuikit pickerItem");
  keyedIn(chrome, "self.name", "gpuikit pickerItem");
  // The picker group is the generated pickerGroup, which keys its icon and its name by its group.
  const picker = block(gpuikit("components_chrome.rs"), "pickerGroup");
  keyedIn(picker, '"core.picker.group-icon"', "gpuikit pickerGroup");
  keyedIn(picker, '"core.picker.group-name"', "gpuikit pickerGroup");
  for (const name of ["core.picker.item-icon", "core.picker.item-name"]) mygoKeyed(mygo("components_chrome.go"), name, "mygo pickerItem");
  for (const name of ["core.picker.group-icon", "core.picker.group-name"]) mygoKeyed(mygo("components_chrome.go"), name, "mygo pickerGroup");
  const shell = page("components-shell.js");
  const item = block(shell, "pickerItem");
  assert.match(item, /iconEl\.dataset\.key = key;/);
  assert.match(item, /labelEl\.dataset\.key = key;/);
  // The page draws the generated pickerGroup, which keys its plane and its name by its group.
  const group = block(shell, "pickerGroup");
  assert.match(group, /planeEl\.dataset\.expose = "core\.picker\.group-icon";\n\s*planeEl\.dataset\.key = group;/);
  assert.match(group, /labelEl\.dataset\.expose = "core\.picker\.group-name";\n\s*labelEl\.dataset\.key = group;/);
});

test("a named section of a sidebar keys its name by its item on every host", () => {
  const sidebar = gpuikit("components_sidebar.rs");
  keyedIn(block(sidebar, "sidebarSectionName"), "self.name", "gpuikit sidebarSectionName");
  assert.match(block(sidebar, "sidebarSectionName"), /item: impl Into<SharedString>/);
});

test("the head, the status line and the notice line of a card and the error line and set card of settings are keyed on every host", () => {
  // The notice line is the generated noticeCardLine, which keys its name by its item; its caller names core.card.notice and gives the
  // card or the sidebar as the item (F1987-33.22, F1987-42.12).
  keyedIn(block(gpuikit("components_notice.rs"), "noticeCardLine"), "self.name", "gpuikit noticeCardLine");
  assert.match(gpuikit("cards.rs"), /NoticeCardLine::new\(\s*draw\.binder,\s*"core\.card\.notice",\s*item,/);
  // The status line is the generated CardStatus, which keys its Bound by its item; the card names it core.card.status by its id.
  keyedIn(block(gpuikit("components_cards.rs"), "cardStatus"), "self.name", "gpuikit cardStatus");
  assert.match(gpuikit("cards.rs"), /CardStatus::new\(\s*draw\.binder,\s*"core\.card\.status",\s*id\.to_string\(\),/);
  keyedIn(gpuikit("components_cards.rs"), '"core.card.header"', "gpuikit card head");
  // The error line is the generated controlsHelpLine and the set card the generated settingsSetCard, which key their Bound by their
  // item; field_error gives its item and set_card the set id.
  keyedIn(block(gpuikit("components_controls.rs"), "controlsHelpLine"), "self.name", "gpuikit controlsHelpLine");
  assert.match(gpuikit("components_settings.rs"), /ControlsHelpLine::new\(\s*binder,\s*"core\.settings-tab\.text-error",\s*item,/);
  keyedIn(block(gpuikit("components_settings.rs"), "settingsSetCard"), "self.name", "gpuikit settingsSetCard");
  assert.match(gpuikit("components_settings.rs"), /SettingsSetCard::new\(\s*binder,\s*"core\.settings-tab\.set-card",\s*id\.clone\(\),/);
  assert.match(block(mygo("components_notice.go"), "noticeCardLine"), /ui\.Row\(s\.binder\.Name\(c, name, item\)\)/);
  assert.match(mygo("notice_center_draw.go"), /s\.noticeCardLine\(c, "core\.card\.notice", item,/);
  // mygo names the status line of a card by its id, and gives the generated controlsHelpLine and settingsSetCard their items.
  assert.match(mygo("cards.go"), /s\.cardStatus\(c, "core\.card\.status", id, /);
  const settings = mygo("components_settings.go");
  const helpItems = [...settings.matchAll(/s\.controlsHelpLine\(c, "core\.settings-tab\.text-error", ([^,]+),/g)].map((match) => match[1].trim());
  assert.ok(helpItems.length > 0, "mygo names core.settings-tab.text-error");
  for (const item of helpItems) assert.notEqual(item, '""', "mygo text error has no item");
  assert.match(settings, /s\.settingsSetCard\(c, "core\.settings-tab\.set-card", row\.key, /);
  // The page keys the head and the status line of a content card and its notice line by the card, as mygo does.
  const plane = page("plane.js");
  assert.match(plane, /setData\(chrome, "key", card\.id\);/);
  assert.match(plane, /setData\(status, "key", card\.id\);/);
  assert.match(plane, /noticeLine\.dataset\.key = card\.id;/);
  assert.match(page("settings-components.js"), /settingsSetCardElement\(document, \{ name: "core\.settings-tab\.set-card", item: set\.id, /);
  assert.match(page("settings-components.js"), /line\.dataset\.expose = "core\.settings-tab\.text-error";\n\s*line\.dataset\.key = key;/);
});

test("the rows of the debug timeline and state and the parts of a sidebar are keyed on every host", () => {
  const debug = gpuikit("components_debug.rs");
  // A line is the generated debugLine, which records its item; each caller gives it the number of its row.
  keyedIn(block(debug, "debugLine"), "self.name", "gpuikit DebugLine");
  assert.match(debug, /DebugLine::new\(\s*binder,\s*"core\.debug\.timeline\.row",\s*row\.item,/);
  const screens = gpuikit("screens.rs");
  for (const name of ["difference", "line"]) assert.match(screens, new RegExp(`DebugLine::new\\(\\s*binder,\\s*"core\\.debug\\.state\\.${name}",\\s*index\\.to_string\\(\\),`));
  assert.match(mygo("components_debug.go"), /s\.debugLine\(c, "core\.debug\.timeline\.row", item,/);
  for (const name of ["difference", "line"]) assert.match(mygo("debug_screen.go"), new RegExp(`s\\.debugLine\\(c, "core\\.debug\\.state\\.${name}", strconv\\.Itoa\\(i\\),`));
  // The timeline and the state of the debug view number their rows, as their commands name a row by its number.
  const ui = page("debug-ui.js");
  assert.match(ui, /const el = debugLineElement\(document, \{ name: "core\.debug\.timeline\.row"[^\n]*\n\s*el\.dataset\.key = String\(index\);/);
  assert.match(ui, /const el = debugLineElement\(document, \{ name: "core\.debug\.state\.difference"[^\n]*\n\s*el\.dataset\.key = String\(index\);/);
  assert.match(ui, /const el = debugLineElement\(document, \{ name: "core\.debug\.state\.line"[^\n]*\n\s*el\.dataset\.key = String\(index\);/);
  const sidebar = gpuikit("components_sidebar.rs");
  for (const name of ['"core.sidebar"', '"core.sidebar.tabs"', '"core.sidebar.section.name"']) keyedIn(sidebar, name, "gpuikit sidebar");
  for (const name of ["core.sidebar", "core.sidebar.tabs", "core.sidebar.section.name"]) mygoKeyed(mygo("components_sidebar.go"), name, "mygo sidebar");
  const sections = page("sidebar-sections.js");
  assert.match(sections, /container\.dataset\.expose = "core\.sidebar";\n\s*container\.dataset\.key = sidebar;/);
  const parts = page("components-sidebar.js");
  assert.match(parts, /strip\.dataset\.expose = "core\.sidebar\.tabs";\n\s*strip\.dataset\.key = /);
  assert.match(parts, /sidebarSectionNameElement\(document, \{ name: "core\.sidebar\.section\.name", text: name \}\);\n\s*sectionName\.dataset\.key = /);
});

test("a generic choice group and a generic select key their radios, box, value and options on every host", () => {
  const generic = gpuikit("components_generic.rs");
  const radios = block(generic, "genericChoiceGroup");
  keyedIn(radios, "self.name", "gpuikit genericChoiceGroup");
  keyedIn(radios, "self.choice.clone()", "gpuikit genericChoiceGroup");
  assert.match(radios, /\.item\(format!\("\{\}:\{\}", self\.item, option\.value\)\)/);
  const select = block(generic, "genericSelect");
  keyedIn(select, "self.name.clone()", "gpuikit genericSelect");
  keyedIn(select, "self.current.clone()", "gpuikit genericSelect");
  keyedIn(select, "self.option.clone()", "gpuikit genericSelect");
  // mygo keys the group and the select by item and each radio by item:value.
  const go = mygo("components_generic.go");
  assert.match(go, /ui\.RadioGroup\(s\.binder\.Name\(c, name, item\)/);
  assert.match(go, /s\.binder\.Press\(c, choice, command, item\+":"\+option\.Value/);
  assert.match(go, /ui\.Text\(s\.binder\.Name\(c, current, item\), shown\)/);
  // The page keys a radio by the item of its node and its value, and the box and the shown value of a select by the item of its node.
  const surface = page("spec-surface.js");
  assert.match(surface, /el\.dataset\.key = `\$\{n\.item\}:\$\{value\}`;/);
  assert.match(surface, /box\.dataset\.key = n\.item;/);
  assert.match(surface, /shown\.dataset\.key = n\.item;/);
});

test("no host draws a sidebar notice line, because no sidebar has a status line", () => {
  // A sidebar notice shows on no status line: a card sidebar ends in its set (docs/spec/notifications.md#sidebar-notice).
  assert.doesNotMatch(mygo("sidebar_screen.go"), /s\.drawNoticeLine\(c, frame\.Sidebar, /);
  assert.doesNotMatch(gpuikit("cards.rs"), /sidebar_line\(/);
  assert.doesNotMatch(page("sidebar-sections.js"), /shown\.dataset\.key = sidebar;/);
  assert.doesNotMatch(page("notices.js"), /sidebarLineOf/);
  // Only a card notice takes a line on the page; gpuikit keeps the shown sidebar notices for their toasts and the center.
  assert.match(page("notices.js"), /if \(source\.kind === "card"\) slotFor\(notice, "line", lineMs\(kind\)\);/);
  const notices = gpuikit("notices.rs");
  assert.match(notices, /pub sidebar_lines: Vec<SidebarLine>/);
  assert.match(notices, /pub fn give_sidebar_notice\(/);
  assert.doesNotMatch(gpuikit("components_cards.rs"), /fn status_line\(/);
});

test("the sidebar status row is a status and its notice line is a status on every host", () => {
  // The notice line of a sidebar is the notice line of a card (docs/spec/notifications.md#sidebar-notice), the generated noticeCardLine,
  // whose role is status on every host for every kind (F1987-33.23).
  assert.match(page("components-sidebar.js"), /root\.setAttribute\("role", "status"\);/);
  assert.match(block(page("components-notice.js"), "noticeCardLine"), /root\.setAttribute\("role", "status"\);/);
  const goSource = mygo("components_sidebar.go");
  assert.match(block(goSource, "sidebarStatus"), /\.Role\(ui\.RoleStatus\)/);
  assert.match(block(mygo("components_notice.go"), "noticeCardLine"), /\.Role\(ui\.RoleStatus\)/);
  const rsSource = gpuikit("components_sidebar.rs");
  assert.match(block(gpuikit("components_notice.rs"), "noticeCardLine"), /\.role\("status"\)/);
  assert.match(block(rsSource, "sidebarStatus"), /\.role\("status"\)/);
});

test("gpuikit gives, times, toasts and holds sidebar notices as page and mygo do", () => {
  // Producer: the missing plugins of a sidebar give warning notices of that sidebar (sidebar-sections.js reconcileMissing,
  // sidebar_missing.go reconcile), and the window reconciles them after each frame.
  assert.match(page("sidebar-sections.js"), /source: \{ kind: "sidebar", sidebar, card, plugin: group\.id \}/);
  assert.match(mygo("sidebar_missing.go"), /NoticeSource\{Kind: "sidebar", Card: card, Sidebar: sidebar, Plugin: line\.Plugin\}/);
  const missing = gpuikit("sidebar_missing.rs");
  assert.match(missing, /pub fn show_missing_sidebar_notices\(/);
  assert.match(missing, /give_sidebar_notice\(SideNotice \{/);
  assert.match(missing, /플러그인이 없어 섹션 \{count\}개를 못 보여 준다\./);
  assert.match(missing, /플러그인이 꺼져 있어 섹션 \{count\}개를 못 보여 준다\./);
  assert.match(missing, /플러그인을 불러오지 못해 섹션 \{count\}개를 못 보여 준다\./);
  assert.match(gpuikit("shell.rs"), /self\.model\.show_missing_sidebar_notices\(self\.plane\)/);
  // Timers: the shown sidebar notices run in the card line timers.
  const toasts = gpuikit("toasts.rs");
  assert.match(toasts, /self\.notices\.sidebar_lines\.iter\(\)\.filter_map\(\|line\| \{/);
  assert.match(toasts, /self\.notices\.sidebar_lines\.retain\(\|shown\| shown\.id != id\)/);
  // Toast: a card sidebar's toast carries its card, which gives it Go to card (core.card.focus).
  assert.match(toasts, /card: line\.card\.clone\(\),\n\s*\};\n\s*\(line\.after, 1, self\.arrival\(&line\.id\), toast\)/);
  // Hold: no sidebar draws a notice line, so the shell tracks the pointer and focus of the card lines only.
  assert.doesNotMatch(gpuikit("shell.rs"), /\.chain\(\s*self\.model\s*\.notices\s*\.sidebar_lines\s*\.iter\(\)\s*\.map\(\|line\| line\.id\.clone\(\)\),?\s*\)/);
});
