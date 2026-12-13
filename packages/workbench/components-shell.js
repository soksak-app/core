// The components of the workbench shell: the brand logo, the activity icon of a tab or group, the dialog seat, the picker, the surface
// status and the surface placeholder and host, and the retained surface mounts. Each object of these modules is drawn here once, and the
// modules compose these components. A component carries its element name, and a command is bound by the module that owns it.
import { planeDropPreviewElement, planeFocusMarkElement, planeGutterElement, planeRailElement, planeStageElement, spaceRowApply } from "./components-card.js";
import { homeScreenApply, projectRowApply } from "./components-home.js";
import { designIcon, iconMarkup } from "./icons.js";

/** Creates an element with a class and a text, in the document that owns the picker or the page. */
function element(tag, className = "", text = null, doc = document) {
  const el = doc.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}


/** Creates an element with its id, its class and its attributes. */
function part(tag, id, className, attributes = {}, doc = document) {
  const el = element(tag, className, null, doc);
  if (id) el.id = id;
  for (const [name, value] of Object.entries(attributes)) el.setAttribute(name, value);
  return el;
}

/** The application background, appBackground of the spec, which compositor.js cuts the rectangles of the native surfaces out of. */
export function appBackground(doc = document) {
  return appBackgroundElement(part("div", null, null, { "aria-hidden": "true" }, doc));
}

/** The project home, homeScreen of the spec, which home.js fills with the launcher. */
export function projectHome(doc = document) {
  return homeScreenApply(part("section", "home", "", { "aria-label": "프로젝트 홈" }, doc));
}

/**
 * The window chrome, the generated chromeBar: the brand, the project tabs and the frequently used switches. Depending on the settings, the
 * project tabs stand here or go to the vertical rail on the left. The drag layer of the bar is the area that index.html makes move the
 * window. The colour of the icon tile of the logo is fixed, and its letters follow the mode color brand-text of chromeBrand.
 */
export function chromeBar(doc = document) {
  // The logo is the button chromeBrand of docs/spec/components/menu.json, which index.html binds to core.projects.browse.
  const brand = chromeBrandElement(doc, { name: "core.chrome.projects", label: "soksak", icon: "brand-logo" });
  const settingsChip = part("div", "settingsChip", "settings-chip", {}, doc);
  settingsChip.hidden = true;
  // The project tab row is projectTabs of the spec; tabs--project names it for the frame zoom and the text size of the title bar.
  const projectBar = projectTabsApply(part("div", "projectBar", null, {}, doc));
  projectBar.classList.add("tabs--project");
  const bar = chromeBarElement(doc, { brand: [brand],
    children: [projectBar, settingsChip, chromeToolsApply(part("div", "chromeActs", "", {}, doc))] });
  bar.dataset.expose = "core.chrome.bar";
  bar.querySelector(":scope > .chrome-bar__drag").id = "winDrag";
  return bar;
}

/** The plane: the rail of the card outline, the drop preview, the picker and the focus mark, over which plane.js places the cards. */
export function plane(doc = document) {
  // The plane is planeGutter of the spec, which the stage pads by its gap and the insets of the device grid.
  const el = planeGutterElement(part("div", "plane", null, {}, doc));
  // The rail outline is planeRail of the spec, whose path plane.js sets; it draws no fill, which the native surface would hide.
  const rail = planeRailElement(doc);
  rail.id = "rail";
  rail.firstChild.id = "railPath";
  // The drop preview is planeDropPreview of the spec; the host repeats it over the surface hosts as the shape drop
  // (docs/spec/hosts.md#platform-interface).
  const drop = planeDropPreviewElement(part("div", "drop", null, {}, doc), { name: "core.drop", label: "놓을 자리" });
  drop.hidden = true;
  // The picker is pickerLayer of the spec, which plane.js applies again with the question and the grouping of each layer it opens.
  const picker = pickerLayerApply(part("div", "picker", null, { "data-native-modal": "menu" }, doc));
  picker.hidden = true;
  // The focus mark is planeFocusMark of the spec; markFocus of plane.js places it over the slot of the focused card.
  const mark = planeFocusMarkElement(part("div", "focusMark", null, {}, doc));
  mark.hidden = true;
  el.append(rail, drop, picker, mark);
  return el;
}

