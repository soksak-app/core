// The top layer of the page hosts (docs/spec/native-surfaces.md#top-layer): the parts of the main document that the transparent
// layer web view of the window draws as copies above the surface hosts, the items of the layout request for the copies that the
// layer document drew, and the relay of an activation in a copy to the real part. The main page stays the only owner of the state
// and of the real elements; the layer document holds copies.

/**
 * The parts of the top layer of doc, back to front, with ids by their place and whether they take input: each shown layer of a spec tab,
 * lowest raise first, the drop target and the chip ghost of a chip drag, which take none, then each error toast and the open notice
 * center panel. A spec layer has no view, so the page draws its tree in the seat of the layer,
 * under the native views of the cards; the gpuikit workbench sends the same layer as `spec <surface>`
 * (docs/spec/spec-renderer.md#elements-of-a-spec-surface). The picker and the debug panel are native modals, which the host draws
 * above the surfaces (docs/spec/native-modals.md), and the layer of a view is a view that the host raises, so neither is a part.
 */
export function topLayerParts(doc) {
  const layers = [...doc.querySelectorAll(".layer-seat:not([hidden])")]
    .filter((seat) => seat.querySelector(":scope > .spec-surface") !== null)
    // default: a seat without a raise was never raised.
    .sort((a, b) => Number(a.dataset.nativeRaise ?? 0) - Number(b.dataset.nativeRaise ?? 0));
  // The drop target and the chip ghost of a chip drag stand over the cards and under the toasts, and take no pointer (F1982-3).
  const drags = [["layer drop", "core.layer.drop"], ["layer ghost", "core.layer.ghost"]]
    .map(([id, name]) => [id, doc.querySelector(`[data-expose="${name}"]:not([hidden])`)])
    .filter(([, element]) => element !== null);
  const holder = doc.getElementById("toasts");
  const toasts = holder && holder.parentElement === doc.body ? [...holder.querySelectorAll(":scope > .toast")] : [];
  const panels = [...doc.body.querySelectorAll(":scope > section.notice-center")];
  return [
    ...layers.map((element) => ({ id: `spec ${element.dataset.nativeSurfaceId}`, element, input: true })),
    ...drags.map(([id, element]) => ({ id, element, input: false })),
    ...toasts.map((element, index) => ({ id: `toast ${index}`, element, input: true })),
    ...panels.map((element, index) => ({ id: index === 0 ? "notice-center" : `notice-center ${index}`, element, input: true })),
  ];
}

/**
 * The drawing of the parts for the layer document: {id, rect, radius, input?, className, html} of each part with a box, input false
 * for a part of no input.
 */
export function partDrawings(parts) {
  return parts.flatMap(({ id, element, input = true }) => {
    const box = element.getBoundingClientRect();
    if (!(box.width > 0 && box.height > 0)) return [];
    // default: a radius that does not parse, as an empty value, is the square corner.
    const radius = parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0;
    return [{
      id,
      rect: { x: box.left, y: box.top, w: box.width, h: box.height },
      radius,
      ...(input ? {} : { input: false }),
      className: element.className,
      html: element.innerHTML,
    }];
  });
}

/**
 * The items of the layout request for the drawings that the layer document drew, and the cut overlays of every other drawing that takes
 * input. A drawing of no input is no cut, because a cut takes the pointer and hides the view below it, so it shows from the revision
 * that draws it (docs/spec/native-surfaces.md#top-layer).
 */
export function splitTopLayer(drawings, drawn) {
  const items = [];
  const cuts = [];
  for (const { id, rect, radius, input } of drawings) {
    if (drawn.has(id)) items.push({ id, rect, radius, ...(input === false ? { input } : {}) });
    else if (input !== false) cuts.push({ x: rect.x, y: rect.y, w: rect.w, h: rect.h, cut: true });
  }
  return { items, cuts };
}

/** The element at path, the indexes of the children from the root of a part, or null. */
export function elementAt(root, path) {
  let node = root;
  for (const index of path) {
    // default: an index past the children names no element.
    node = node.children[index] ?? null;
    if (!node) return null;
  }
  return node;
}

/** The path of element from root, the indexes of the children, or null when root does not hold it. */
export function pathOf(root, element) {
  const path = [];
  let node = element;
  while (node && node !== root) {
    const parent = node.parentElement;
    if (!parent) return null;
    path.unshift([...parent.children].indexOf(node));
    node = parent;
  }
  return node === root ? path : null;
}

/**
 * The state of the top layer of a window: the last drawing sent to the host and the drawings that the layer document reported.
 * send(argument) is the host call topLayerDraw; it returns a promise.
 */
export function createTopLayer(send) {
  let revision = 0;
  let sentParts = null;
  let sentCss = null;
  let sentViewport = null;
  // The ids of the parts of each sent revision until the layer document reports it, and the ids of the last drawn revision.
  const pending = new Map();
  let drawnIds = new Set();
  let drawnRevision = 0;
  return {
    /**
     * Sends the drawings, the viewport of the page and the style sheets text when one of them changed. css is the text or a function
     * that reads it, called only for a drawing that changed, so a placement of every frame of a drag reads no sheet.
     */
    draw(drawings, css, viewport) {
      const parts = JSON.stringify(drawings);
      // default: a page that has no viewport yet sends null.
      const view = JSON.stringify(viewport ?? null);
      if (parts === sentParts && view === sentViewport && (typeof css === "function" || css === sentCss)) return undefined;
      const text = typeof css === "function" ? css() : css;
      revision += 1;
      const argument = {
        revision,
        ...(text !== sentCss ? { css: text } : {}),
        ...(viewport ? { viewport } : {}),
        parts: drawings,
      };
      sentParts = parts;
      sentViewport = view;
      sentCss = text;
      pending.set(revision, new Set(drawings.map(({ id }) => id)));
      return send(argument);
    },
    /** The layer document drew the revision; older reports change nothing. */
    drawn(reported) {
      if (reported <= drawnRevision || !pending.has(reported)) return;
      drawnRevision = reported;
      drawnIds = pending.get(reported);
      for (const key of [...pending.keys()]) if (key <= reported) pending.delete(key);
    },
    split(drawings) {
      return splitTopLayer(drawings, drawnIds);
    },
    /** The pick of the layer document, {part, path}, when it names the current revision, else null. */
    pick({ revision: of, part, path }) {
      if (of !== revision || typeof part !== "string" || !Array.isArray(path)) return null;
      return { part, path };
    },
  };
}

/**
 * The top layer of one placement, {items, cuts} (docs/spec/native-surfaces.md#top-layer). A host that has not stated
 * top-layer-ready (ready false) draws no layer, so every drawing stays a cut and nothing is sent. While a modal or a dialog surface
 * holds the window (held), the modal holds the toasts and decides the pointer, so the layer is sent empty and nothing is cut.
 * Otherwise the drawings are sent, the drawn ones are items and the others cuts. css is the style sheets text or a function that
 * reads it, and viewport the size of the page, which the layer web view takes.
 */
export function topLayerRequest({ ready, held, drawings, layer, css, viewport }) {
  if (!ready) return held ? { items: [], cuts: [] } : splitTopLayer(drawings, new Set());
  // The send writes its own failure (tellInTurn); the placement does not wait for the layer document.
  layer.draw(held ? [] : drawings, css, viewport);
  return held ? { items: [], cuts: [] } : layer.split(drawings);
}
