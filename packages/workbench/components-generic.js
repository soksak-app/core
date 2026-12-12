// The generic kinds of a spec surface (docs/spec/spec-renderer.md#generic-kinds): each factory draws one kind from its
// component spec in docs/spec/components/generic.json.

// generated:begin genericText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates one text run of a spec surface: its size, tone, weight and font from its props, ellipsis at its end in the document doc, showing text, exposed when name is a string. */
export function genericTextElement(doc, { name = null, text = "", textSize = "default", tone = "default", textWeight = "default", mono = false, accented = false } = {}) {
  if (!["default","caption"].includes(textSize)) throw new Error(`genericText textSize ${textSize} is not one of default, caption`);
  if (!["default","muted","warn","accent"].includes(tone)) throw new Error(`genericText tone ${tone} is not one of default, muted, warn, accent`);
  if (!["default","strong"].includes(textWeight)) throw new Error(`genericText textWeight ${textWeight} is not one of default, strong`);
  const el = doc.createElement("span");
  el.className = "spec-text";
  el.dataset.textSize = textSize;
  el.dataset.tone = tone;
  el.dataset.textWeight = textWeight;
  el.classList.toggle("spec-text--mono", mono);
  el.classList.toggle("spec-text--accented", accented);
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end genericText

// generated:begin genericDivider by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a line across a spec surface with its label centered between two lines in the document doc: a line of rule, the label in fg3 and a line, or one line for an empty label. */
export function genericDividerElement(doc, { label = "" } = {}) {
  const el = doc.createElement("div");
  el.className = "spec-divider";
  el.setAttribute("role", "separator");
  const text = doc.createElement("span");
  text.className = "spec-divider__label";
  text.textContent = label;
  el.append(text);
  return el;
}
// generated:end genericDivider

// generated:begin genericElapsedText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the time since a start in a spec surface after its prefix, which the host draws from its frame clock; of the form time, the clock time of the start after its first hour in the document doc, showing label, exposed when name is a string. */
export function genericElapsedTextElement(doc, { name = null, label = "", tone = "default", accented = false } = {}) {
  if (!["default","muted","warn","accent"].includes(tone)) throw new Error(`genericElapsedText tone ${tone} is not one of default, muted, warn, accent`);
  const el = doc.createElement("span");
  el.className = "spec-elapsed";
  el.dataset.tone = tone;
  el.classList.toggle("spec-elapsed--accented", accented);
  if (name !== null) el.dataset.expose = name;
  el.textContent = label;
  return el;
}
// generated:end genericElapsedText

// generated:begin genericRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of a horizontal stack of a spec surface: its children centered across it with a small gap, broken into lines by its prop wrap; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above the foot in the document doc and returns it. */
export function genericRowElement(doc, { wrap = false, band = "none" } = {}) {
  if (!["none","head","lines","foot"].includes(band)) throw new Error(`genericRow band ${band} is not one of none, head, lines, foot`);
  return genericRowApply(doc.createElement("div"), { wrap, band });
}

/** Sets the class and the attributes of genericRow on root, an element that the caller holds, and returns root. */
export function genericRowApply(root, { wrap = false, band = "none" } = {}) {
  root.className = "spec-row";
  root.classList.toggle("spec-row--wrap", wrap);
  root.dataset.band = band;
  return root;
}
// generated:end genericRow

// generated:begin genericColumn by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and filling the remaining height by its props; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above the foot in the document doc and returns it. */
export function genericColumnElement(doc, { fill = false, align = "stretch", scroll = "none", band = "none" } = {}) {
  if (!["stretch","start","center","end"].includes(align)) throw new Error(`genericColumn align ${align} is not one of stretch, start, center, end`);
  if (!["none","y"].includes(scroll)) throw new Error(`genericColumn scroll ${scroll} is not one of none, y`);
  if (!["none","head","lines","foot"].includes(band)) throw new Error(`genericColumn band ${band} is not one of none, head, lines, foot`);
  return genericColumnApply(doc.createElement("div"), { fill, align, scroll, band });
}

/** Sets the class and the attributes of genericColumn on root, an element that the caller holds, and returns root. */
export function genericColumnApply(root, { fill = false, align = "stretch", scroll = "none", band = "none" } = {}) {
  root.className = "spec-column";
  root.classList.toggle("spec-column--fill", fill);
  root.dataset.align = align;
  root.dataset.scroll = scroll;
  root.dataset.band = band;
  return root;
}
// generated:end genericColumn

// generated:begin genericButton by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a push button of a spec surface: its label in an edged box, filled with the accent for the tone accent in the document doc, showing label, exposed as the element name. */
export function genericButtonElement(doc, { name, label, tone = "default", disabled = false } = {}) {
  if (!["default","accent"].includes(tone)) throw new Error(`genericButton tone ${tone} is not one of default, accent`);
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

// generated:begin genericChoiceGroup by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a row of buttons of a spec surface, one per option, which runs its select with the pressed option in the document doc: a radio per choice {value, text, icon?, disabled?} of options, now checked. */
export function genericChoiceGroupElement(doc, { name, choice, label, options, now, disabled = false, report }) {
  const box = doc.createElement("span");
  box.className = "spec-choices";
  box.setAttribute("role", "radiogroup");
  box.dataset.expose = name;
  if (typeof label === "string") box.setAttribute("aria-label", label);
  // A now that is no value of the choices and an empty list are reported once, and the group is then disabled with no radio checked.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "genericChoiceGroup: the options are empty"
    : now !== undefined && !known ? `genericChoiceGroup: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  const off = disabled || error !== null;
  // A choice of its own field disabled is drawn disabled and takes no stop of the keys (F1987-17.01).
  const stop = known && error === null ? now : options.find((choice) => choice.disabled !== true)?.value;
  const segments = options.map(({ value, text, icon, disabled }) => {
    const el = doc.createElement("button");
    el.type = "button";
    el.className = "spec-choices__b";
    el.setAttribute("role", "radio");
    el.setAttribute("aria-checked", String(error === null && value === now));
    el.tabIndex = value === stop ? 0 : -1;
    el.disabled = off || disabled === true;
    el.dataset.expose = choice;
    if (icon !== undefined) el.insertAdjacentHTML("afterbegin", icon);
    el.append(text);
    box.append(el);
    return { value, el };
  });
  // The arrows move the focus to the previous or the next radio, round at the ends, and Home and End to the first and the last; the
  // moved focus chooses its radio by its press.
  box.addEventListener("keydown", (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const live = segments.filter(({ el }) => !el.disabled);
    const at = live.findIndex(({ el }) => el === event.target);
    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: live.length - 1 }[event.key];
    if (at < 0 || to === undefined) return;
    event.preventDefault();
    const next = live[(to + live.length) % live.length].el;
    for (const { el } of segments) el.tabIndex = el === next ? 0 : -1;
    next.focus();
    if (next.getAttribute("aria-checked") !== "true") next.click();
  });
  return { box, segments };
}
// generated:end genericChoiceGroup

// generated:begin genericSelect by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a drop-down of a spec surface: the chosen option and a chevron in one box, and the list of the options under it; it gives way to
 * the room of its line by its prop shrink, its chosen text ending with an ellipsis in the document doc: the box of the chosen choice
 * {value, text, hint?} of options and the list of every choice. chevron and check are the markup of the declared icons settings-down and
 * settings-check at the strokes design and design, gap and edge the numbers of set-pop-gap and set-pop-edge; choose(value, box) runs on a
 * choice of a new value, and report takes the words of an error. Returns {wrap, box, shown}.
 */
export function genericSelectElement(doc, { name, option, current, label, options, now, disabled = false, shrink = false, report, chevron, check, gap, edge, choose }) {
  // A now that is no value of the choices and an empty list are reported once, and the box is then disabled and shows no text.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "genericSelect: the options are empty"
    : now !== undefined && !known ? `genericSelect: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  // An absent now shows the text of the first choice and checks no option.
  const chosen = error !== null ? undefined : known ? options.find((choice) => choice.value === now) : options[0];
  const wrap = doc.createElement("div");
  wrap.className = "spec-select-w";
  wrap.classList.toggle("spec-select-w--shrink", shrink);
  const box = doc.createElement("button");
  box.type = "button";
  box.className = "spec-select";
  box.setAttribute("role", "combobox");
  box.setAttribute("aria-haspopup", "listbox");
  box.setAttribute("aria-expanded", "false");
  box.dataset.expose = name;
  if (typeof label === "string") box.setAttribute("aria-label", label);
  box.value = known ? String(now) : "";
  box.disabled = disabled || error !== null;
  const shown = doc.createElement("span");
  shown.className = "spec-select__v";
  // default: a select with no chosen option shows no text.
  shown.textContent = chosen?.text ?? "";
  shown.dataset.expose = current;
  box.append(shown);
  box.insertAdjacentHTML("beforeend", chevron);
  wrap.append(box);
  let list = null;
  let at = 0;
  const view = () => wrap.ownerDocument.defaultView;
  // The path of an event names the elements inside a shadow root too, where the target of a window listener is the host.
  const within = (event, el) => event.composedPath().includes(el);
  const close = () => {
    if (list === null) return;
    list.remove();
    list = null;
    box.setAttribute("aria-expanded", "false");
    view().removeEventListener("mousedown", outside, true);
    view().removeEventListener("click", afterChoice);
  };
  const outside = (event) => {
    if (!within(event, wrap)) close();
  };
  // The list closes after the command of the option ran: the window hears the click after the root of the document.
  const afterChoice = (event) => {
    if (list === null || !within(event, list)) return;
    close();
    box.focus();
  };
  const highlight = (index) => {
    at = index;
    [...list.children].forEach((each, i) => each.classList.toggle("spec-opt--hi", i === index));
    // silent: a DOM without scrollIntoView only skips the scroll of the list.
    list.children[index].scrollIntoView?.({ block: "nearest" });
  };
  const open = () => {
    const r = box.getBoundingClientRect();
    list = doc.createElement("div");
    list.className = "spec-pop";
    list.setAttribute("role", "listbox");
    list.style.left = `${r.left}px`;
    list.style.top = `${r.bottom + gap}px`;
    list.style.minWidth = `${r.width}px`;
    for (const { value, text, hint } of options) {
      const on = known && value === now;
      const item = doc.createElement("div");
      item.className = "spec-opt";
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(on));
      item.dataset.expose = option;
      const mark = doc.createElement("span");
      mark.className = "spec-opt__check";
      if (on) mark.innerHTML = check;
      const words = doc.createElement("span");
      words.textContent = text;
      item.append(mark, words);
      if (hint !== undefined) {
        const end = doc.createElement("span");
        end.className = "spec-opt__hint";
        end.textContent = hint;
        item.append(end);
      }
      // The press keeps the focus on the box, so the keys stay with it; a choice of the value now presses nothing.
      item.addEventListener("mousedown", (event) => event.preventDefault());
      item.addEventListener("mousemove", () => highlight([...list.children].indexOf(item)));
      item.addEventListener("click", () => {
        if (!on) choose(value, box);
      });
      list.append(item);
    }
    wrap.append(list);
    const placed = list.getBoundingClientRect();
    if (placed.bottom > view().innerHeight - edge) list.style.top = `${Math.max(edge, r.top - gap - placed.height)}px`;
    box.setAttribute("aria-expanded", "true");
    highlight(Math.max(0, options.findIndex((choice) => known && choice.value === now)));
    view().addEventListener("mousedown", outside, true);
    view().addEventListener("click", afterChoice);
  };
  box.addEventListener("click", () => (list === null ? open() : close()));
  box.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (list === null) open();
      else highlight((at + (event.key === "ArrowDown" ? 1 : -1) + options.length) % options.length);
    } else if ((event.key === "Enter" || event.key === " ") && list !== null) {
      event.preventDefault();
      list.children[at].click();
    } else if (event.key === "Escape" && list !== null) {
      event.preventDefault();
      event.stopPropagation();
      close();
    } else if (event.key === "Tab") close();
  });
  return { wrap, box, shown };
}
// generated:end genericSelect