// generated:begin settingsTab by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the settings tab surface: the menu column and the main column side by side on bg1, in the UI font at set-text and the line height of the chrome in the document doc and returns it. */
export function settingsTabElement(doc) {
  return settingsTabApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsTab on root, an element that the caller holds, and returns root. */
export function settingsTabApply(root) {
  root.className = "settings-tab";
  return root;
}
// generated:end settingsTab

/**
 * The work area: the settings tab, mounted while the tab is in front, and the work screen with the hint of a closed settings tab, the space
 * tabs (the planes of one project), the stage with the plane, and the project tabs at the bottom (settings projectTabs = bottom). When the
 * project tabs stand on the left, the rail of the projects is created at its first place, so it starts above the space tabs.
 */
export function workArea(doc = document) {
  const area = workAreaApply(part("div", "workarea", null, {}, doc));
  // The settings tab is settingsTab of the spec (docs/spec/settings.md#pages).
  const settingsTab = settingsTabApply(part("section", "settingsTab", null, { "aria-label": "설정" }, doc));
  settingsTab.hidden = true;
  const work = workScreenApply(part("div", "work", null, {}, doc));
  const stage = planeStageElement(part("main", null, null, {}, doc));
  stage.append(plane(doc));
  // The row of the project tabs is projectRow of the spec; bar-tabs.js takes it out of the work screen while the tabs stand elsewhere.
  const bottom = projectRowApply(part("div", "projectRow", null, {}, doc), { label: "프로젝트 탭" });
  work.append(spaceRowApply(part("div", "spaceBar", null, {}, doc)), stage, bottom);
  area.append(settingsTab, work);
  return area;
}

/** The status bar of the window (the project, the cards, the theme and the mode) and the status of the home. Each is a child of the body
 * after the work area, so it stays visible while the settings tab is in front. */
export function statusBars(doc = document) {
  const bar = part("div", "statusBar", "", { "data-expose": "core.statusbar" }, doc);
  bar.hidden = true;
  const home = part("div", "homeStatus", "", { "data-expose": "core.home.status" }, doc);
  home.hidden = true;
  return [bar, home];
}

/**
 * The shell of the workbench page in its order: the background, the chrome bar, the project home, the work area and the status bars. The
 * chrome bar stands first in the document, so the title bar is on top on every screen without a flex order (F1987-60.03).
 */
export function shell(doc = document) {
  const fragment = doc.createDocumentFragment();
  fragment.append(appBackground(doc), chromeBar(doc), projectHome(doc), workArea(doc), ...statusBars(doc));
  return fragment;
}

// generated:begin activityIcon by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** The declared icon of each value of activity of activityIcon, the table of the spec. */
const activityIconIcons = Object.freeze({"attention":"activity-attention","failed":"activity-failed","running":"activity-running","idle":"activity-idle"});

/**
 * Creates the activity glyph before the name of a tab, a group header, a space tab or a project tab: attention, failed, running or idle,
 * with the activity name as label and tooltip in the document doc: the image exposed as the element name, named and tipped by label, the
 * icon of activity of the table activityIconIcons, which iconOf draws at the stroke activity.
 */
export function activityIconElement(doc, { name, activity = "idle", label, iconOf }) {
  if (!["attention","failed","running","idle"].includes(activity)) throw new Error(`activityIcon activity ${activity} is not one of attention, failed, running, idle`);
  const el = doc.createElement("span");
  el.className = "activity";
  el.setAttribute("role", "img");
  el.dataset.expose = name;
  el.dataset.activity = activity;
  el.setAttribute("aria-label", label);
  el.title = label;
  el.innerHTML = iconOf(activityIconIcons[activity], "activity");
  return el;
}
// generated:end activityIcon


/** The question of a picker, the generated pickerHead, shown above its groups; a layer with no question has no head. */
export function pickerHead(ask, doc = document) {
  return pickerHeadElement(doc, { text: ask });
}

// generated:begin pickerLayer by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the popover card of a picker layer, its question over its items, at most picker-max-h high at the frame factor, a group labelled by label in the document doc and returns it. */
export function pickerLayerElement(doc, { name, label = "", grouped = false } = {}) {
  return pickerLayerApply(doc.createElement("div"), { name, label, grouped });
}

/** Sets the class and the attributes of pickerLayer on root, an element that the caller holds, and returns root. */
export function pickerLayerApply(root, { name, label = "", grouped = false } = {}) {
  root.className = "picker";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.classList.toggle("picker--grouped", grouped);
  return root;
}
// generated:end pickerLayer

// generated:begin dialogBackdrop by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the backdrop of an open dialog over the whole window, the title bar included, under the error toasts, which takes every pointer under the dialog and blurs the window by scrim-blur in the document doc and returns it. */
export function dialogBackdropElement(doc) {
  return dialogBackdropApply(doc.createElement("div"));
}

/** Sets the class and the attributes of dialogBackdrop on root, an element that the caller holds, and returns root. */
export function dialogBackdropApply(root) {
  root.className = "dialog-backdrop";
  return root;
}
// generated:end dialogBackdrop
// generated:begin documentRoot by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
// documentRoot is the document of a workbench window, the root that holds every other part: the document of the page itself, whose rules the stylesheet holds; it has no factory.
// generated:end documentRoot
// generated:begin dialogSeat by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/**
 * Creates the seat of a plugin dialog or a modal surface, the content of the window below the title bar over every other surface in the
 * document doc, whose native surface stands at the layer dialog-seat-z.
 */
export function dialogSeatElement(doc) {
  const el = doc.createElement("div");
  el.className = "dialog-seat";
  el.dataset.nativeLayer = "30";
  return el;
}
// generated:end dialogSeat
// generated:begin layerSeat by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/**
 * Creates the seat of a layer of the plane, at the frame of the layer over the cards and under a dialog in the document doc, whose native
 * surface stands at the layer layer-seat-z.
 */
export function layerSeatElement(doc) {
  const el = doc.createElement("div");
  el.className = "layer-seat";
  el.dataset.nativeLayer = "20";
  return el;
}
// generated:end layerSeat
// generated:begin appBackground by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/**
 * Sets the class of root to the background of the window in bg, over the whole body behind every part, which the compositor cuts the native
 * surfaces out of, and returns root; its caller places root over its rectangle.
 */
export function appBackgroundElement(root) {
  root.className = "app-background";
  return root;
}
// generated:end appBackground
// generated:begin pickerHead by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the question line at the top of a picker layer, in the caption size spaced by the tracking of a section in the document doc, showing text. */
export function pickerHeadElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "picker__head";
  el.textContent = text;
  return el;
}
// generated:end pickerHead
// generated:begin pickerGroup by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the heading of a group of the picker, the map of its plane and its name at the depth of the group in the document doc and returns it. */
export function pickerGroupElement(doc, { group = "", plane, bounds = "0 0 16 10", label, children = [], depth = 0 } = {}) {
  return pickerGroupApply(doc.createElement("div"), { group, plane, bounds, label, children, depth });
}

