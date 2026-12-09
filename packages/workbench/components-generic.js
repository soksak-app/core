// The generic kinds of a spec surface (docs/spec/spec-renderer.md#generic-kinds): each factory draws one kind from its
// component spec in docs/spec/components/generic.json.

// generated:begin genericText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates one text run of a spec surface: its size, tone, weight and font from its props, ellipsis at its end in the document doc, showing text, exposed when name is a string. */
export function genericTextElement(doc, { name = null, text = "", textSize = "default", tone = "default", textWeight = "default", mono = false } = {}) {
  const el = doc.createElement("span");
  el.className = "spec-text";
  el.dataset.textSize = textSize;
  el.dataset.tone = tone;
  el.dataset.textWeight = textWeight;
  el.classList.toggle("spec-text--mono", mono);
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end genericText

// generated:begin genericRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Sets the class of root to a horizontal stack of a spec surface: its children centered across it with a small gap and returns root. */
export function genericRowElement(root) {
  root.className = "spec-row";
  return root;
}
// generated:end genericRow

// generated:begin genericColumn by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Sets the class of root to a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and filling the remaining height by its props and returns root. */
export function genericColumnElement(root, { fill = false, align = "stretch", scroll = "none" } = {}) {
  root.className = "spec-column";
  root.classList.toggle("spec-column--fill", fill);
  root.dataset.align = align;
  root.dataset.scroll = scroll;
  return root;
}
// generated:end genericColumn

// generated:begin genericButton by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a push button of a spec surface: its label in an edged box, filled with the accent for the tone accent in the document doc, showing label, exposed as the element name. */
export function genericButtonElement(doc, { name, label, tone = "default", disabled = false } = {}) {
  const el = doc.createElement("button");
  el.className = "spec-button";
  el.type = "button";
  el.disabled = disabled;
  el.dataset.tone = tone;
  el.dataset.expose = name;
  const labelEl = doc.createElement("span");
  labelEl.className = "spec-button__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end genericButton
