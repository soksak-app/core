// The page components of the settings tab: the theme swatches, the folder control, the look preview, the setup rows and the scope
// segment (docs/spec/settings.md#pages). Each draws the markup of the settings design with the classes of settings.css; the pages
// compose these components and create no element of their own.
import { mark } from "./commands.js";

/** Creates an element with a class and a text. */
function element(tag, className, text = null) {
  const el = document.createElement(tag);
  el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/**
 * The swatch of one theme, drawn in the colors of that theme. It runs core.settings.theme with its name and the scope it writes; a gap of
 * 0 keeps a 1px line between the two cards (docs/spec/settings.md#pages).
 */
export function themeSwatch({ name, pressed, scope, colors: c, slit, between, radius }) {
  const el = element("button", "th");
  el.type = "button";
  el.dataset.expose = "core.settings-tab.theme";
  el.dataset.key = `theme:${name}`;
  el.dataset.on = String(pressed);
  el.setAttribute("aria-pressed", String(pressed));
  mark(el, "core.settings.theme", { name, scope });
  el.innerHTML =
    `<span class="th__box" style="background:${c.bg};border-color:${c.edge}">` +
    `<span class="th__rail" style="background:${c.rail}"></span>` +
    `<span class="th__pair" style="gap:${slit}px;background:${between}">` +
      `<span class="th__card" style="background:${c.card};border-color:${c.edge};border-radius:${radius}px">` +
        `<span class="th__dot" style="background:${c.focus}"></span></span>` +
      `<span class="th__card" style="background:${c.card};border-color:${c.edge};border-radius:${radius}px"></span>` +
    `</span></span>` +
    `<span class="th__name">${name}</span>`;
  return el;
}

/**
 * The swatch grid of the themes in one mode, each swatch in its colors; the press of a swatch runs core.settings.theme with its name
 * (docs/spec/settings.md#controls). The gap of a theme sets the slit between its two cards, and a gap of 0 keeps a 1px line.
 */
export function themeGridOf(themes, { mode, now, scope }) {
  return themeGridBox(themes.map((theme) => {
    const c = theme[mode];
    const gap = parseFloat(theme.shape.gap);
    const slit = gap === 0 ? 1 : Math.max(2, Math.round(gap / 4));
    const between = gap === 0 ? c.rule : c.bg;
    const radius = Math.min(parseFloat(theme.shape.r) / 2, 5);
    return themeSwatch({ name: theme.name, pressed: theme.name === now, scope, colors: c, slit, between, radius });
  }));
}

/** The swatch grid of the themes (docs/spec/settings.md#controls). */
export function themeGridBox(children) {
  const grid = element("div", "th-grid");
  grid.append(...children);
  return grid;
}

/** The folder control: the path and the button that chooses another folder (docs/spec/settings.md#controls). */
export function folderBox(children) {
  const wrap = element("div", "set-folder");
  wrap.append(...children);
  return wrap;
}

/** The path of a folder control, the path of the design (.set-path), with the whole path as its title (docs/spec/settings.md#controls). */
export function folderPath(text) {
  const path = element("span", "set-path", text);
  path.title = text;
  return path;
}

/** The preview of the look page: the cards with the applied values (docs/spec/settings.md#pages). */
export function previewBox(children) {
  const preview = element("div", "set-preview");
  preview.append(...children);
  return preview;
}

/**
 * The body of a sample card: each part is plain text, or a [tag, text] pair for a span of the design (`b` is the name, `em` the dot).
 * The body keeps its line breaks (docs/spec/settings.md#pages).
 */
function previewBody(parts) {
  const body = element("div", "set-preview__body");
  for (const part of parts) {
    if (typeof part === "string") body.append(part);
    else body.append(element(part[0], "", part[1]));
  }
  return body;
}

/** The two sample cards of the look preview with the sample text and spans of the design, as its miniPreview draws them (docs/spec/settings.md#pages). */
export function lookPreviewBox() {
  return previewBox([
    previewCard([previewLine("set-preview__head", "터미널"), previewBody([["b", "~/project1"], " $ sok status\n", ["em", "●"], " 3 cards · 2 agents"])]),
    previewCard([previewLine("set-preview__head", "브라우저"), previewBody(["localhost:5173\n", ["b", "200"], " GET /settings"])]),
  ]);
}

/** One card of the look preview (docs/spec/settings.md#pages). */
export function previewCard(children) {
  const card = element("div", "set-preview__card");
  card.append(...children);
  return card;
}

/** One line of a card of the look preview, with its class and its text (docs/spec/settings.md#pages). */
export function previewLine(className, text) {
  return element("div", className, text);
}

/** The control of one setup part: its state and its file (docs/spec/settings.md#agents). */
export function setupControl(children) {
  const control = element("span", "set-setup");
  control.append(...children);
  return control;
}

/** The buttons of the agent page below its rows (docs/spec/settings.md#agents). */
export function setupActions(children) {
  const actions = element("div", "set-actions");
  actions.append(...children);
  return actions;
}