/** Sets the class and the attributes of pickerGroup on root, an element that the caller holds, and returns root. */
export function pickerGroupApply(root, { group = "", plane, bounds = "0 0 16 10", label, children = [], depth = 0 } = {}) {
  root.className = "picker__group";
  root.style.setProperty("--depth", String(depth));
  const doc = root.ownerDocument;
  const planeEl = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  planeEl.setAttribute("viewBox", bounds);
  planeEl.setAttribute("aria-hidden", "true");
  planeEl.dataset.expose = "core.picker.group-icon";
  planeEl.dataset.key = group;
  planeEl.innerHTML = plane;
  const labelEl = doc.createElement("span");
  labelEl.className = "picker__group__label";
  labelEl.dataset.expose = "core.picker.group-name";
  labelEl.dataset.key = group;
  labelEl.textContent = label;
  root.append(planeEl, labelEl, ...children);
  return root;
}
// generated:end pickerGroup
// generated:begin pickerItem by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates an item of the picker: its icon, its name and its mark at the end of the row, at the depth of its group in the document doc, showing label, exposed as the element name. */
export function pickerItemElement(doc, { name, key = "", label, icon, bounds = "0 0 16 16", mark, depth = 0, active = false, highlighted = false, grouped = false } = {}) {
  const el = doc.createElement("button");
  el.className = "picker__item";
  el.type = "button";
  el.toggleAttribute("data-highlighted", highlighted);
  el.toggleAttribute("data-active", active);
  el.classList.toggle("picker__item--grouped", grouped);
  el.style.setProperty("--depth", String(depth));
  el.dataset.expose = name;
  el.dataset.key = key;
  const iconEl = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  iconEl.setAttribute("viewBox", bounds);
  iconEl.setAttribute("aria-hidden", "true");
  iconEl.dataset.expose = "core.picker.item-icon";
  iconEl.dataset.key = key;
  iconEl.innerHTML = icon;
  const labelEl = doc.createElement("span");
  labelEl.className = "picker__item__label";
  labelEl.dataset.expose = "core.picker.item-name";
  labelEl.dataset.key = key;
  labelEl.textContent = label;
  const markEl = doc.createElement("span");
  markEl.className = "picker__item__mark";
  markEl.textContent = mark;
  el.append(iconEl, labelEl, markEl);
  return el;
}
// generated:end pickerItem
// generated:begin workArea by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the work area below the title bar: the settings tab and the work screen, beside the columns of the project tabs in the document doc and returns it. */
export function workAreaElement(doc) {
  return workAreaApply(doc.createElement("div"));
}

