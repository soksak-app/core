// The layer document of the top layer of the page hosts (docs/spec/native-surfaces.md#top-layer): it draws the copies of the parts
// that the main page sends (top-layer.js) at their boxes, and names the part and the path of a click for the relay to the page.

/** Draws content {revision, css?, parts} in doc: the style sheets text when given, and one positioned copy of each part. */
export function renderTopLayer(doc, content) {}

/** The pick of a click on target in doc: {part, path}, or null outside every copy. */
export function pickOf(doc, target) {
  return null;
}
