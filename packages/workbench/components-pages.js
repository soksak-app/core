// The page components of the settings tab: the theme swatch grid, the folder control, the look preview, the setup rows and the scope
// segment (docs/spec/settings.md#pages). Each draws the markup of the settings design with the classes of settings.css; the pages
// compose these components and create no element of their own.
import { cardHeadDotElement } from "./components-card.js";
import { setupSummaryElement } from "./components-home.js";
import { controlsFolderElement, formPath } from "./components-form.js";
import { theme } from "./settings-components.js";

/**
 * The swatch grid of the themes in one mode: the Theme of the component set (settings-components.js), the one drawing of a theme swatch;
 * the press of a swatch runs core.settings.theme with its name (docs/spec/settings.md#controls).
 */
export function themeGridOf(themes, { mode, now, scope }) {
  return theme({ themes, now, mode, scope });
}

/** The folder control: the path and the button that chooses another folder (docs/spec/settings.md#controls). Its class is not set-folder,
 * the class of the folder caption of the page head (settingsHeadFolder), whose rule is the look of the caption. */
export function folderBox(children) {
  const wrap = controlsFolderElement(document);
  wrap.append(...children);
  return wrap;
}

/** The path of a folder control, the path of the design (.set-path), with the whole path as its title (docs/spec/settings.md#controls). */
export function folderPath(text) {
  return formPath(document, { text });
}

// generated:begin settingsPreview by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the box of the look preview, set-preview-height high on bg0 in the rule line at the set-preview-radius corner, which lays its two sample cards side by side the gutter apart and inside its edge, so at the gap 0 the cards share one line; a group named by its label, which no text shows, a group named label, in the document doc and returns it. */
export function settingsPreviewElement(doc, { label = "" } = {}) {
  return settingsPreviewApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of settingsPreview on root, an element that the caller holds, and returns root. */
export function settingsPreviewApply(root, { label = "" } = {}) {
  root.className = "set-preview";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end settingsPreview

// generated:begin settingsPreviewCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one sample card of the look preview, which takes an equal share of the width of the box: a column on bg1 in the edge line at the radius of a card, square at the seam, clipped to it, that holds the head and the body; at the seam it stands one line back over the card before it, so the two share one line in the document doc and returns it. */
export function settingsPreviewCardElement(doc) {
  return settingsPreviewCardApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPreviewCard on root, an element that the caller holds, and returns root. */
export function settingsPreviewCardApply(root) {
  root.className = "set-preview__card";
  return root;
}
// generated:end settingsPreviewCard

// generated:begin settingsPreviewHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the head of a sample card of the look preview, the metrics of a card head: head-h high, padded by card-head-pad at each side, with the dot of a card head and the name card-head-gap apart, which its caller gives, over its rule line, in the mono font of the font setting at card-tab-at-base in fg2 in the document doc and returns it. */
export function settingsPreviewHeadElement(doc) {
  return settingsPreviewHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPreviewHead on root, an element that the caller holds, and returns root. */
export function settingsPreviewHeadApply(root) {
  root.className = "set-preview__head";
  return root;
}
// generated:end settingsPreviewHead

// generated:begin settingsPreviewBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the body of a sample card of the look preview: its sample lines, which keep their line breaks and break no line, clipped by the card, padded by set-preview-pad-y and u-6, in the font of the font setting at the size setting with the line set-preview-line-height in fg2 in the document doc and returns it. */
export function settingsPreviewBodyElement(doc) {
  return settingsPreviewBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPreviewBody on root, an element that the caller holds, and returns root. */
export function settingsPreviewBodyApply(root) {
  root.className = "set-preview__body";
  return root;
}
// generated:end settingsPreviewBody

// generated:begin settingsPreviewName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the name in the head of a sample card of the look preview, on one line in the mono font of the font setting at card-tab-at-base in fg2 in the document doc, showing text. */
export function settingsPreviewNameElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-preview__name";
  el.textContent = text;
  return el;
}
// generated:end settingsPreviewName

// generated:begin settingsPreviewLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one sample line of the look preview, its spans next to each other with no space between them in the document doc and returns it. */
export function settingsPreviewLineElement(doc) {
  return settingsPreviewLineApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPreviewLine on root, an element that the caller holds, and returns root. */
export function settingsPreviewLineApply(root) {
  root.className = "set-preview__line";
  return root;
}
// generated:end settingsPreviewLine

// generated:begin settingsPreviewSpan by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates one span of a sample line of the look preview by its tone: plain in fg2, the color of its body, bold in fg at weight-strong, and accent in rail in the document doc, showing text. */
export function settingsPreviewSpanElement(doc, { text, tone = "plain" } = {}) {
  if (!["plain","bold","accent"].includes(tone)) throw new Error(`settingsPreviewSpan tone ${tone} is not one of plain, bold, accent`);
  const el = doc.createElement("span");
  el.className = "set-preview__span";
  el.dataset.tone = tone;
  el.textContent = text;
  return el;
}
// generated:end settingsPreviewSpan

/**
 * The preview of the look page: the cards with the applied values. The label of its group is its accessible name and no title shows it
 * (docs/spec/settings.md#look).
 */
export function previewBox(label, children) {
  const preview = settingsPreviewElement(document, { label });
  preview.append(...children);
  return preview;
}

/**
 * The body of a sample card, settingsPreviewBody: each part is plain text, or a [tone, text] pair for a span of the design,
 * settingsPreviewSpan of the tone bold for the name and accent for the dot. The body keeps its line breaks (docs/spec/settings.md#pages).
 */
function previewBody(parts) {
  const body = settingsPreviewBodyElement(document);
  for (const part of parts) {
    if (typeof part === "string") body.append(part);
    else body.append(settingsPreviewSpanElement(document, { text: part[1], tone: part[0] }));
  }
  return body;
}

/**
 * The two sample cards of the look preview with the sample text and spans of the design, as its miniPreview draws them, in the box named
 * by label (docs/spec/settings.md#look).
 */
export function lookPreviewBox(label) {
  return previewBox(label, [
    previewCard([previewHead("터미널"), previewBody([["bold", "~/project1"], " $ sok status\n", ["accent", "●"], " 3 cards · 2 agents"])]),
    previewCard([previewHead("브라우저"), previewBody(["localhost:5173\n", ["bold", "200"], " GET /settings"])]),
  ]);
}

/** One card of the look preview (docs/spec/settings.md#pages). */
export function previewCard(children) {
  const card = settingsPreviewCardElement(document);
  card.append(...children);
  return card;
}

/** The head of a card of the look preview: the accent dot of a card head and the name of the card (docs/spec/settings.md#look). */
export function previewHead(name) {
  const head = settingsPreviewHeadElement(document);
  head.append(cardHeadDotElement(document), name);
  return head;
}

/** The buttons of the agent page below its rows (docs/spec/settings.md#agents). */
export function setupActions(children) {
  const actions = setupSummaryElement(document);
  actions.append(...children);
  return actions;
}