/** Sets the class and the attributes of workArea on root, an element that the caller holds, and returns root. */
export function workAreaApply(root) {
  root.className = "workarea";
  return root;
}
// generated:end workArea
// generated:begin workScreen by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the work screen: the space tabs, the stage of the plane and the row of the project tabs, stacked, over which the closed settings hint is placed in the document doc and returns it. */
export function workScreenElement(doc) {
  return workScreenApply(doc.createElement("div"));
}

/** Sets the class and the attributes of workScreen on root, an element that the caller holds, and returns root. */
export function workScreenApply(root) {
  root.className = "work";
  return root;
}
// generated:end workScreen
// generated:begin projectTabs by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the row of the project tabs in the title bar, as high as the chrome row less its block padding, which clips the tabs it has no room for in the document doc and returns it. */
export function projectTabsElement(doc) {
  return projectTabsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of projectTabs on root, an element that the caller holds, and returns root. */
export function projectTabsApply(root) {
  root.className = "tabs";
  return root;
}
// generated:end projectTabs


/**
 * One item of a picker: its icon, its name and its mark, the item pickerItemElement of the spec at the depth of its heading. The item is
 * a button that its layer marks with a command; a layer of groups widens its icon slot to the map of a heading (grouped).
 */
export function pickerItem(item, heading, doc, grouped = false) {
  // An item draws its icon and its mark as given: a missing value is refused here, so the text undefined never reaches the icon slot.
  if (typeof item.svg !== "string") throw new Error(`picker item "${item.key}" has no svg: pass an icon string, empty when the item has none`);
  if (typeof item.mark !== "string") throw new Error(`picker item "${item.key}" has no mark: pass a mark string, empty when the item has none`);
  // default: an item without its own element name is a picker item, and a plugin mark is a 16-unit icon, so only an item that passes an
  // icon of another size also gives a viewBox (the default bounds of the factory).
  const b = pickerItemElement(doc, { name: item.expose ?? "core.picker.item", key: item.key, label: item.name, icon: item.svg, bounds: item.viewBox,
    // default: an item without a heading sits at depth 0.
    mark: item.mark, depth: heading?.depth ?? 0, active: item.active === true, grouped });
  if (heading) b.dataset.group = heading.id;
  return b;
}

/** The placeholder of a surface without a native host: its plugin name and the reason, over the slot. */
export function surfacePlaceholder(surfaceId, pluginName) {
  const placeholder = element("div", "surface-placeholder", `${pluginName} 표면은 네이티브 호스트가 있어야 열립니다`);
  placeholder.dataset.surfaceId = surfaceId;
  placeholder.style.cssText = "position:absolute;inset:0;display:grid;place-items:center;color:var(--muted)";
  return placeholder;
}

// generated:begin surfaceModuleHost by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/**
 * Creates the host of the view of a surface in its slot in the document doc, a box that fills its slot and names the surface id surface,
 * which a right click and a command of an element read to find the surface that holds it.
 */
export function surfaceModuleHostElement(doc, { surface }) {
  const el = doc.createElement("div");
  el.className = "surface-module-host";
  el.dataset.surface = surface;
  return el;
}
// generated:end surfaceModuleHost

/** The hidden root of the retained surface mounts, which the document keeps while a surface is unmounted. */
export function retainedRoot() {
  const root = element("div");
  root.hidden = true;
  root.dataset.retainedSurfaceMounts = "";
  return root;
}

/** The slot of one retained surface mount. */
export function retainedSlot() {
  return element("div");
}

// generated:begin chromeBrand by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the logo of the workbench at the start of the title bar in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function chromeBrandElement(doc, { name, label, icon } = {}) {
  const el = doc.createElement("button");
  el.className = "brand";
  el.type = "button";
  el.dataset.expose = name;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = iconMarkup(icon);
  return el;
}
// generated:end chromeBrand

