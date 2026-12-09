// The layer document of the top layer of the page hosts (docs/spec/native-surfaces.md#top-layer): it draws the copies of the parts
// that the main page sends (top-layer.js) at their boxes, and names the part and the path of a click for the relay to the page.
import { pathOf } from "./top-layer.js";
import { topLayerCopyElement, topLayerCopyPlace, topLayerSheetElement } from "./components-shell.js";

/**
 * Draws content {revision, css?, parts} in doc: the style sheets text when given, in the generated topLayerSheet, and one copy of each
 * part, the generated topLayerCopy placed at the box of the part.
 */
export function renderTopLayer(doc, content) {
  let style = doc.getElementById("top-layer-css");
  if (!style) {
    style = topLayerSheetElement(doc);
    style.id = "top-layer-css";
    doc.head.append(style);
  }
  if (typeof content.css === "string") style.textContent = content.css;
  const copies = content.parts.map(({ id, rect, className, html }) => {
    const copy = topLayerCopyPlace(topLayerCopyElement(doc, { markup: html, classes: className }), { left: rect.x, top: rect.y, width: rect.w, height: rect.h });
    copy.dataset.part = id;
    return copy;
  });
  doc.body.replaceChildren(...copies);
}

/** The pick of a click on target in doc: {part, path}, or null outside every copy. */
export function pickOf(doc, target) {
  // silent: a target that is no element (a text node) holds no part.
  const copy = target?.closest?.("[data-part]");
  if (!copy || copy.parentElement !== doc.body) return null;
  const path = pathOf(copy, target);
  return path ? { part: copy.dataset.part, path } : null;
}
