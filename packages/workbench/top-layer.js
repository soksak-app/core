// The top layer of the page hosts (docs/spec/native-surfaces.md#top-layer): the parts of the main document that the transparent
// layer web view of the window draws as copies above the surface hosts, the items of the layout request for the copies that the
// layer document drew, and the relay of an activation in a copy to the real part.

/** The parts of the top layer of doc: each error toast and the open notice center panel, back to front. */
export function topLayerParts(doc) {
  return [];
}

/** The drawing of the parts for the layer document: {id, rect, radius, className, html} of each part with a box. */
export function partDrawings(parts) {
  return [];
}

/** The items of the layout request for the drawings that the layer document drew, and the cut overlays of every other drawing. */
export function splitTopLayer(drawings, drawn) {
  return { items: [], cuts: [] };
}

/** The element at path, the indexes of the children from the root of a part, or null. */
export function elementAt(root, path) {
  return null;
}

/** The path of element from root, the indexes of the children, or null when root does not hold it. */
export function pathOf(root, element) {
  return null;
}

/**
 * The state of the top layer of a window: the last drawing sent to the host and the drawings that the layer document reported.
 * send(argument) is the host call topLayerDraw; it returns a promise.
 */
export function createTopLayer(send) {
  return {
    draw() {},
    drawn() {},
    split(drawings) { return splitTopLayer(drawings, new Set()); },
    pick() { return null; },
  };
}