// generated:begin chromeAct by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates an icon button of the title bar, the settings button in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function chromeActElement(doc, { name, label, icon } = {}) {
  const el = doc.createElement("button");
  el.className = "chrome-act";
  el.type = "button";
  el.dataset.expose = name;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "act");
  return el;
}
// generated:end chromeAct

// generated:begin chromeSwitch by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates a side switch of the title bar, pressed while its window sidebar shows in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function chromeSwitchElement(doc, { name, label, icon, pressed = false } = {}) {
  const el = doc.createElement("button");
  el.className = "tb-tg";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.dataset.expose = name;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "act");
  return el;
}
// generated:end chromeSwitch

// generated:begin chromeTools by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the group of tools at the end of the title bar in the document doc and returns it. */
export function chromeToolsElement(doc) {
  return chromeToolsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of chromeTools on root, an element that the caller holds, and returns root. */
export function chromeToolsApply(root) {
  root.className = "chrome-bar__acts";
  return root;
}
// generated:end chromeTools

// generated:begin chromeToolSeparator by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the thin line of the design .tb-sep between the side switches and the settings button of the title bar in the document doc. */
export function chromeToolSeparatorElement(doc) {
  const el = doc.createElement("span");
  el.className = "chrome-sep";
  el.setAttribute("aria-hidden", "true");
  return el;
}
// generated:end chromeToolSeparator

// generated:begin chromeBell by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the bell at the end of the title bar, pressed while the notice center is open, which toggles the notice center and holds the count of the unread notices over its corner in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function chromeBellElement(doc, { name, label, icon, pressed = false, count = null } = {}) {
  const el = doc.createElement("button");
  el.className = "notice-bell";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.dataset.expose = name;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "act");
  const countEl = doc.createElement("span");
  countEl.className = "notice-bell__badge";
  if (count !== null) countEl.append(count);
  el.append(countEl);
  return el;
}
// generated:end chromeBell

