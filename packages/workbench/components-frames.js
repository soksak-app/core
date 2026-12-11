// The page shapes of the frames that the plugin kit draws in the document of a view (docs/spec/components/frames.json).

// generated:begin modalHead by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the head of a modal above its card: its title, the count of the waiting modals and its two buttons in one row in the document doc and returns it. */
export function modalHeadElement(doc) {
  return modalHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of modalHead on root, an element that the caller holds, and returns root. */
export function modalHeadApply(root) {
  root.className = "sok-modal__head";
  return root;
}
// generated:end modalHead

// generated:begin modalTitle by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the title of the head of a modal, one line that ends in an ellipsis in the document doc, showing text. */
export function modalTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "sok-modal__title";
  el.textContent = text;
  return el;
}
// generated:end modalTitle

// generated:begin modalWaiting by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the count of the modals that wait after the shown one, in the head of a modal in the document doc, showing text. */
export function modalWaitingElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "sok-modal__waiting";
  el.textContent = text;
  return el;
}
// generated:end modalWaiting

// generated:begin modalPlaces by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the row of the other places of a modal below its head, which wraps its buttons in the document doc and returns it. */
export function modalPlacesElement(doc) {
  return modalPlacesApply(doc.createElement("div"));
}

/** Sets the class and the attributes of modalPlaces on root, an element that the caller holds, and returns root. */
export function modalPlacesApply(root) {
  root.className = "sok-modal__places";
  return root;
}
// generated:end modalPlaces

// generated:begin modalPlacesCaption by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the caption of the row of the other places of a modal in the document doc, showing text. */
export function modalPlacesCaptionElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "sok-modal__caption";
  el.textContent = text;
  return el;
}
// generated:end modalPlacesCaption

// generated:begin layerHead by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the head of a layer at the top of the view of its tab: the tab chip, the badge, the move area, the slots of the home and the overlays and the two buttons in one row over the window in the document doc and returns it. */
export function layerHeadElement(doc) {
  return layerHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerHead on root, an element that the caller holds, and returns root. */
export function layerHeadApply(root) {
  root.className = "sok-layer__head";
  return root;
}
/** Places el, an element of layerHead, at the lengths  in px, and returns el. */
export function layerHeadPlace(el, {  } = {}) {
  el.style.left = "0px";
  el.style.top = "0px";
  el.style.right = "0px";
  return el;
}
// generated:end layerHead

// generated:begin layerChip by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the tab chip of the head of a layer, which a drag carries onto a card: the grip, the icon of the plugin, the activity dot and the title in the document doc and returns it. */
export function layerChipElement(doc, { grip, children = [] } = {}) {
  return layerChipApply(doc.createElement("div"), { grip, children });
}

/** Sets the class and the attributes of layerChip on root, an element that the caller holds, and returns root. */
export function layerChipApply(root, { grip, children = [] } = {}) {
  root.className = "sok-layer__chip";
  const doc = root.ownerDocument;
  root.insertAdjacentHTML("beforeend", grip);
  root.append(...children);
  return root;
}
// generated:end layerChip


// generated:begin layerChipIcon by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the box of the declared icon of the plugin in the tab chip of a layer in the document doc and returns it. */
export function layerChipIconElement(doc, { markup = "" } = {}) {
  return layerChipIconApply(doc.createElement("div"), { markup });
}

/** Sets the class and the attributes of layerChipIcon on root, an element that the caller holds, and returns root. */
export function layerChipIconApply(root, { markup = "" } = {}) {
  root.className = "sok-layer__icon";
  root.innerHTML = markup;
  return root;
}
// generated:end layerChipIcon

// generated:begin layerChipTitle by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the title of the tab chip of a layer, one line that ends in an ellipsis in the document doc, showing text. */
export function layerChipTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "sok-layer__title";
  el.textContent = text;
  return el;
}
// generated:end layerChipTitle

