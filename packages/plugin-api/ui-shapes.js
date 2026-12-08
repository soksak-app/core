// The shapes of the form components (docs/spec/settings.md#controls): the elements, classes and accessible names that each component of the
// form component set draws, without a command and without an element name. The settings components (settings-components.js and
// settings-controls.js) give each shape its command and its element name through the binder of the workbench, and the view component kit
// (@soksak/plugin-api/ui) gives the same shape a command of a plugin through the binder of a view (docs/spec/plugins.md#view-component-kit).
// So a view draws the object that core draws, from one source.
//
// This module imports nothing and draws in the document that it is given. It is components-form.js of the workbench, the source, and
// ui-shapes.js of @soksak/plugin-api is its tracked copy, which scripts/check-generated-copies.mjs holds to the same bytes.

export const BUTTON_VARIANTS = Object.freeze(["primary", "secondary", "ghost", "danger"]);
export const BUTTON_SIZES = Object.freeze(["md", "sm"]);
export const TONES = Object.freeze(["ok", "warn", "err", "acc", "neutral"]);

/** Creates an element of doc with a class and a text. */
function part(doc, tag, className, text = null) {
  const el = doc.createElement(tag);
  if (className !== "") el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** The markup of a context icon: the stroke paths of body on the 24 viewBox, with no style of its own (docs/spec/plugins.md#icons). */
export function contextIconMarkup(body) {
  return `<svg viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
}

/** The markup of a design icon: the stroke paths of body on the 16 viewBox, drawn with the stroke of the settings design. */
export function designIconMarkup(body, stroke = "1.6") {
  return `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

/** The element of an icon markup, in doc, with the class of a standalone icon. */
export function formIcon(doc, markup) {
  const holder = doc.createElement("template");
  holder.innerHTML = markup;
  const svg = holder.content.firstElementChild;
  svg.classList.add("set-icon");
  return svg;
}

/** The surface of form components: the text color, font, size and line height of the settings tab, for a document of its own. */
export function formSurface(doc, children) {
  const el = part(doc, "div", "set-surface");
  el.append(...children);
  return el;
}

/** The box of the rows of a Section, .set-box. */
export function formBox(doc, children) {
  const box = part(doc, "div", "set-box");
  box.append(...children);
  return box;
}

/**
 * Section: the group of the settings design (.set-group): the title and the description outside the box, then the parts before the box,
 * the box of the rows (or no box when box is null), and the parts after it. fold makes the whole head row the toggle of the box:
 * {folded, chevron, end, summary, id}; the head is a button in the title heading with the chevron, the title and the end slot, and
 * folded hides the box only and shows the summary in the end slot. Returns {el, head}: head is the fold button, or null.
 */
export function formSection(doc, { label = null, description = null, before = [], box = null, after = [], fold = null }) {
  const el = part(doc, "section", "set-group");
  let head = null;
  if (fold !== null) {
    if (label === null || label === "") throw new Error("a folded Section has a title");
    if (box === null) throw new Error(`the folded Section ${label} has no box to fold`);
    if (typeof fold.folded !== "boolean") throw new Error(`the folded Section ${label} shows ${String(fold.folded)}, which is not a boolean`);
    const title = part(doc, "h3", "set-group__name set-group__name--fold");
    head = part(doc, "button", "set-fold");
    head.type = "button";
    head.setAttribute("aria-controls", fold.id);
    head.insertAdjacentHTML("afterbegin", fold.chevron);
    const end = part(doc, "span", "set-fold__end");
    if (fold.summary !== null) {
      const summary = part(doc, "span", "set-fold__summary");
      summary.append(fold.summary);
      end.append(summary);
    }
    end.append(...fold.end);
    head.append(part(doc, "span", "set-fold__title", label), end);
    title.append(head);
    el.append(title);
  } else if (label !== null && label !== "") el.append(part(doc, "h3", "set-group__name", label));
  if (description !== null && description !== "") el.append(part(doc, "p", "set-group__desc", description));
  el.append(...before);
  if (box !== null) {
    const holder = formBox(doc, box);
    if (fold !== null) holder.id = fold.id;
    el.append(holder);
  }
  el.append(...after);
  if (fold !== null) setFormFolded(el, fold.folded);
  return { el, head };
}

/** Sets the fold of a folded Section: its state, the expanded state of its head and the hidden box (docs/spec/settings.md#controls). */
export function setFormFolded(section, folded) {
  const title = [...section.children].find((child) => child.classList.contains("set-group__name--fold"));
  if (title === undefined) throw new Error("the Section has no fold");
  const head = title.firstElementChild;
  section.dataset.folded = String(folded);
  head.setAttribute("aria-expanded", String(!folded));
}

/** Button: a variant, a size (md 28 or sm 24), an optional icon markup before the label, and the icon-only form that keeps its label as its name and title. */
export function formButton(doc, { label, variant = "secondary", size = "md", icon = null, iconOnly = false, disabled = false, title = null }) {
  if (!BUTTON_VARIANTS.includes(variant)) throw new Error(`button variant ${variant} is not one of ${BUTTON_VARIANTS.join(", ")}`);
  if (!BUTTON_SIZES.includes(size)) throw new Error(`button size ${size} is not one of ${BUTTON_SIZES.join(", ")}`);
  if (iconOnly && icon === null) throw new Error(`the icon-only button ${label} names no icon`);
  const el = part(doc, "button", "set-btn");
  el.type = "button";
  el.dataset.variant = variant;
  if (size === "sm") el.classList.add("set-btn--sm");
  if (icon !== null) el.insertAdjacentHTML("afterbegin", icon);
  if (iconOnly) {
    el.classList.add("set-btn--icon");
    el.setAttribute("aria-label", label);
    el.title = label;
  } else {
    el.append(label);
    if (title !== null) el.title = title;
  }
  el.disabled = disabled;
  return el;
}

/**
 * Link: the text of a web address in the accent color, an anchor whose href and title are the address. Its press opens the address in the
 * window through core.url.open, which the document binds (docs/spec/cli.md#opening-an-address).
 */
export function formLink(doc, { text, url }) {
  const el = part(doc, "a", "set-link", text);
  el.href = url;
  el.title = url;
  return el;
}

/** Toggle: the switch of the design, a button with the role switch whose aria-checked holds its state. */
export function formToggle(doc, { now, label, disabled = false }) {
  const el = part(doc, "button", "set-toggle");
  el.type = "button";
  el.setAttribute("role", "switch");
  el.setAttribute("aria-checked", String(now));
  el.setAttribute("aria-label", label);
  el.disabled = disabled;
  return el;
}

/** Segmented: the segments of options ([value, text]) in one box of the field height. Returns {box, segments}, a segment {value, el} per option. */
export function formSegmented(doc, { options, now, icons = {}, disabled = false, label = null }) {
  const box = part(doc, "span", "set-segmented");
  box.setAttribute("role", "group");
  if (label !== null) box.setAttribute("aria-label", label);
  const segments = options.map(([value, text]) => {
    const pressed = value === now;
    const el = part(doc, "button", "set-segmented__b");
    el.type = "button";
    el.dataset.on = String(pressed);
    el.setAttribute("aria-pressed", String(pressed));
    if (Object.hasOwn(icons, value)) el.insertAdjacentHTML("afterbegin", icons[value]);
    el.append(text);
    el.disabled = disabled;
    box.append(el);
    return { value, el };
  });
  return { box, segments };
}

/** Badge: a tone (ok, warn, err, acc or neutral) and an optional icon markup before the text. */
export function formBadge(doc, { text, tone = "neutral", icon = null, title = null }) {
  if (!TONES.includes(tone)) throw new Error(`badge tone ${tone} is not one of ${TONES.join(", ")}`);
  const el = part(doc, "span", "set-badge", text);
  el.dataset.tone = tone;
  if (icon !== null) el.insertAdjacentHTML("afterbegin", icon);
  if (title !== null) el.title = title;
  return el;
}

/**
 * Chip: a text, the missing form (dashed and struck through, with its reason as the title) and the remove button × with its label and its
 * icon markup. Returns {el, x}: x is the remove button, or null.
 */
export function formChip(doc, { text, missing = null, remove = null }) {
  const el = part(doc, "span", "set-chip", text);
  if (missing !== null) {
    el.classList.add("set-chip--missing");
    el.title = missing;
  }
  let x = null;
  if (remove !== null) {
    el.classList.add("set-chip--rm");
    x = part(doc, "button", "set-chip__x");
    x.type = "button";
    x.setAttribute("aria-label", remove.label);
    x.title = remove.label;
    x.insertAdjacentHTML("afterbegin", remove.icon);
    el.append(x);
  }
  return { el, x };
}

/** Caption: one line of muted help text, with the class of the place that shows it. */
export function formCaption(doc, text, className = null) {
  return part(doc, "p", className === null ? "set-caption" : `set-caption ${className}`, text);
}

/**
 * Row: the label with its description (a text or an element) under it, and the control in the control column; wide takes the whole row.
 * The badges stand after the label on its line, a lead element stands before the label, and the extras follow the control.
 */
export function formRow(doc, { label = "", description = null, meta = null, lead = null, control = null, wide = false, indent = false, extras = [], badges = [] }) {
  const el = part(doc, "div", "set-row");
  if (wide) el.classList.add("set-row--wide");
  if (indent) el.classList.add("set-row--indent");
  const head = part(doc, "div", "set-row__label");
  head.append(part(doc, "span", "set-row__name", label), ...badges);
  if (description) head.append(typeof description === "string" ? part(doc, "p", "set-caption set-caption--help", description) : description);
  if (meta) head.append(part(doc, "p", "set-plugin-meta", meta));
  if (lead === null) el.append(head);
  else {
    const wrap = part(doc, "div", "set-row__lead");
    wrap.append(lead, head);
    el.append(wrap);
  }
  if (control || extras.length) {
    const column = part(doc, "div", "set-row__control");
    if (control) column.append(control);
    column.append(...extras);
    el.append(column);
  }
  return el;
}

/** Toast: the status line with its text and its actions after it. */
export function formToast(doc, { text, actions = [] }) {
  const el = part(doc, "div", "set-toast");
  el.setAttribute("role", "status");
  el.append(part(doc, "span", "set-toast__text", text), ...actions);
  return el;
}

/** KeyLine: a wrapping line of pairs [key text, label], each key in a key box followed by its label, then the controls. */
export function formKeyLine(doc, pairs, controls = []) {
  const line = part(doc, "div", "set-keys");
  for (const [key, label] of pairs) {
    const item = part(doc, "span", "");
    item.append(part(doc, "kbd", "", key), doc.createTextNode(` ${label}`));
    line.append(item);
  }
  line.append(...controls);
  return line;
}

/**
 * Choice: one choice of a list in a box of rows, the text in the weight of a row label, which wraps between words and inside a long word
 * and is never cut, an optional description under it as a help caption, and the small Button label at the end of the row, primary for
 * the current choice and secondary for another. Returns {el, button}: button is the Button that chooses it.
 */
export function formChoice(doc, { text, current, label, description = null }) {
  const el = part(doc, "div", "set-choice");
  el.dataset.current = String(current);
  const body = part(doc, "div", "set-choice__body");
  body.append(part(doc, "span", "set-choice__text", text));
  if (description !== null) body.append(formCaption(doc, description, "set-caption--help"));
  const button = formButton(doc, { label, variant: current ? "primary" : "secondary", size: "sm" });
  el.append(body, button);
  return { el, button };
}

/**
 * Value: a read-only value in one line, in the text color at the size of the rows, or in the mono font with mono; a value longer than
 * its place ends in an ellipsis, and the whole value is its title.
 */
export function formValue(doc, { text, mono = false }) {
  const el = part(doc, "span", mono ? "set-value set-value--mono" : "set-value", text);
  el.title = text;
  return el;
}

/** Path: a path in one line that elides its front, so the end of the path stays; the whole path is its title. */
export function formPath(doc, text) {
  const el = part(doc, "span", "set-path set-path--elide");
  el.title = text;
  const run = part(doc, "bdi", "", text);
  run.dir = "ltr";
  el.append(run);
  return el;
}

/**
 * The field of Text: one line (an input) or several lines (a textarea of rows lines), with no command. A secret is one masked line.
 */
export function formField(doc, { now = "", secret = false, multiline = false, rows = null, placeholder = null, maxLength = null, mono = false, label = null, disabled = false }) {
  if (multiline && secret) throw new Error("a secret Text is one line");
  const input = part(doc, multiline ? "textarea" : "input", `set-input${multiline ? " set-input--multi" : ""}${mono ? " set-input--mono" : ""}`);
  if (multiline) {
    if (!Number.isInteger(rows) || rows < 2) throw new Error(`a Text of several lines shows at least 2 rows, not ${String(rows)}`);
    input.rows = rows;
    fitLines(doc, input);
  } else input.type = secret ? "password" : "text";
  input.value = now;
  input.spellcheck = false;
  input.autocomplete = "off";
  if (placeholder !== null) input.placeholder = placeholder;
  if (maxLength !== null) input.maxLength = maxLength;
  if (label !== null) input.setAttribute("aria-label", label);
  input.disabled = disabled;
  return input;
}

/**
 * Keeps a field of several lines at least as high as its content, so the field never scrolls and draws one resize handle
 * (docs/spec/settings.md#controls): the minimum height follows the content at each input and after each change of the width, which
 * changes the wrap of the lines; the handle makes the field taller and never shorter than its content. The fit after a change of the
 * width runs in the next frame, so the change of the height that it makes is not a change inside the observation of the width.
 */
function fitLines(doc, input) {
  const view = doc.defaultView;
  const fit = () => {
    const kept = input.style.height;
    input.style.minHeight = "0px";
    input.style.height = "0px";
    const content = input.scrollHeight;
    input.style.height = kept;
    input.style.minHeight = `${content + input.offsetHeight - input.clientHeight}px`;
  };
  input.addEventListener("input", fit);
  let width = null;
  new view.ResizeObserver(([entry]) => {
    if (entry.contentRect.width === width) return;
    width = entry.contentRect.width;
    view.requestAnimationFrame(fit);
  }).observe(input);
}

/** Text: the field and its error line under it, in the box of the field. */
export function formText(doc, field, line) {
  const wrap = part(doc, "div", "set-text-w");
  wrap.append(field, line);
  return wrap;
}

/** The error line of a field, under the field: empty until formHelpText gives it a message. */
export function formHelp(doc) {
  const line = part(doc, "div", "set-help set-help--err");
  line.setAttribute("role", "alert");
  return line;
}

/** Shows message on the error line of a field with the warn icon markup before it, or empties the line for null. */
export function formHelpText(line, icon, message) {
  line.replaceChildren();
  if (message === null) return;
  line.insertAdjacentHTML("afterbegin", icon);
  line.append(message);
}

/**
 * Select: the value and the chevron in one box, and the list of its options under the box, or over it when no room is below
 * (docs/spec/settings.md#controls). ↑ and ↓ move the highlight, Enter chooses, Escape closes and Tab leaves; only a choice calls
 * choose(value, box). An option is [value, label] or [value, label, hint]; option(item, value) completes each drawn option. gap and edge are
 * the distances of the list from the box and from the edge of the window. The box carries its options (data-choices) and its value, so
 * the copy of a native modal, which holds only the markup, draws the same Select through attachSelects. Returns {wrap, box, shown}.
 */
export function formSelect(doc, { options, now, label = null, disabled = false, chevron, check, gap, edge, choose, option = () => {} }) {
  const chosen = options.find(([value]) => value === now);
  if (!chosen) throw new Error(`the choice ${String(now)} is not an option of the Select`);
  const wrap = part(doc, "div", "set-select-w");
  const box = part(doc, "button", "set-select");
  box.type = "button";
  box.value = String(now);
  box.setAttribute("value", String(now));
  box.setAttribute("aria-haspopup", "listbox");
  box.setAttribute("aria-expanded", "false");
  box.dataset.choices = JSON.stringify(options);
  if (label !== null) box.setAttribute("aria-label", label);
  box.disabled = disabled;
  const shown = part(doc, "span", "set-select__v", chosen[1]);
  box.append(shown);
  box.insertAdjacentHTML("beforeend", chevron);
  wrap.append(box);
  attachSelect(box, { check, gap, edge, choose, option });
  return { wrap, box, shown };
}

/**
 * Gives the Select box box the options options and the choice now, and shows its label in the box: a document whose choices change
 * (the files that a view lists) draws them again in the same box, and the copy of a native modal receives them with the markup.
 */
export function formSelectNow(box, options, now) {
  const chosen = options.find(([value]) => value === now);
  if (!chosen) throw new Error(`the choice ${String(now)} is not an option of the Select`);
  box.dataset.choices = JSON.stringify(options);
  box.value = String(now);
  box.setAttribute("value", String(now));
  box.querySelector(".set-select__v").textContent = chosen[1];
}

/** The choice of a Select that sets the value of its box and fires change, which a binder and the copy of a native modal answer. */
export function chooseByChange(value, box) {
  box.value = String(value);
  box.setAttribute("value", String(value));
  box.dispatchEvent(new (box.ownerDocument.defaultView.Event)("change", { bubbles: true }));
}

/** The boxes that a Select behavior is attached to, so attachSelects attaches each box once. */
const attached = new WeakSet();

/**
 * Gives every Select box in root that has no behavior yet the behavior of formSelect, from the options that the box carries
 * (data-choices) and its value: the copy of a native modal draws the Select of the page from its markup (docs/spec/native-modals.md). A
 * choice sets the value of the box and fires change, so the copy answers it as the value of the data-set of the box.
 */
export function attachSelects(root, { check, gap, edge }) {
  for (const box of root.querySelectorAll(".set-select[data-choices]")) {
    if (!attached.has(box)) attachSelect(box, { check, gap, edge, choose: chooseByChange });
  }
}

/**
 * The behavior of the Select box box: its press opens the list of options under it in its wrap; the list is an element that the
 * document adds itself (data-local), which an update of a modal copy keeps. The options are the choices of the box and the chosen option
 * is its value when the list opens, so a change of the choices (formSelectNow) reaches the next list.
 */
function attachSelect(box, { check, gap, edge, choose, option = () => {} }) {
  attached.add(box);
  const doc = box.ownerDocument;
  const wrap = box.parentElement;
  let list = null;
  let options = [];
  let at = 0;
  const view = () => doc.defaultView;
  // The path of an event names the elements inside a shadow root too, where the target of a window listener is the host.
  const within = (e, el) => e.composedPath().includes(el);
  const close = () => {
    if (list === null) return;
    list.remove();
    list = null;
    box.setAttribute("aria-expanded", "false");
    view().removeEventListener("mousedown", outside, true);
    view().removeEventListener("click", afterChoice);
  };
  const outside = (e) => { if (!within(e, wrap)) close(); };
  // The list closes after the command of the option ran: the window hears the click after the root of the document.
  const afterChoice = (e) => { if (list !== null && within(e, list)) { close(); box.focus(); } };
  const highlight = (index) => {
    at = index;
    [...list.children].forEach((item, i) => item.classList.toggle("set-opt--hi", i === index));
    list.children[index].scrollIntoView({ block: "nearest" });
  };
  const open = () => {
    options = JSON.parse(box.dataset.choices);
    const now = box.value;
    const r = box.getBoundingClientRect();
    list = part(doc, "div", "set-pop");
    list.setAttribute("role", "listbox");
    list.dataset.local = "";
    list.style.left = `${r.left}px`;
    list.style.top = `${r.bottom + gap}px`;
    list.style.minWidth = `${r.width}px`;
    for (const [value, text, hint] of options) {
      const item = part(doc, "div", "set-opt");
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(String(value) === now));
      option(item, value);
      const mark = part(doc, "span", "set-opt__check");
      if (String(value) === now) mark.innerHTML = check;
      item.append(mark, part(doc, "span", "", text));
      // A hint that the options leave out is null in the choices of the box, which hold JSON.
      if (hint !== undefined && hint !== null) item.append(part(doc, "span", "set-opt__hint", hint));
      // The press keeps the focus on the box, so ↑, ↓, Enter and Escape stay with it.
      item.addEventListener("mousedown", (e) => e.preventDefault());
      item.addEventListener("mousemove", () => highlight([...list.children].indexOf(item)));
      item.addEventListener("click", () => choose(value, box));
      list.append(item);
    }
    wrap.append(list);
    const placed = list.getBoundingClientRect();
    if (placed.bottom > view().innerHeight - edge) list.style.top = `${Math.max(edge, r.top - gap - placed.height)}px`;
    box.setAttribute("aria-expanded", "true");
    highlight(Math.max(0, options.findIndex(([value]) => String(value) === now)));
    view().addEventListener("mousedown", outside, true);
    view().addEventListener("click", afterChoice);
  };
  box.addEventListener("click", () => (list === null ? open() : close()));
  box.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (list === null) open();
      else highlight((at + (e.key === "ArrowDown" ? 1 : -1) + options.length) % options.length);
    } else if ((e.key === "Enter" || e.key === " ") && list !== null) {
      e.preventDefault();
      list.children[at].click();
    } else if (e.key === "Escape" && list !== null) {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Tab") close();
  });
}