// generated:begin chromeBellCount by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the count of the unread notices over the corner of the bell, in focus, or in the error color while a warning or an error is unread in the document doc, showing text, in the tone of tone. */
export function chromeBellCountElement(doc, { tone = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "notice-bell__count";
  if (tone !== null) el.dataset.tone = tone;
  el.textContent = text;
  return el;
}
// generated:end chromeBellCount
// generated:begin chromeSettingsChip by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the group of the settings tab chip beside the project tabs, framed while the settings tab is in front in the document doc and returns it. */
export function chromeSettingsChipElement(doc, { active = false } = {}) {
  return chromeSettingsChipApply(doc.createElement("div"), { active });
}

/** Sets the class and the attributes of chromeSettingsChip on root, an element that the caller holds, and returns root. */
export function chromeSettingsChipApply(root, { active = false } = {}) {
  root.className = "settings-chip";
  root.toggleAttribute("data-active", active);
  return root;
}
// generated:end chromeSettingsChip
// generated:begin chromeSettingsChipOpen by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the open button of the settings tab chip, the gear and its label, in fg while the tab is in front in the document doc, showing label, exposed as the element name. */
export function chromeSettingsChipOpenElement(doc, { name, label, icon, active = false } = {}) {
  const el = doc.createElement("button");
  el.className = "settings-chip__open";
  el.type = "button";
  el.toggleAttribute("data-active", active);
  el.dataset.expose = name;
  el.insertAdjacentHTML("beforeend", designIcon(icon, "act"));
  const labelEl = doc.createElement("span");
  labelEl.className = "settings-chip__open__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end chromeSettingsChipOpen
// generated:begin chromeSettingsChipClose by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the close button of the settings tab chip in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function chromeSettingsChipCloseElement(doc, { name, label, icon } = {}) {
  const el = doc.createElement("button");
  el.className = "settings-chip__close";
  el.type = "button";
  el.dataset.expose = name;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "design");
  return el;
}
// generated:end chromeSettingsChipClose
// generated:begin chromeBarAdd by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the add button + at the end of a tab strip or of the column of the projects in the document doc, showing text, exposed as the element name. */
export function chromeBarAddElement(doc, { name, text, place = "project" } = {}) {
  if (!["project","space","column"].includes(place)) throw new Error(`chromeBarAdd place ${place} is not one of project, space, column`);
  const el = doc.createElement("button");
  el.className = "bar-tab-add";
  el.type = "button";
  el.dataset.place = place;
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end chromeBarAdd
// generated:begin chromeBar by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the header of the title bar of the window, a band of the card color with its edge under it: the brand, then the project tabs, the settings tab chip and the tools, which moves the window and keeps the room of the window controls at its start in the document doc and returns it. */
export function chromeBarElement(doc, { brand = [], children = [] } = {}) {
  return chromeBarApply(doc.createElement("header"), { brand, children });
}

/** Sets the class and the attributes of chromeBar on root, an element that the caller holds, and returns root. */
export function chromeBarApply(root, { brand = [], children = [] } = {}) {
  root.className = "chrome-bar";
  const doc = root.ownerDocument;
  const dragEl = doc.createElement("div");
  dragEl.className = "chrome-bar__drag";
  const leadEl = doc.createElement("div");
  leadEl.className = "chrome-bar__lead";
  leadEl.append(...brand);
  root.append(dragEl, leadEl, ...children);
  return root;
}
// generated:end chromeBar

// generated:begin topLayerCopy by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of a copy of a part of the main page in the layer document of the top layer, at the box of the part, in its classes and with its markup in the document doc and returns it. */
export function topLayerCopyElement(doc, { markup = "", classes = "" } = {}) {
  return topLayerCopyApply(doc.createElement("div"), { markup, classes });
}

/** Sets the class and the attributes of topLayerCopy on root, an element that the caller holds, and returns root. */
export function topLayerCopyApply(root, { markup = "", classes = "" } = {}) {
  root.className = classes === "" ? "top-layer__copy" : `top-layer__copy ${classes}`;
  root.innerHTML = markup;
  return root;
}
/** Places el, an element of topLayerCopy, at the lengths left, top, width, height in px, and returns el. */
export function topLayerCopyPlace(el, { left, top, width, height } = {}) {
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  el.style.width = `${typeof width === "number" ? `${width}px` : width}`;
  el.style.height = `${typeof height === "number" ? `${height}px` : height}`;
  return el;
}
// generated:end topLayerCopy

// generated:begin topLayerSheet by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the style of the style sheet of the layer document of the top layer, which holds the rules of the main page in the document doc and returns it. */
export function topLayerSheetElement(doc) {
  return topLayerSheetApply(doc.createElement("style"));
}

/** Sets the class and the attributes of topLayerSheet on root, an element that the caller holds, and returns root. */
export function topLayerSheetApply(root) {
  root.className = "top-layer__sheet";
  return root;
}
// generated:end topLayerSheet
// generated:begin tooltipFrame by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the frame of the tooltip of an element, the floating surface of the design (.set-pop) around the text of the tooltip: one line for each line of the text in fg at the small text size, inside the padding u-2 above and below and u-4 at the sides in the document doc and returns it. */
export function tooltipFrameElement(doc, { text, children = [] } = {}) {
  return tooltipFrameApply(doc.createElement("div"), { text, children });
}

/** Sets the class and the attributes of tooltipFrame on root, an element that the caller holds, and returns root. */
export function tooltipFrameApply(root, { text, children = [] } = {}) {
  root.className = "tooltip-frame";
  const doc = root.ownerDocument;
  const textEl = doc.createElement("span");
  textEl.className = "tooltip-frame__text";
  textEl.textContent = text;
  root.append(textEl, ...children);
  return root;
}
// generated:end tooltipFrame

// generated:begin pickerList by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block
/** Creates the div of the list of the items of the picker under its question, which scrolls while the question stays in the document doc and returns it. */
export function pickerListElement(doc) {
  return pickerListApply(doc.createElement("div"));
}

/** Sets the class and the attributes of pickerList on root, an element that the caller holds, and returns root. */
export function pickerListApply(root) {
  root.className = "picker__list";
  return root;
}
// generated:end pickerList