// generated:begin genericTextArea by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a text field of several lines of a spec surface, at least its rows high, which commits its draft in the document doc, showing draft, exposed as the element name. */
export function genericTextAreaElement(doc, { name, draft = "", hint = "", rows = null, maxRows = null, disabled = false } = {}) {
  const el = doc.createElement(rows === null ? "input" : "textarea");
  el.className = "spec-textarea";
  if (rows !== null) {
    if (!Number.isInteger(rows) || rows < 1) throw new Error(`genericTextArea: a field of lines shows at least 1 row, not ${String(rows)}`);
    el.rows = rows;
    if (maxRows !== null) el.style.setProperty("--rows-most", String(Math.max(maxRows, rows)));
    genericTextAreaFit(doc, el);
  } else el.type = "text";
  el.disabled = disabled;
  el.dataset.expose = name;
  el.spellcheck = false;
  el.autocomplete = "off";
  el.placeholder = hint;
  el.value = draft;
  return el;
}

/** Keeps input, a field of lines of genericTextArea in doc, at least as high as its content, up to its maximum height. */
function genericTextAreaFit(doc, input) {
  const view = doc.defaultView;
  const fit = () => {
    const kept = input.style.height;
    input.style.minHeight = "0px";
    input.style.height = "0px";
    // An empty field holds its whole placeholder, wrapped at its width as a textarea wraps it: it measures the placeholder as its value.
    const hint = input.value === "" && input.placeholder !== "";
    if (hint) input.value = input.placeholder;
    const content = input.scrollHeight;
    if (hint) input.value = "";
    input.style.height = kept;
    // A field of a maximum height (the maxRows of a TextArea) stops growing there and scrolls its content.
    const edges = input.offsetHeight - input.clientHeight;
    const most = Number.parseFloat(view.getComputedStyle(input).maxHeight);
    const fits = Number.isFinite(most) ? Math.min(content + edges, most) : content + edges;
    input.style.minHeight = `${fits}px`;
    input.style.overflowY = fits < content + edges ? "auto" : "";
  };
  input.addEventListener("input", fit);
  let width = null;
  new view.ResizeObserver(([entry]) => {
    if (entry.contentRect.width === width) return;
    width = entry.contentRect.width;
    view.requestAnimationFrame(fit);
  }).observe(input);
}
// generated:end genericTextArea

