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

// generated:begin layerFrame by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the host of the frame of a layer in the document of its view: the head over the top of the window and the body of the page below it, the element sok-layer-frame over the window, in the document doc and returns it. */
export function layerFrameElement(doc) {
  const el = doc.createElement("sok-layer-frame");
  el.className = "sok-layer__host";
  return el;
}

/** Marks root, the root element of the document of a view, as the document of the frame of a layer in the document of its view: the head over the top of the window and the body of the page below it, or unmarks it while on is false, and returns root. */
export function layerFrameApply(root, on = true) {
  root.classList.toggle("sok-layer", on);
  return root;
}
// generated:end layerFrame

// generated:begin modalFrame by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the host of the frame of a modal in the document of its view: the window dimmed, the head above the card and the body of the page as the card below it, the element sok-modal-frame over the window, in the document doc and returns it. */
export function modalFrameElement(doc) {
  const el = doc.createElement("sok-modal-frame");
  el.className = "sok-modal__host";
  return el;
}

/** Marks root, the root element of the document of a view, as the document of the frame of a modal in the document of its view: the window dimmed, the head above the card and the body of the page as the card below it, or unmarks it while on is false, and returns root. */
export function modalFrameApply(root, on = true) {
  root.classList.toggle("sok-modal", on);
  return root;
}

/** Sets on root the top of the body of the frame of a modal in the document of its view: the window dimmed, the head above the card and the body of the page as the card below it in px, the bottom of its head that the caller measures, or clears it for null and returns root. */
export function modalFramePlace(root, { top = null } = {}) {
  if (top === null) root.style.removeProperty("--sok-modal-top");
  else root.style.setProperty("--sok-modal-top", `${top}px`);
  return root;
}
// generated:end modalFrame

// generated:begin dialogFrame by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the host of the backdrop of a dialog in the document of its view: the window dimmed under the card that the page of the dialog draws, the element sok-dialog-frame over the window, in the document doc and returns it. */
export function dialogFrameElement(doc) {
  const el = doc.createElement("sok-dialog-frame");
  el.className = "sok-dialog__host";
  return el;
}

/** Marks root, the root element of the document of a view, as the document of the backdrop of a dialog in the document of its view: the window dimmed under the card that the page of the dialog draws, or unmarks it while on is false, and returns root. */
export function dialogFrameApply(root, on = true) {
  root.classList.toggle("sok-dialog", on);
  return root;
}
// generated:end dialogFrame

// generated:begin viewTheme by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Sets the theme of a view, the scheme and the theme tokens that the host sends, the theme {scheme, tokens} that the host sends, on root, the root element of a document, and returns root. */
export function viewThemeApply(root, { scheme, tokens }) {
  root.style.colorScheme = scheme;
  for (const [token, value] of Object.entries(tokens)) root.style.setProperty(token, value);
  return root;
}
// generated:end viewTheme

// generated:begin modalBox by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the frame of a modal that the window draws around the tree of a spec surface: the head, the places and the card in the document doc and returns it. */
export function modalBoxElement(doc) {
  return modalBoxApply(doc.createElement("div"));
}

/** Sets the class and the attributes of modalBox on root, an element that the caller holds, and returns root. */
export function modalBoxApply(root) {
  root.className = "modal-box";
  return root;
}
// generated:end modalBox

// generated:begin modalSeat by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the seat of the card of a modal that the window draws, the height that the head and the places leave in the document doc and returns it. */
export function modalSeatElement(doc) {
  return modalSeatApply(doc.createElement("div"));
}

/** Sets the class and the attributes of modalSeat on root, an element that the caller holds, and returns root. */
export function modalSeatApply(root) {
  root.className = "modal-box__seat";
  return root;
}
// generated:end modalSeat

// generated:begin layerStack by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the stack of the layers that the window draws, over the whole window, which takes no pointer outside its children in the document doc and returns it. */
export function layerStackElement(doc) {
  return layerStackApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerStack on root, an element that the caller holds, and returns root. */
export function layerStackApply(root) {
  root.className = "layer-stack";
  return root;
}
// generated:end layerStack

// generated:begin layerBox by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the box of one layer that the window draws, at the stored frame of the layer: its head, its body, its line and its edges in the document doc and returns it. */
export function layerBoxElement(doc) {
  return layerBoxApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerBox on root, an element that the caller holds, and returns root. */
export function layerBoxApply(root) {
  root.className = "layer-box";
  return root;
}
// generated:end layerBox

// generated:begin layerBody by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the seat of the tree or the view of a layer below its head in the document doc and returns it. */
export function layerBodyElement(doc) {
  return layerBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerBody on root, an element that the caller holds, and returns root. */
export function layerBodyApply(root) {
  root.className = "layer-box__body";
  return root;
}
// generated:end layerBody

// generated:begin layerToggles by scripts/generate-components.mjs from docs/spec/components/frames.json; edit the spec, not this block
/** Creates the div of the overlay toggles in the head of a layer, which scroll when the head has no room for all of them in the document doc and returns it. */
export function layerTogglesElement(doc) {
  return layerTogglesApply(doc.createElement("div"));
}

/** Sets the class and the attributes of layerToggles on root, an element that the caller holds, and returns root. */
export function layerTogglesApply(root) {
  root.className = "layer-box__toggles";
  return root;
}
// generated:end layerToggles