// generated:begin layerMove by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the move area of the head of a layer, the room that its buttons leave, which a drag moves the layer by in the document doc and returns it. */
export function layerMoveElement(doc) {
  return layerMoveApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerMove on root, an element that the caller holds, and returns root. */
export function layerMoveApply(root) {
  root.className = "sok-layer__move";
  return root;
}
// generated:end layerMove

// generated:begin layerSlot by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of a slot of the head of a layer, the badge, the home button or the overlay toggles, whose items stand in the head in the document doc and returns it. */
export function layerSlotElement(doc) {
  return layerSlotApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerSlot on root, an element that the caller holds, and returns root. */
export function layerSlotApply(root) {
  root.className = "sok-layer__slot";
  return root;
}
// generated:end layerSlot

// generated:begin layerLine by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the line around the view of a layer, over its edges, which takes no pointer in the document doc and returns it. */
export function layerLineElement(doc) {
  return layerLineApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerLine on root, an element that the caller holds, and returns root. */
export function layerLineApply(root) {
  root.className = "sok-layer__line";
  return root;
}
// generated:end layerLine

// generated:begin layerEdge by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of an edge of a layer, which a drag resizes the layer by: a strip at a side of the window or a square at a corner in the document doc and returns it. */
export function layerEdgeElement(doc, { edge = "n" } = {}) {
  if (!["n","s","e","w","ne","nw","se","sw"].includes(edge)) throw new Error(`layerEdge edge ${edge} is not one of n, s, e, w, ne, nw, se, sw`);
  return layerEdgeApply(doc.createElement("div"), { edge });
}

/** Sets the class and the attributes of layerEdge on root, an element that the caller holds, and returns root. */
export function layerEdgeApply(root, { edge = "n" } = {}) {
  root.className = "sok-layer__edge";
  root.dataset.edge = edge;
  return root;
}
/** Places el, an element of layerEdge, at the lengths  in px by edge, and returns el. */
export function layerEdgePlace(el, { edge = "n" } = {}) {
  el.style.left = edge === "n" ? "var(--layer-edge-corner)" : edge === "s" ? "var(--layer-edge-corner)" : edge === "e" ? "" : edge === "w" ? "0px" : edge === "ne" ? "" : edge === "nw" ? "0px" : edge === "se" ? "" : edge === "sw" ? "0px" : "";
  el.style.top = edge === "n" ? "0px" : edge === "s" ? "" : edge === "e" ? "var(--layer-edge-corner)" : edge === "w" ? "var(--layer-edge-corner)" : edge === "ne" ? "0px" : edge === "nw" ? "0px" : edge === "se" ? "" : edge === "sw" ? "" : "";
  el.style.width = edge === "n" ? "" : edge === "s" ? "" : edge === "e" ? "var(--layer-edge-w)" : edge === "w" ? "var(--layer-edge-w)" : edge === "ne" ? "var(--layer-edge-corner)" : edge === "nw" ? "var(--layer-edge-corner)" : edge === "se" ? "var(--layer-edge-corner)" : edge === "sw" ? "var(--layer-edge-corner)" : "";
  el.style.height = edge === "n" ? "var(--layer-edge-w)" : edge === "s" ? "var(--layer-edge-w)" : edge === "e" ? "" : edge === "w" ? "" : edge === "ne" ? "var(--layer-edge-corner)" : edge === "nw" ? "var(--layer-edge-corner)" : edge === "se" ? "var(--layer-edge-corner)" : edge === "sw" ? "var(--layer-edge-corner)" : "";
  el.style.right = edge === "n" ? "var(--layer-edge-corner)" : edge === "s" ? "var(--layer-edge-corner)" : edge === "e" ? "0px" : edge === "w" ? "" : edge === "ne" ? "0px" : edge === "nw" ? "" : edge === "se" ? "0px" : edge === "sw" ? "" : "";
  el.style.bottom = edge === "n" ? "" : edge === "s" ? "0px" : edge === "e" ? "var(--layer-edge-corner)" : edge === "w" ? "var(--layer-edge-corner)" : edge === "ne" ? "" : edge === "nw" ? "" : edge === "se" ? "0px" : edge === "sw" ? "0px" : "";
  return el;
}
// generated:end layerEdge

// generated:begin frameSheet by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the style of the style sheet of a frame of a view, which holds the rules of the frame in the document of the view or in the shadow root of its head in the document doc and returns it. */
export function frameSheetElement(doc) {
  return frameSheetApply(doc.createElement("style"));
}

/** Sets the class and the attributes of frameSheet on root, an element that the caller holds, and returns root. */
export function frameSheetApply(root) {
  root.className = "sok-frame-sheet";
  return root;
}
// generated:end frameSheet

// generated:begin kitSheet by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the style of the style sheet of the view component kit in a root without adopted style sheets, which holds the rules of the kit in the document of a view or in a shadow root in the document doc and returns it. */
export function kitSheetElement(doc) {
  return kitSheetApply(doc.createElement("style"));
}

/** Sets the class and the attributes of kitSheet on root, an element that the caller holds, and returns root. */
export function kitSheetApply(root) {
  root.className = "set-kit-sheet";
  return root;
}
// generated:end kitSheet