// generated:begin genericCard by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of a bordered, padded box of a spec surface that stacks its children: its tone end takes the accent fill, warn a border of warn, answering a border of the accent and none a dashed border in the document doc and returns it. */
export function genericCardElement(doc, { tone = "default", color = "none" } = {}) {
  if (!["default","start","end","warn","answering","none"].includes(tone)) throw new Error(`genericCard tone ${tone} is not one of default, start, end, warn, answering, none`);
  if (!["none","0","1","2","3","4","5"].includes(color)) throw new Error(`genericCard color ${color} is not one of none, 0, 1, 2, 3, 4, 5`);
  return genericCardApply(doc.createElement("div"), { tone, color });
}

/** Sets the class and the attributes of genericCard on root, an element that the caller holds, and returns root. */
export function genericCardApply(root, { tone = "default", color = "none" } = {}) {
  root.className = "spec-card";
  root.dataset.tone = tone;
  root.dataset.color = color;
  return root;
}
// generated:end genericCard

// generated:begin genericAvatar by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a round badge of a spec surface with its initials centered in the document doc, showing text. */
export function genericAvatarElement(doc, { text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "spec-avatar";
  el.textContent = text;
  return el;
}
// generated:end genericAvatar

// generated:begin genericDot by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the round state dot of a spec surface: its fill from its state, working in the rail color, waiting in the warn color and idle in the edge color in the document doc, in the tone of state. */
export function genericDotElement(doc, { state = null } = {}) {
  const el = doc.createElement("span");
  el.className = "spec-dot";
  if (state !== null) el.dataset.state = state;
  return el;
}
// generated:end genericDot

// generated:begin genericChip by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a value chip of a spec surface: its text in a small bordered box on bg4 in the document doc, showing text. */
export function genericChipElement(doc, { text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "spec-chip";
  el.textContent = text;
  return el;
}
// generated:end genericChip

// generated:begin genericProgress by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a progress bar of a spec surface: its fraction filled in the rail color on the line2 track in the document doc, filled by the share fraction of 0 to 1, or empty while fraction is null. */
export function genericProgressElement(doc, fraction) {
  const el = doc.createElement("div");
  el.className = "spec-progress";
  el.setAttribute("role", "progressbar");
  el.setAttribute("aria-valuemin", "0");
  el.setAttribute("aria-valuemax", "1");
  const share = fraction === null ? 0 : Math.min(Math.max(fraction, 0), 1);
  if (fraction !== null) el.setAttribute("aria-valuenow", String(share));
  const fill = doc.createElement("span");
  fill.className = "spec-progress-fill";
  fill.style.width = `${share * 100}%`;
  el.append(fill);
  return el;
}
// generated:end genericProgress

// generated:begin genericBadge by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a status pill of a spec surface: its text in a tone color on that tone at its mix, the tones ok, acc, warn, err and neutral in the document doc, showing text, in the tone of tone. */
export function genericBadgeElement(doc, { text = "", tone = null } = {}) {
  const el = doc.createElement("span");
  el.className = "spec-badge";
  if (tone !== null) el.dataset.tone = tone;
  el.textContent = text;
  return el;
}
// generated:end genericBadge

// generated:begin genericRichText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are bold, italic, code, a mention or a link in the document doc: the blocks of blocks, each a paragraph, an item of a list or a block of code of its runs. */
export function genericRichTextElement(doc, { blocks = [], onAccent = false } = {}) {
  const el = doc.createElement("div");
  el.className = "spec-rich";
  if (onAccent) el.classList.add("spec-rich--on-accent");
  const runsOf = (block) => (Array.isArray(block?.runs) ? block.runs.filter((run) => run !== null && typeof run === "object") : []);
  const linked = (href) => typeof href === "string" && ["https://","http://","mailto:"].some((scheme) => href.startsWith(scheme) && href.length > scheme.length);
  for (const block of (Array.isArray(blocks) ? blocks : []).filter((each) => each !== null && typeof each === "object")) {
    if (block.block === "code") {
      const pre = doc.createElement("pre");
      pre.className = "spec-rich-pre";
      // default: a run without its text shows the empty text.
      pre.textContent = runsOf(block).map((run) => String(run.text ?? "")).join("");
      el.append(pre);
      continue;
    }
    const p = doc.createElement("p");
    p.className = "spec-rich-p";
    for (const run of runsOf(block)) {
      const href = linked(run.href) ? run.href : null;
      const span = doc.createElement(href !== null ? "a" : run.code ? "code" : "span");
      if (run.bold) span.classList.add("spec-rich-b");
      if (run.italic) span.classList.add("spec-rich-i");
      if (run.code) span.classList.add("spec-rich-code");
      if (run.mention) span.classList.add("spec-rich-mention");
      if (href !== null) span.classList.add("spec-rich-link");
      if (href !== null) span.href = href;
      // default: a run without its text shows the empty text.
      span.textContent = String(run.text ?? "");
      p.append(span);
    }
    if (block.block === "item") {
      const item = doc.createElement("div");
      item.className = "spec-rich-item";
      const bullet = doc.createElement("span");
      bullet.className = "spec-rich-bullet";
      bullet.textContent = "•";
      item.append(bullet, p);
      el.append(item);
    } else el.append(p);
  }
  return el;
}
// generated:end genericRichText

// generated:begin genericList by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of the rows of a list of a spec surface: stacked from the top, or wrapped into responsive lines of cards for the layout grid in the document doc and returns it. */
export function genericListElement(doc, { layout = "column" } = {}) {
  if (!["column","grid"].includes(layout)) throw new Error(`genericList layout ${layout} is not one of column, grid`);
  return genericListApply(doc.createElement("div"), { layout });
}

/** Sets the class and the attributes of genericList on root, an element that the caller holds, and returns root. */
export function genericListApply(root, { layout = "column" } = {}) {
  root.className = "spec-list";
  root.dataset.layout = layout;
  return root;
}
// generated:end genericList

// generated:begin genericListRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of a row of a list of a spec surface: the item of the row with the space to the next row after it and at its end in the document doc and returns it. */
export function genericListRowElement(doc) {
  return genericListRowApply(doc.createElement("div"));
}

/** Sets the class and the attributes of genericListRow on root, an element that the caller holds, and returns root. */
export function genericListRowApply(root) {
  root.className = "spec-list__row";
  return root;
}
// generated:end genericListRow

// generated:begin genericListScroll by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of the scroll of a list of a spec surface: the rows of its window between the space of the rows before and after it, in one column that takes the room of its container and scrolls them in the document doc and returns it. */
export function genericListScrollElement(doc) {
  return genericListScrollApply(doc.createElement("div"));
}

/** Sets the class and the attributes of genericListScroll on root, an element that the caller holds, and returns root. */
export function genericListScrollApply(root) {
  root.className = "spec-list__scroll";
  return root;
}
// generated:end genericListScroll

// generated:begin genericListSpace by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of the space of the rows of a list of a spec surface before or after the rows of its window, as high as those rows in the document doc and returns it. */
export function genericListSpaceElement(doc) {
  return genericListSpaceApply(doc.createElement("div"));
}

/** Sets the class and the attributes of genericListSpace on root, an element that the caller holds, and returns root. */
export function genericListSpaceApply(root) {
  root.className = "spec-list__space";
  return root;
}
/** Places el, an element of genericListSpace, at the lengths height in px, and returns el. */
export function genericListSpacePlace(el, { height } = {}) {
  el.style.height = `${typeof height === "number" ? `${height}px` : height}`;
  return el;
}
// generated:end genericListSpace

// generated:begin genericCaretMirror by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of a box out of sight in the box and the font of a text field at its place, which holds the text before the caret and the mark of the caret, so the place of the mark is the place of the caret in the document doc and returns it. */
export function genericCaretMirrorElement(doc, { text, mark, children = [] } = {}) {
  return genericCaretMirrorApply(doc.createElement("div"), { text, mark, children });
}

/** Sets the class and the attributes of genericCaretMirror on root, an element that the caller holds, and returns root. */
export function genericCaretMirrorApply(root, { text, mark, children = [] } = {}) {
  root.className = "spec-caret-mirror";
  const doc = root.ownerDocument;
  const textEl = doc.createElement("span");
  textEl.className = "spec-caret-mirror__text";
  textEl.textContent = text;
  const markEl = doc.createElement("span");
  markEl.className = "spec-caret-mirror__mark";
  markEl.textContent = mark;
  root.append(textEl, markEl, ...children);
  return root;
}
/** Places el, an element of genericCaretMirror, at the lengths left, top in px, in the box and the font of anchor, and returns el. */
export function genericCaretMirrorPlace(el, { left, top, anchor = null } = {}) {
  if (anchor !== null) {
    const style = anchor.ownerDocument.defaultView.getComputedStyle(anchor);
    for (const name of ["boxSizing","width","fontFamily","fontSize","fontWeight","fontStyle","letterSpacing","lineHeight","textTransform","wordSpacing","tabSize","paddingTop","paddingRight","paddingBottom","paddingLeft","borderTopWidth","borderRightWidth","borderBottomWidth","borderLeftWidth","borderStyle"]) el.style[name] = style[name];
  }
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  return el;
}
// generated:end genericCaretMirror

// generated:begin genericSuggest by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the suggestion list of a text area of a spec surface: a row per suggestion, drawn by the item of its suggest, the marked row
 * highlighted, above the field where it fits and else below in the document doc: a row of the role option per row {key, children} of rows,
 * the row of the key mark highlighted; a press of a row runs pick(key) and keeps the focus where it is, and the pointer over another row
 * runs hover(key).
 */
export function genericSuggestElement(doc, { name = "", rows = [], mark = null, pick = () => {}, hover = () => {} } = {}) {
  const list = doc.createElement("div");
  list.className = "spec-suggest";
  list.setAttribute("role", "listbox");
  for (const { key, children } of rows) {
    const row = doc.createElement("div");
    row.className = "spec-suggest__row";
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(key === mark));
    row.classList.toggle("spec-suggest__row--hi", key === mark);
    row.dataset.key = key;
    if (name !== "") {
      row.dataset.expose = name;
    }
    row.append(...children);
    row.addEventListener("mousedown", (event) => event.preventDefault());
    row.addEventListener("mousemove", () => {
      if (key !== mark) hover(key);
    });
    row.addEventListener("click", () => pick(key));
    list.append(row);
  }
  return list;
}
/** Places el, an element of genericSuggest, at the lengths left, top, minWidth in px, and returns el. */
export function genericSuggestPlace(el, { left, top, minWidth } = {}) {
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  el.style.minWidth = `${typeof minWidth === "number" ? `${minWidth}px` : minWidth}`;
  return el;
}
// generated:end genericSuggest

// generated:begin genericSuggestAnchor by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block
/** Creates the div of the box that the suggestion list of a text area stands at, the caret as high as the caret and as wide as the field from it, in the top layer of the window in the document doc and returns it. */
export function genericSuggestAnchorElement(doc) {
  return genericSuggestAnchorApply(doc.createElement("div"));
}

/** Sets the class and the attributes of genericSuggestAnchor on root, an element that the caller holds, and returns root. */
export function genericSuggestAnchorApply(root) {
  root.className = "spec-suggest-anchor";
  return root;
}
/** Places el, an element of genericSuggestAnchor, at the lengths left, top, width, height in px, and returns el. */
export function genericSuggestAnchorPlace(el, { left, top, width, height } = {}) {
  el.style.left = `${typeof left === "number" ? `${left}px` : left}`;
  el.style.top = `${typeof top === "number" ? `${top}px` : top}`;
  el.style.width = `${typeof width === "number" ? `${width}px` : width}`;
  el.style.height = `${typeof height === "number" ? `${height}px` : height}`;
  return el;
}
// generated:end genericSuggestAnchor
