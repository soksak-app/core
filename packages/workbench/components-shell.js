// The components of the workbench shell: the brand logo, the activity icon of a tab or group, the dialog seat, the picker, the surface
// status and the surface placeholder and host, and the retained surface mounts. Each object of these modules is drawn here once, and the
// modules compose these components. A component carries its element name, and a command is bound by the module that owns it.
import declaration from "./workbench.json" with { type: "json" };
import { CHROME } from "./chrome-metrics.js";

/** Creates an element with a class and a text, in the document that owns the picker or the page. */
function element(tag, className = "", text = null, doc = document) {
  const el = doc.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** Draws the brand logo, the one declaration of both workbenches, in the logo element of the chrome bar. */
export function drawBrandLogo(logo) {
  logo.setAttribute("viewBox", CHROME["brand-logo-box"]);
  logo.innerHTML = declaration.icons["brand-logo"];
}

/** The activity icon of a tab or a group: an image that the activity names, with its expose name. */
export function activityIcon(expose) {
  const icon = element("span", "activity");
  icon.dataset.expose = expose;
  icon.setAttribute("role", "img");
  return icon;
}

/** Draws the glyph of an activity into icon, from the body of a declared icon. */
export function activityGlyph(icon, body) {
  icon.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true">${body}</svg>`;
}

/** The seat of a dialog: the slot that the dialog surface is placed in, over every other surface. */
export function dialogSeat() {
  return element("div", "dialog-seat slot");
}

/** The question of a picker, shown above its groups; a layer with no question has no head. */
export function pickerHead(ask, doc) {
  return element("div", "picker__head", ask, doc);
}

/** The heading of a picker group: its icon and its name, at the depth of the group. */
export function pickerGroup(heading, doc) {
  const title = element("div", "picker__group", null, doc);
  title.dataset.group = heading.id;
  title.style.setProperty("--depth", String(heading.depth));
  title.innerHTML = `<svg data-expose="core.picker.group-icon" viewBox="0 0 16 10" aria-hidden="true">${heading.map}</svg>` +
    '<span class="picker__group-name" data-expose="core.picker.group-name"></span>';
  title.querySelector(".picker__group-name").textContent = heading.name;
  return title;
}

/** One item of a picker: its icon, its name and its mark. The item is a button that its layer marks with a command. */
export function pickerItem(item, heading, doc) {
  // An item draws its icon and its mark as given: a missing value is refused here, so the text undefined never reaches the icon slot.
  if (typeof item.svg !== "string") throw new Error(`picker item "${item.key}" has no svg: pass an icon string, empty when the item has none`);
  if (typeof item.mark !== "string") throw new Error(`picker item "${item.key}" has no mark: pass a mark string, empty when the item has none`);
  const b = element("button", "picker__item", null, doc);
  // default: an item without its own element name is a picker item.
  b.dataset.expose = item.expose ?? "core.picker.item";
  b.type = "button";
  b.dataset.key = item.key;
  b.dataset.active = String(item.active === true);
  if (heading) {
    b.dataset.group = heading.id;
    b.style.setProperty("--depth", String(heading.depth));
  }
  // default: a plugin mark is a 16-unit icon, and only an item that passes an icon of another size also gives a viewBox.
  const box = item.viewBox === undefined ? "0 0 16 16" : item.viewBox;
  b.innerHTML = `<svg data-expose="core.picker.item-icon" viewBox="${box}" aria-hidden="true">${item.svg}</svg>` +
    '<span class="picker__name" data-expose="core.picker.item-name"></span><small></small>';
  b.querySelector(".picker__name").textContent = item.name;
  b.querySelector("small").textContent = item.mark;
  return b;
}

/** The state indicator of a surface, in the status row of its card. It is shown while the surface is not ready. */
export function surfaceStatusIndicator() {
  const indicator = element("span", "surface-status");
  indicator.dataset.surfaceStatus = "loading";
  indicator.setAttribute("aria-live", "polite");
  return indicator;
}

/** The reload button of a surface that shows its error; it runs core.tab.reload of its tab. */
export function surfaceReloadButton(surface) {
  const reload = element("button", "surface-status__reload", "다시 불러오기");
  reload.type = "button";
  reload.dataset.surfaceReload = surface;
  reload.dataset.expose = "core.tab.reload";
  return reload;
}

/** The placeholder of a surface without a native host: its plugin name and the reason, over the slot. */
export function surfacePlaceholder(surfaceId, pluginName) {
  const placeholder = element("div", "surface-placeholder", `${pluginName} 표면은 네이티브 호스트가 있어야 열립니다`);
  placeholder.dataset.surfaceId = surfaceId;
  placeholder.style.cssText = "position:absolute;inset:0;display:grid;place-items:center;color:var(--muted)";
  return placeholder;
}

/** The host of a surface in its slot: a native region that the surface fills. */
export function surfaceModuleHost(surfaceId) {
  const host = element("div", "surface-module-host");
  // A right click and a command of an element find the surface that holds the element through this attribute.
  host.dataset.surface = surfaceId;
  // The text scale is set by .surface-module-host in app.css (docs/spec/text-size.md).
  host.style.cssText = "position:absolute;inset:0;overflow:hidden";
  return host;
}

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
