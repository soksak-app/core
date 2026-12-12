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

/** The markup of a context icon: the elements body of a declared icon in box, the box of their coordinates, with no style of its own
 * (docs/spec/plugins.md#icons). */
export function contextIconMarkup(body, box) {
  return `<svg viewBox="${box}" aria-hidden="true">${body}</svg>`;
}

/** The markup of a design icon: the elements body of a declared icon in box, the box of their coordinates, as large as the box and painted
 * by shape, the shape of the icon: lines at the stroke width stroke, a figure filled in the current color, or an image of its own colors. */
export function designIconMarkup(body, box, shape, stroke) {
  const [, , width, height] = box.split(" ");
  const paint = {
    stroke: ` fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round"`,
    fill: ' fill="currentColor" stroke="none"',
    image: "",
  }[shape];
  if (paint === undefined) throw new Error(`a design icon has no shape ${shape}`);
  return `<svg width="${width}" height="${height}" viewBox="${box}"${paint} aria-hidden="true">${body}</svg>`;
}

/** The element of an icon markup, in doc, with the class of a standalone icon. */
export function formIcon(doc, markup) {
  return controlsIconElement(doc, { icon: markup });
}


/** The box of the rows of a Section, controlsBox of the spec: a group named label when the label is not empty. */
export function formBox(doc, children, label = "") {
  const box = controlsBoxApply(part(doc, "div", ""), { label });
  box.append(...children);
  return box;
}

// generated:begin settingsSection by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the section of a section of a settings page (.c-grp): the title or the fold head, the description, the parts before the box, the box of its rows and the parts after it, set-grp-gap above the next section; a group named after its title, a group named label, in the document doc and returns it. */
export function settingsSectionElement(doc, { label = "" } = {}) {
  return settingsSectionApply(doc.createElement("section"), { label });
}

/** Sets the class and the attributes of settingsSection on root, an element that the caller holds, and returns root. */
export function settingsSectionApply(root, { label = "" } = {}) {
  root.className = "set-group";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end settingsSection

// generated:begin settingsFoldTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the h3 of the title heading of a folding section, which holds its fold head across the section from its start (.set-group__name--fold) in the document doc and returns it. */
export function settingsFoldTitleElement(doc) {
  return settingsFoldTitleApply(doc.createElement("h3"));
}

/** Sets the class and the attributes of settingsFoldTitle on root, an element that the caller holds, and returns root. */
export function settingsFoldTitleApply(root) {
  root.className = "set-fold-title";
  return root;
}
// generated:end settingsFoldTitle

// generated:begin settingsFoldBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the holder of the box of a folding section, which shows while the section is open and takes no place while it is folded (.set-group[data-folded="true"] > .set-box) in the document doc and returns it. */
export function settingsFoldBoxElement(doc, { open = false } = {}) {
  return settingsFoldBoxApply(doc.createElement("div"), { open });
}

/** Sets the class and the attributes of settingsFoldBox on root, an element that the caller holds, and returns root. */
export function settingsFoldBoxApply(root, { open = false } = {}) {
  root.className = "set-fold-box";
  root.dataset.open = String(open);
  return root;
}
// generated:end settingsFoldBox

// generated:begin settingsFold by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the head of a folding section (.set-fold): the chevron that turns down while the box shows, the title on one line, and at its end the summary while the box is folded and the end parts in the document doc, showing label, exposed as the element name. */
export function settingsFoldElement(doc, { name, label, chevron, expanded = false, summary, end = [] } = {}) {
  const el = doc.createElement("button");
  el.className = "set-fold";
  el.type = "button";
  el.setAttribute("aria-expanded", String(expanded));
  el.dataset.expose = name;
  el.insertAdjacentHTML("beforeend", chevron);
  const labelEl = doc.createElement("span");
  labelEl.className = "set-fold__label";
  labelEl.textContent = label;
  el.append(labelEl);
  const endEl = doc.createElement("span");
  endEl.className = "set-fold__end";
  const summaryEl = doc.createElement("span");
  summaryEl.className = "set-fold__summary";
  summaryEl.textContent = summary;
  endEl.append(summaryEl, ...end);
  el.append(endEl);
  return el;
}
// generated:end settingsFold

/**
 * Section: the group of the settings design (.set-group): the title and the description outside the box, then the parts before the box,
 * the box of the rows (or no box when box is null), and the parts after it. fold makes the whole head row the toggle of the box:
 * {folded, chevron, end, summary, id, name}; the head is a button in the title heading with the chevron, the title and the end slot, and
 * folded hides the box only and shows the summary in the end slot. titleName names the title, controlsSectionTitle of the spec, as the
 * element of that name. Returns {el, head}: head is the fold button, or null.
 */
export function formSection(doc, { label = null, titleName = null, description = null, before = [], box = null, after = [], fold = null }) {
  // The section is settingsSection of the spec, a group named after its title (docs/spec/settings.md#controls).
  // default: a section without a title is a group of no name.
  const el = settingsSectionElement(doc, { label: label ?? "" });
  let head = null;
  if (fold !== null) {
    if (label === null || label === "") throw new Error("a folded Section has a title");
    if (box === null) throw new Error(`the folded Section ${label} has no box to fold`);
    if (typeof fold.folded !== "boolean") throw new Error(`the folded Section ${label} shows ${String(fold.folded)}, which is not a boolean`);
    // The title heading is settingsFoldTitle and the head settingsFold of the spec, of the element name fold.name when the caller
    // gives one; a summary node stands in the summary of the head.
    const title = settingsFoldTitleElement(doc);
    const text = typeof fold.summary === "string" ? fold.summary : "";
    // default: a fold that brings no end parts has an empty end slot.
    head = settingsFoldElement(doc, { name: fold.name, label, chevron: fold.chevron, expanded: !fold.folded, summary: text, end: fold.end ?? [] });
    if (fold.name === undefined) delete head.dataset.expose;
    if (fold.summary !== null && fold.summary !== undefined && typeof fold.summary !== "string") head.querySelector(".set-fold__summary").append(fold.summary);
    head.setAttribute("aria-controls", fold.id);
    title.append(head);
    el.append(title);
  } else if (label !== null && label !== "") el.append(controlsSectionTitleElement(doc, { name: titleName, text: label }));
  // The description is one paragraph, controlsSectionDescription of the spec (docs/spec/settings.md#controls).
  if (description !== null && description !== "") el.append(controlsSectionDescriptionElement(doc, { text: description }));
  el.append(...before);
  if (box !== null) {
    // The box is a group named after its section, as each workbench names it; the box of a folded section stands in settingsFoldBox,
    // which shows it while the section is open.
    const holder = formBox(doc, box, label === null || label === "" ? "" : `${label} 카드`);
    if (fold === null) el.append(holder);
    else {
      const shown = settingsFoldBoxElement(doc, { open: !fold.folded });
      shown.id = fold.id;
      shown.append(holder);
      el.append(shown);
    }
  }
  el.append(...after);
  if (fold !== null) el.dataset.folded = String(fold.folded);
  return { el, head };
}

/** The text of the summary of a fold: a text, the text of a node, or empty for none. */
export function foldSummaryText(summary) {
  return summary === null ? "" : typeof summary === "string" ? summary : summary.textContent;
}

/** Sets the fold of a folded Section: its state, the expanded state of its head and the shown box (docs/spec/settings.md#controls). */
export function setFormFolded(section, folded) {
  const title = [...section.children].find((child) => child.classList.contains("set-fold-title"));
  const shown = [...section.children].find((child) => child.classList.contains("set-fold-box"));
  if (title === undefined || shown === undefined) throw new Error("the Section has no fold");
  section.dataset.folded = String(folded);
  title.firstElementChild.setAttribute("aria-expanded", String(!folded));
  shown.dataset.open = String(!folded);
}

/** Button: a variant, a size (md 28 or sm 24), an optional icon markup before the label, and the icon-only form that keeps its label as its
 * name and title. It is controlsButton of the spec (docs/spec/components/controls.json); the caller gives it its element name. */
export function formButton(doc, { label, variant = "secondary", size = "md", icon = null, iconOnly = false, disabled = false, title = null }) {
  if (!BUTTON_VARIANTS.includes(variant)) throw new Error(`button variant ${variant} is not one of ${BUTTON_VARIANTS.join(", ")}`);
  if (!BUTTON_SIZES.includes(size)) throw new Error(`button size ${size} is not one of ${BUTTON_SIZES.join(", ")}`);
  if (iconOnly && icon === null) throw new Error(`the icon-only button ${label} names no icon`);
  // The tip of an icon-only button is its label, which the part gives it; another button shows its title as its tip.
  const el = controlsButtonElement(doc, { name: "", label, tip: iconOnly ? null : title, icon, variant, size, iconOnly, disabled });
  delete el.dataset.expose;
  return el;
}

// generated:begin controlsLink by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the link of a web address in the document doc, showing text; the kit binds its element name and its command. */
export function formLink(doc, { text, url }) {
  const el = doc.createElement("a");
  el.className = "set-link";
  el.href = url;
  el.title = url;
  el.textContent = text;
  return el;
}
// generated:end controlsLink

// generated:begin controlsOverlayToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** The title of the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown, its tooltip. */
export function controlsOverlayToggleTitle(label, pressed) {
  return pressed ? `${label} 닫고 탭 보기` : `${label} 보기`;
}

/** Creates the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown in the document doc, showing label; the kit binds its element name and its command. */
export function formOverlayToggle(doc, { label, pressed = false }) {
  const el = doc.createElement("button");
  el.className = "set-overlay-toggle";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.title = controlsOverlayToggleTitle(label, pressed);
  const labelEl = doc.createElement("span");
  labelEl.className = "set-overlay-toggle__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end controlsOverlayToggle

/** Toggle: the switch of the design, a button with the role switch whose aria-checked holds its state. */
// generated:begin controlsSegmented by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the segments of a choice in one box of the field height in the document doc: a radio per choice {value, text, icon?, disabled?} of options, now checked. */
export function formSegmented(doc, { label, options, now, disabled = false, report }) {
  const box = doc.createElement("span");
  box.className = "set-segmented";
  box.setAttribute("role", "radiogroup");
  if (typeof label === "string") box.setAttribute("aria-label", label);
  // A now that is no value of the choices and an empty list are reported once, and the group is then disabled with no radio checked.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "controlsSegmented: the options are empty"
    : now !== undefined && !known ? `controlsSegmented: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  const off = disabled || error !== null;
  // A choice of its own field disabled is drawn disabled and takes no stop of the keys (F1987-17.01).
  const stop = known && error === null ? now : options.find((choice) => choice.disabled !== true)?.value;
  const segments = options.map(({ value, text, icon, disabled }) => {
    const el = doc.createElement("button");
    el.type = "button";
    el.className = "set-segmented__b";
    el.setAttribute("role", "radio");
    el.setAttribute("aria-checked", String(error === null && value === now));
    el.tabIndex = value === stop ? 0 : -1;
    el.disabled = off || disabled === true;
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
// generated:end controlsSegmented

/** Badge: a tone (ok, warn, err, acc or neutral) and an optional icon markup before the text. */
export function formBadge(doc, { text, tone = "neutral", icon = null, title = null }) {
  if (!TONES.includes(tone)) throw new Error(`badge tone ${tone} is not one of ${TONES.join(", ")}`);
  // The badge is controlsBadge of the spec (docs/spec/components/controls.json); the caller gives it its element name.
  return controlsBadgeElement(doc, { text, icon, tone, tip: title });
}

/**
 * Chip: a text, the missing form (dashed and struck through, with its reason as the title) and the remove button × with its label and its
 * icon markup. Returns {el, x}: x is the remove button, or null.
 */
export function formChip(doc, { text, missing = null, remove = null }) {
  // The chip and its remove button are controlsChip and controlsChipRemove of the spec (docs/spec/components/controls.json); the caller
  // gives the button its element name and its command.
  // default: a chip that misses nothing shows no tip, the empty text.
  const el = controlsChipElement(doc, { label: text, tip: missing ?? "", missing: missing !== null, removable: remove !== null });
  el.append(controlsChipTextElement(doc, { text }));
  let x = null;
  if (remove !== null) {
    x = controlsChipRemoveElement(doc, { name: "", label: remove.label, iconMarkup: remove.icon });
    delete x.dataset.expose;
    el.append(x);
  }
  return { el, x };
}

// generated:begin controlsCaption by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates one line of muted help text that wraps anywhere in the document doc, showing text; the kit binds its element name and its command. */
export function formCaption(doc, { text, help = false, strong = false, regular = false }) {
  const el = doc.createElement("p");
  el.className = "set-caption";
  el.classList.toggle("set-caption--help", help);
  el.classList.toggle("set-caption--strong", strong);
  el.classList.toggle("set-caption--regular", regular);
  el.textContent = text;
  return el;
}
// generated:end controlsCaption

/**
 * Row: the label with its description (a text or an element) under it, and the control in the control column; wide takes the whole row.
 * The badges stand after the label on its line, a lead element stands before the label, and the extras follow the control.
 */
export function formRow(doc, { label = "", description = null, meta = null, lead = null, control = null, wide = false, indent = false, extras = [], badges = [] }) {
  // The name line is the text controlsRowName of the spec; a text description is the paragraph controlsRowDescription and an element
  // stands as it is.
  const head = [controlsRowNameElement(doc, { text: label }), ...badges];
  if (description) head.push(typeof description === "string" ? controlsRowDescriptionElement(doc, { text: description }) : description);
  if (meta) head.push(part(doc, "p", "set-plugin-meta", meta));
  // A lead, such as the Mark of a plugin, stands before the name in settingsRowLead (.c-l).
  const labelParts = lead === null ? head : [settingsRowLeadElement(doc, { lead: [lead], label: head })];
  const controls = [...(control ? [control] : []), ...extras];
  // A wide row is settingsRowWide: the control takes the whole row and the scope marks wrap after it; another row is settingsRow.
  const el = wide ? settingsRowWideElement(doc, { label: labelParts, control: control ? [control] : [], marks: extras, sub: indent })
    : settingsRowElement(doc, { label: labelParts, control: controls, sub: indent });
  // The row carries its padding (.c-row in .c-card), so the width of the box decides its layout and its padding alike; a sub row stands
  // in the line settingsRowBranch (.c-row.sub), which draws its branch, and starts set-row-sub-pad in at every width.
  if (!indent) return el;
  const line = settingsRowBranchElement(doc);
  line.append(el);
  return line;
}

/** The row of a line that formRow returns: the row itself, or the row inside its settingsRowBranch. */
export function formRowOf(line) {
  return line.classList.contains("set-row-branch") ? line.firstElementChild : line;
}

// generated:begin toastUndo by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the undo toast of the foot of a settings tab: its text and its undo button, a group labelled by text in the document doc and returns it. */
export function toastUndoElement(doc, { name, text = "" } = {}) {
  return toastUndoApply(doc.createElement("div"), { name, text });
}

/** Sets the class and the attributes of toastUndo on root, an element that the caller holds, and returns root. */
export function toastUndoApply(root, { name, text = "" } = {}) {
  root.className = "set-toast";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "status");
  if (text !== "") root.setAttribute("aria-label", text);
  return root;
}
// generated:end toastUndo

// generated:begin toastUndoText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the text of the undo toast, on one line that ends in an ellipsis in the document doc, showing text. */
export function toastUndoTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-toast__text";
  el.textContent = text;
  return el;
}
// generated:end toastUndoText

/** Toast: the status line with its text and its actions after it, the parts toastUndo and toastUndoText of the spec. */
export function formToast(doc, { text, actions = [] }) {
  const el = toastUndoElement(doc);
  el.append(toastUndoTextElement(doc, { text }), ...actions);
  return el;
}

/** KeyLine: a wrapping line of pairs [key text, label], each key in a key box followed by its label, then the controls: the parts
 * controlsKeyLine, controlsKeyItem, controlsKeyBox and controlsKeyText of the spec compose it. */
export function formKeyLine(doc, pairs, controls = []) {
  const line = controlsKeyLineElement(doc);
  for (const [key, label] of pairs) {
    const item = controlsKeyItemElement(doc);
    item.append(controlsKeyBoxElement(doc, { text: key }), controlsKeyTextElement(doc, { text: ` ${label}` }));
    line.append(item);
  }
  line.append(...controls);
  return line;
}

/**
 * Choice: one choice of a list in a box of rows, the text in the weight of a row label, which wraps between words and inside a long word
 * and is never cut, an optional description under it as a help caption, and the small Button label at the end of the row, primary for
 * the current choice and secondary for another. Returns {el, button}: button is the Button that chooses it. The parts controlsChoiceRow,
 * controlsChoiceBody and controlsChoiceText of the spec compose the row.
 */
export function formChoice(doc, { text, current, label, description = null }) {
  const el = controlsChoiceRowElement(doc);
  el.dataset.current = String(current);
  const body = controlsChoiceBodyElement(doc);
  body.append(controlsChoiceTextElement(doc, { text }));
  if (description !== null) body.append(formCaption(doc, { text: description, help: true }));
  const button = formButton(doc, { label, variant: current ? "primary" : "secondary", size: "sm" });
  el.append(body, button);
  return { el, button };
}

// generated:begin controlsValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates a read-only value of a row in the document doc, showing text; the kit binds its element name and its command. */
export function formValue(doc, { text, mono = false }) {
  const el = doc.createElement("span");
  el.className = "set-value";
  el.classList.toggle("set-value--mono", mono);
  el.title = text;
  el.textContent = text;
  return el;
}
// generated:end controlsValue

// generated:begin controlsPath by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates a file path in the small mono font in muted, which wraps anywhere or keeps its end on one line in the document doc, showing text; the kit binds its element name and its command. */
export function formPath(doc, { text, elide = false }) {
  const el = doc.createElement("span");
  el.className = "set-path";
  el.classList.toggle("set-path--elide", elide);
  el.title = text;
  const run = doc.createElement("bdi");
  run.dir = "ltr";
  run.textContent = text;
  el.append(run);
  return el;
}
// generated:end controlsPath

// generated:begin controlsTextInput by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the field of a text in one line or several lines in the document doc, showing now, for the view component kit, which binds it. */
export function formField(doc, { now = "", secret = false, rows = null, placeholder = null, maxLength = null, mono = false, invalid = false, label = null, disabled = false } = {}) {
  const el = doc.createElement(rows === null ? "input" : "textarea");
  el.className = "set-input";
  if (rows !== null) {
    if (secret) throw new Error("controlsTextInput: a secret field is one line");
    if (!Number.isInteger(rows) || rows < 1) throw new Error(`controlsTextInput: a field of lines shows at least 1 row, not ${String(rows)}`);
    el.rows = rows;
    fitLines(doc, el);
  } else el.type = secret ? "password" : "text";
  el.disabled = disabled;
  el.classList.toggle("set-input--mono", mono);
  el.classList.toggle("set-input--invalid", invalid);
  el.spellcheck = false;
  el.autocomplete = "off";
  if (maxLength !== null) cutAtLength(el, maxLength);
  if (label !== null) el.setAttribute("aria-label", label);
  if (placeholder !== null) el.placeholder = placeholder;
  el.value = now;
  return el;
}
// generated:end controlsTextInput

// generated:begin controlsChip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the span of a value chip: its text in a small bordered box on bg4, which ends at its remove button when it is removable and is dashed, faded and struck through when its plugin is missing, a group labelled by label in the document doc and returns it. */
export function controlsChipElement(doc, { name, label = "", tip = "", missing = false, removable = false } = {}) {
  return controlsChipApply(doc.createElement("span"), { name, label, tip, missing, removable });
}

/** Sets the class and the attributes of controlsChip on root, an element that the caller holds, and returns root. */
export function controlsChipApply(root, { name, label = "", tip = "", missing = false, removable = false } = {}) {
  root.className = "set-chip";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  if (tip !== "") root.title = tip;
  root.classList.toggle("set-chip--missing", missing);
  root.classList.toggle("set-chip--removable", removable);
  return root;
}
// generated:end controlsChip

// generated:begin controlsChipText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the text of a value chip, on one line in the document doc, showing text. */
export function controlsChipTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-chip__text";
  el.textContent = text;
  return el;
}
// generated:end controlsChipText

// generated:begin controlsChipRemove by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
// iconMarkup is the markup of icon, "design", which the caller passes, as this file imports nothing.
/** Creates the remove button at the end of a removable chip in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function controlsChipRemoveElement(doc, { name, item = "", label, icon, iconMarkup } = {}) {
  const el = doc.createElement("button");
  el.className = "set-chip__x";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = iconMarkup;
  return el;
}
// generated:end controlsChipRemove
// generated:begin controlsKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the label after the key of a shortcut line, in the help size in muted in the document doc, showing text. */
export function controlsKeyTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-keys__label";
  el.textContent = text;
  return el;
}
// generated:end controlsKeyText
// generated:begin controlsKeyItem by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of one key of a shortcut line: the key box and its label, in a row in the document doc and returns it. */
export function controlsKeyItemElement(doc) {
  return controlsKeyItemApply(doc.createElement("div"));
}

/** Sets the class and the attributes of controlsKeyItem on root, an element that the caller holds, and returns root. */
export function controlsKeyItemApply(root) {
  root.className = "set-keys__item";
  return root;
}
// generated:end controlsKeyItem
// generated:begin controlsKeyLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of a wrapping line of key items, each key box followed by its label, then the controls in the document doc and returns it. */
export function controlsKeyLineElement(doc) {
  return controlsKeyLineApply(doc.createElement("div"));
}

/** Sets the class and the attributes of controlsKeyLine on root, an element that the caller holds, and returns root. */
export function controlsKeyLineApply(root) {
  root.className = "set-keys";
  return root;
}
// generated:end controlsKeyLine
// generated:begin controlsChoiceText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the text of a choice, in the row label weight, which wraps between words and inside a long word in the document doc, showing text. */
export function controlsChoiceTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-choice__text";
  el.textContent = text;
  return el;
}
// generated:end controlsChoiceText
// generated:begin controlsChoiceBody by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the body of a choice: its text and the help caption under it, in a column that takes the rest of the row in the document doc and returns it. */
export function controlsChoiceBodyElement(doc) {
  return controlsChoiceBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of controlsChoiceBody on root, an element that the caller holds, and returns root. */
export function controlsChoiceBodyApply(root) {
  root.className = "set-choice__body";
  return root;
}
// generated:end controlsChoiceBody
// generated:begin controlsChoiceRow by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of one choice of a list in a box: its body with the text and an optional help caption, and the small Button at the end, primary for the current choice in the document doc and returns it. */
export function controlsChoiceRowElement(doc) {
  return controlsChoiceRowApply(doc.createElement("div"));
}

/** Sets the class and the attributes of controlsChoiceRow on root, an element that the caller holds, and returns root. */
export function controlsChoiceRowApply(root) {
  root.className = "set-choice";
  return root;
}
// generated:end controlsChoiceRow
// generated:begin controlsFolder by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the folder control: the folder path, which wraps, and the small Browse button after it, a group named label, in the document doc and returns it. */
export function controlsFolderElement(doc, { label = "" } = {}) {
  return controlsFolderApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of controlsFolder on root, an element that the caller holds, and returns root. */
export function controlsFolderApply(root, { label = "" } = {}) {
  root.className = "set-folder-box";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end controlsFolder

// generated:begin controlsBadge by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates Status pill: text with an optional icon before it, in a tone color on that tone at its mix; tones ok, acc, warn, err, neutral; smaller inside a chip in the document doc, showing text, in the tone of tone, exposed when name is a string. */
export function controlsBadgeElement(doc, { name = null, text, icon = null, tone = null, tip = null, chip = false } = {}) {
  const el = doc.createElement("span");
  el.className = "set-badge";
  el.classList.toggle("set-badge--chip", chip);
  if (tone !== null) el.dataset.tone = tone;
  if (name !== null) el.dataset.expose = name;
  if (tip !== null) el.title = tip;
  if (icon) el.insertAdjacentHTML("beforeend", icon);
  const textEl = doc.createElement("span");
  textEl.className = "set-badge__text";
  textEl.textContent = text;
  el.append(textEl);
  return el;
}
// generated:end controlsBadge

// generated:begin controlsAppliedMark by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the applied mark of a project override in the common scope, the warn badge '<project>: <value>' whose press opens the project scope in the document doc, showing label, exposed as the element name. */
export function controlsAppliedMarkElement(doc, { name, item = "", label } = {}) {
  const el = doc.createElement("button");
  el.className = "set-applied";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const labelEl = doc.createElement("span");
  labelEl.className = "set-applied__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end controlsAppliedMark
// generated:begin controlsKeyBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the key of a shortcut line: its text in the mono font in a small edged box, in fg2 in the document doc, showing text. */
export function controlsKeyBoxElement(doc, { text } = {}) {
  const el = doc.createElement("kbd");
  el.className = "set-keys__key";
  el.textContent = text;
  return el;
}
// generated:end controlsKeyBox

// generated:begin controlsNumber by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the span of the box of a number stepper: − [number unit] + in one field-high frame, a group labelled by label in the document doc and returns it. */
export function controlsNumberElement(doc, { name, label = "", disabled = false } = {}) {
  return controlsNumberApply(doc.createElement("span"), { name, label, disabled });
}

/** Sets the class and the attributes of controlsNumber on root, an element that the caller holds, and returns root. */
export function controlsNumberApply(root, { name, label = "", disabled = false } = {}) {
  root.className = "set-stepper";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.setAttribute("aria-disabled", String(disabled));
  return root;
}
// generated:end controlsNumber

// generated:begin controlsStepButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the − or + button of a number stepper, disabled at its bound in the document doc, showing label, exposed as the element name. */
export function controlsStepButtonElement(doc, { name, label, item = "", disabled = false } = {}) {
  const el = doc.createElement("button");
  el.className = "set-step";
  el.type = "button";
  el.disabled = disabled;
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.textContent = label;
  return el;
}
// generated:end controlsStepButton

// generated:begin controlsStepRule by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the span of the rule line before the number of a stepper in the document doc and returns it. */
export function controlsStepRuleElement(doc) {
  return controlsStepRuleApply(doc.createElement("span"));
}

/** Sets the class and the attributes of controlsStepRule on root, an element that the caller holds, and returns root. */
export function controlsStepRuleApply(root) {
  root.className = "set-step-rule";
  return root;
}
// generated:end controlsStepRule

// generated:begin controlsStepValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the number of a stepper, bare in its box, at the end of its line in the document doc, showing value, exposed as the element name. */
export function controlsStepValueElement(doc, { name, value = "", label = null, disabled = false } = {}) {
  const el = doc.createElement("input");
  el.className = "set-num";
  el.type = "number";
  el.disabled = disabled;
  el.dataset.expose = name;
  el.spellcheck = false;
  el.autocomplete = "off";
  if (label !== null) el.setAttribute("aria-label", label);
  el.value = value;
  return el;
}
// generated:end controlsStepValue

// generated:begin controlsStepUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the span of the unit of a stepper with the rule line after it in the document doc and returns it. */
export function controlsStepUnitElement(doc) {
  return controlsStepUnitApply(doc.createElement("span"));
}

/** Sets the class and the attributes of controlsStepUnit on root, an element that the caller holds, and returns root. */
export function controlsStepUnitApply(root) {
  root.className = "set-unit-in";
  return root;
}
// generated:end controlsStepUnit

// generated:begin controlsStepUnitText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the text of the unit of a stepper in the document doc, showing text. */
export function controlsStepUnitTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-unit-in-text";
  el.textContent = text;
  return el;
}
// generated:end controlsStepUnitText

// generated:begin controlsSliderValueBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the box of the value of a slider: the number and its unit in one field-high frame of the design width, a group labelled by label in the document doc and returns it. */
export function controlsSliderValueBoxElement(doc, { name, label = "", disabled = false } = {}) {
  return controlsSliderValueBoxApply(doc.createElement("div"), { name, label, disabled });
}

/** Sets the class and the attributes of controlsSliderValueBox on root, an element that the caller holds, and returns root. */
export function controlsSliderValueBoxApply(root, { name, label = "", disabled = false } = {}) {
  root.className = "set-num-w";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.setAttribute("aria-disabled", String(disabled));
  return root;
}
// generated:end controlsSliderValueBox

// generated:begin controlsSliderValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the number of a slider, bare in its box, at the end of its line in the document doc, showing value, exposed as the element name. */
export function controlsSliderValueElement(doc, { name, value = "", label = null, disabled = false } = {}) {
  const el = doc.createElement("input");
  el.className = "set-num-box";
  el.type = "number";
  el.disabled = disabled;
  el.dataset.expose = name;
  el.spellcheck = false;
  el.autocomplete = "off";
  if (label !== null) el.setAttribute("aria-label", label);
  el.value = value;
  return el;
}
// generated:end controlsSliderValue

// generated:begin controlsSliderUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the unit of a slider after its number in the document doc, showing text. */
export function controlsSliderUnitElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-unit";
  el.textContent = text;
  return el;
}
// generated:end controlsSliderUnit

// generated:begin controlsSearchBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the box of a search field: the search icon, the field and the key hint in one field-high frame, a group labelled by label in the document doc and returns it. */
export function controlsSearchBoxElement(doc, { name, label = "" } = {}) {
  return controlsSearchBoxApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of controlsSearchBox on root, an element that the caller holds, and returns root. */
export function controlsSearchBoxApply(root, { name, label = "" } = {}) {
  root.className = "set-search-c";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end controlsSearchBox

// generated:begin controlsSearchIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the search icon at the start of a search box in the document doc: icon is the markup of the declared icon search at the stroke design. */
export function controlsSearchIconElement(doc, { icon }) {
  const el = doc.createElement("span");
  el.className = "set-search-icon";
  el.setAttribute("aria-hidden", "true");
  el.innerHTML = icon;
  return el;
}
// generated:end controlsSearchIcon

// generated:begin controlsIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the bare icon a view of the component kit draws, the svg of its markup in the document doc: the svg of the markup icon with the class of the part, which it returns. */
export function controlsIconElement(doc, { icon }) {
  const holder = doc.createElement("template");
  holder.innerHTML = icon;
  const svg = holder.content.firstElementChild;
  svg.classList.add("set-icon");
  return svg;
}
// generated:end controlsIcon

// generated:begin controlsSearchField by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the text of a search, bare in its box between the icon and the key hint in the document doc, showing now, exposed as the element name. */
export function controlsSearchFieldElement(doc, { name, now = "", placeholder = null, label = null } = {}) {
  const el = doc.createElement("input");
  el.className = "set-search-input";
  el.type = "text";
  el.dataset.expose = name;
  el.spellcheck = false;
  el.autocomplete = "off";
  if (label !== null) el.setAttribute("aria-label", label);
  if (placeholder !== null) el.placeholder = placeholder;
  el.value = now;
  return el;
}
// generated:end controlsSearchField

// generated:begin controlsSearchKey by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the span of the key hint at the end of a search box: the key text in an edged box in the document doc and returns it. */
export function controlsSearchKeyElement(doc) {
  return controlsSearchKeyApply(doc.createElement("span"));
}

/** Sets the class and the attributes of controlsSearchKey on root, an element that the caller holds, and returns root. */
export function controlsSearchKeyApply(root) {
  root.className = "set-kbd";
  return root;
}
// generated:end controlsSearchKey

// generated:begin controlsSearchKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the key text of the hint of a search box in the document doc, showing text. */
export function controlsSearchKeyTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-kbd__text";
  el.textContent = text;
  return el;
}
// generated:end controlsSearchKeyText

/**
 * Holds the text of a field to maxLength characters, Unicode scalar values (docs/spec/text-limits.md#unit), where the maxlength
 * attribute would count UTF-16 units: a longer text keeps its first maxLength characters and the caret at the same place or at the
 * end of the cut. A text that an input method still composes is not cut, which would break a Hangul syllable in the middle; the cut
 * runs when the composition ends.
 */
function cutAtLength(input, maxLength) {
  let composing = false;
  const cut = () => {
    const characters = [...input.value];
    // counts items: the characters spread from the text.
    if (characters.length <= maxLength) return;
    // default: a field without a caret, such as one that is not focused, keeps the caret at the end of the cut.
    const caret = input.selectionStart ?? input.value.length;
    input.value = characters.slice(0, maxLength).join("");
    const end = Math.min(caret, input.value.length);
    input.setSelectionRange(end, end);
  };
  input.addEventListener("compositionstart", () => { composing = true; });
  input.addEventListener("compositionend", () => { composing = false; cut(); });
  input.addEventListener("input", (event) => { if (!composing && !event.isComposing) cut(); });
}

/**
 * Keeps a field of several lines at least as high as its content, so the field never scrolls and draws one resize handle
 * (docs/spec/settings.md#controls): the minimum height follows the content at each input and after each change of the width, which
 * changes the wrap of the lines; the handle makes the field taller and never shorter than its content. The fit after a change of the
 * width runs in the next frame, so the change of the height that it makes is not a change inside the observation of the width. A
 * maximum height caps the fit, past which the field scrolls. An empty field fits its placeholder, so a hint longer than its rows shows
 * whole at any width (F2150.1).
 */
export function fitLines(doc, input) {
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

/** Text: the field and its error line under it, in the box of the field (controlsTextBox). */
export function formText(doc, field, line) {
  const wrap = controlsTextBoxElement(doc);
  wrap.append(field, line);
  return wrap;
}

/** The error line of a field, under the field: hidden until formHelpText shows a message (controlsHelpLine). */
export function formHelp(doc) {
  return controlsHelpLineElement(doc, { shown: false });
}

/** Shows message on the error line of a field, with the icon markup icon before it, in the warn color when warn, or hides the line for null
 * (controlsHelpLine). */
export function formHelpText(line, icon, message, warn = false) {
  line.replaceChildren();
  controlsHelpLineApply(line, { shown: message !== null });
  if (message === null) return;
  const doc = line.ownerDocument;
  const tone = warn ? "warn" : "no";
  line.append(controlsHelpIconElement(doc, { icon: "badge-warn", iconMarkup: icon, tone }), controlsHelpTextElement(doc, { text: message, warn }));
}

// generated:begin controlsSelect by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the select of a choice: the chosen choice and a chevron in one box of the field height, and the list of the choices under it in
 * the document doc: the box of the chosen choice {value, text, hint?} of options and the list of every choice. chevron and check are the
 * markup of the declared icons settings-down and settings-check at the strokes design and design, gap and edge the numbers of set-pop-gap
 * and set-pop-edge; choose(value, box) runs on a choice of a new value, and report takes the words of an error. Returns {wrap, box,
 * shown}.
 */
export function formSelect(doc, { label, options, now, disabled = false, report, chevron, check, gap, edge, choose, option = () => {} }) {
  // A now that is no value of the choices and an empty list are reported once, and the box is then disabled and shows no text.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "controlsSelect: the options are empty"
    : now !== undefined && !known ? `controlsSelect: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  // An absent now shows the text of the first choice and checks no option.
  const chosen = error !== null ? undefined : known ? options.find((choice) => choice.value === now) : options[0];
  const wrap = doc.createElement("div");
  wrap.className = "set-select-w";
  const box = doc.createElement("button");
  box.type = "button";
  box.className = "set-select";
  box.setAttribute("role", "combobox");
  box.setAttribute("aria-haspopup", "listbox");
  box.setAttribute("aria-expanded", "false");
  if (typeof label === "string") box.setAttribute("aria-label", label);
  box.value = known ? String(now) : "";
  box.disabled = disabled || error !== null;
  const shown = doc.createElement("span");
  shown.className = "set-select__v";
  // default: a select with no chosen option shows no text.
  shown.textContent = chosen?.text ?? "";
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
    [...list.children].forEach((each, i) => each.classList.toggle("set-opt--hi", i === index));
    // silent: a DOM without scrollIntoView only skips the scroll of the list.
    list.children[index].scrollIntoView?.({ block: "nearest" });
  };
  const open = () => {
    const r = box.getBoundingClientRect();
    list = doc.createElement("div");
    list.className = "set-pop";
    list.setAttribute("role", "listbox");
    list.style.left = `${r.left}px`;
    list.style.top = `${r.bottom + gap}px`;
    list.style.minWidth = `${r.width}px`;
    for (const { value, text, hint } of options) {
      const on = known && value === now;
      const item = doc.createElement("div");
      item.className = "set-opt";
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(on));
      option(item, value);
      const mark = doc.createElement("span");
      mark.className = "set-opt__check";
      if (on) mark.innerHTML = check;
      const words = doc.createElement("span");
      words.textContent = text;
      item.append(mark, words);
      if (hint !== undefined) {
        const end = doc.createElement("span");
        end.className = "set-opt__hint";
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
// generated:end controlsSelect

// generated:begin controlsSectionTitle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the title of a Section of the component set above its box, a heading of level 3 on one line that ends in an ellipsis; a named title is the element of its name in the document doc, showing text, exposed when name is a string. */
export function controlsSectionTitleElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("h3");
  el.className = "set-group__name";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end controlsSectionTitle

// generated:begin controlsSectionDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the description of a Section of the component set under its title, one paragraph that wraps within the reading width in the document doc, showing text. */
export function controlsSectionDescriptionElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-group__desc";
  el.textContent = text;
  return el;
}
// generated:end controlsSectionDescription

// generated:begin controlsRowName by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the name line of a Row of the component set at the top of its label, one line of the row label of the design (.c-lab) that ends in an ellipsis in the document doc, showing text. */
export function controlsRowNameElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-row__name";
  el.textContent = text;
  return el;
}
// generated:end controlsRowName

// generated:begin controlsRowDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the description of a Row of the component set under its label, one paragraph of help text that wraps within the label column in the document doc, showing text. */
export function controlsRowDescriptionElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-row__desc";
  el.textContent = text;
  return el;
}
// generated:end controlsRowDescription
// generated:begin controlsBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the box of the rows of a Section of the component set, the card of the design (.c-card) in the rule line on the card fill, which its rows lay out by, a group named label, in the document doc and returns it. */
export function controlsBoxElement(doc, { label = "" } = {}) {
  return controlsBoxApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of controlsBox on root, an element that the caller holds, and returns root. */
export function controlsBoxApply(root, { label = "" } = {}) {
  root.className = "set-box";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end controlsBox

// generated:begin controlsButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the button of the component set: a label with an optional icon before it, the variants secondary, primary, ghost and danger, the sizes md and sm, an icon-only square and disabled in the document doc, showing label, exposed as the element name. */
export function controlsButtonElement(doc, { name, label, item = "", tip = null, icon = null, variant = "secondary", size = "md", iconOnly = false, disabled = false, selected = false } = {}) {
  if (!["secondary","primary","ghost","danger"].includes(variant)) throw new Error(`controlsButton variant ${variant} is not one of secondary, primary, ghost, danger`);
  if (!["md","sm"].includes(size)) throw new Error(`controlsButton size ${size} is not one of md, sm`);
  const el = doc.createElement("button");
  el.className = "set-btn";
  el.type = "button";
  el.disabled = disabled;
  el.dataset.variant = variant;
  el.dataset.size = size;
  el.classList.toggle("set-btn--iconOnly", iconOnly);
  el.classList.toggle("set-btn--selected", selected);
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  if (tip !== null) el.title = tip;
  if (icon) el.insertAdjacentHTML("beforeend", icon);
  const labelEl = doc.createElement("span");
  labelEl.className = "set-btn__label";
  labelEl.textContent = label;
  if (!iconOnly) el.append(labelEl);
  if (iconOnly) {
    el.setAttribute("aria-label", label);
    el.title = label;
  }
  return el;
}
// generated:end controlsButton
// generated:begin controlsToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the switch of a setting: a track of the toggle width and height in edge, and a knob at the start, in the rail track and at the end while checked in the document doc. */
export function controlsToggleElement(doc, { name, label, now = false, disabled = false } = {}) {
  const el = doc.createElement("button");
  el.type = "button";
  el.className = "set-toggle";
  el.dataset.expose = name;
  el.setAttribute("role", "switch");
  el.setAttribute("aria-checked", String(now));
  el.setAttribute("aria-label", label);
  el.disabled = disabled;
  const knob = doc.createElement("span");
  knob.className = "set-toggle__knob";
  el.append(knob);
  return el;
}
// generated:end controlsToggle

// generated:begin settingsRowPad by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the line of a row of its own kind in the box of its section (.c-row in .c-card), such as a caption row, a list row or a plugin card: the row inside the padding of a row, which a narrow box makes smaller; settingsRow and settingsRowWide carry this padding themselves; a sub row of its own kind starts set-row-sub-pad inside the box in the document doc and returns it. */
export function settingsRowPadElement(doc, { sub = false } = {}) {
  return settingsRowPadApply(doc.createElement("div"), { sub });
}

/** Sets the class and the attributes of settingsRowPad on root, an element that the caller holds, and returns root. */
export function settingsRowPadApply(root, { sub = false } = {}) {
  root.className = "set-row-pad";
  root.classList.toggle("set-row-pad--sub", sub);
  return root;
}
// generated:end settingsRowPad

// generated:begin settingsRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of a settings row (.c-row): the label area, the name with its description or settingsRowLead, and the control column set-control-w wide at its end (.c-ctl), with the control and the scope marks that wrap at its end; a narrow row gives its label a share of the row and its control the rest, and a narrower one stacks them; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at every width; the row carries the padding of .c-row, so the width of its box decides both its layout and its padding in the document doc and returns it. */
export function settingsRowElement(doc, { label = [], control = [], children = [], sub = false } = {}) {
  return settingsRowApply(doc.createElement("div"), { label, control, children, sub });
}

/** Sets the class and the attributes of settingsRow on root, an element that the caller holds, and returns root. */
export function settingsRowApply(root, { label = [], control = [], children = [], sub = false } = {}) {
  root.className = "set-row";
  root.classList.toggle("set-row--sub", sub);
  const doc = root.ownerDocument;
  const labelEl = doc.createElement("div");
  labelEl.className = "set-row__label";
  labelEl.append(...label);
  const controlEl = doc.createElement("div");
  controlEl.className = "set-row__control";
  controlEl.append(...control);
  root.append(labelEl, controlEl, ...children);
  return root;
}
// generated:end settingsRow

// generated:begin settingsRowLead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the label area of a row that leads with a mark (.c-l): the mark, then the name with its description, set-lead-gap apart in the document doc and returns it. */
export function settingsRowLeadElement(doc, { lead = [], label = [], children = [] } = {}) {
  return settingsRowLeadApply(doc.createElement("div"), { lead, label, children });
}

/** Sets the class and the attributes of settingsRowLead on root, an element that the caller holds, and returns root. */
export function settingsRowLeadApply(root, { lead = [], label = [], children = [] } = {}) {
  root.className = "set-row-lead";
  const doc = root.ownerDocument;
  const markEl = doc.createElement("div");
  markEl.className = "set-row-lead__mark";
  markEl.append(...lead);
  const headEl = doc.createElement("div");
  headEl.className = "set-row-lead__head";
  headEl.append(...label);
  root.append(markEl, headEl, ...children);
  return root;
}
// generated:end settingsRowLead

// generated:begin settingsRowWide by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of a wide settings row (.c-row.wide): the name with its description over the control, which takes the whole row, and the scope marks that wrap after it; a sub row (.c-row.sub) starts set-row-sub-pad inside the box at every width; the row carries the padding of .c-row, so the width of its box decides both its layout and its padding in the document doc and returns it. */
export function settingsRowWideElement(doc, { label = [], control = [], marks = [], children = [], sub = false } = {}) {
  return settingsRowWideApply(doc.createElement("div"), { label, control, marks, children, sub });
}

/** Sets the class and the attributes of settingsRowWide on root, an element that the caller holds, and returns root. */
export function settingsRowWideApply(root, { label = [], control = [], marks = [], children = [], sub = false } = {}) {
  root.className = "set-row-wide";
  root.classList.toggle("set-row-wide--sub", sub);
  const doc = root.ownerDocument;
  const labelEl = doc.createElement("div");
  labelEl.className = "set-row-wide__label";
  labelEl.append(...label);
  const controlEl = doc.createElement("div");
  controlEl.className = "set-row-wide__control";
  const mainEl = doc.createElement("div");
  mainEl.className = "set-row-wide__main";
  mainEl.append(...control);
  controlEl.append(mainEl, ...marks);
  root.append(labelEl, controlEl, ...children);
  return root;
}
// generated:end settingsRowWide

// generated:begin controlsTextBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of Text: the field and its error line under it, in one column of the width of the field, a group labelled by label in the document doc and returns it. */
export function controlsTextBoxElement(doc, { name, label = "" } = {}) {
  return controlsTextBoxApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of controlsTextBox on root, an element that the caller holds, and returns root. */
export function controlsTextBoxApply(root, { name, label = "" } = {}) {
  root.className = "set-text-w";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end controlsTextBox

// generated:begin controlsHelpLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of the help line under a control: its warn icon and its message at the error or the warn color, hidden while no message is shown in the document doc and returns it. */
export function controlsHelpLineElement(doc, { shown = false } = {}) {
  return controlsHelpLineApply(doc.createElement("div"), { shown });
}

/** Sets the class and the attributes of controlsHelpLine on root, an element that the caller holds, and returns root. */
export function controlsHelpLineApply(root, { shown = false } = {}) {
  root.className = "set-help";
  root.setAttribute("role", "status");
  root.dataset.shown = String(shown);
  return root;
}
// generated:end controlsHelpLine

// generated:begin controlsHelpIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
// iconMarkup is the markup of icon, "design", which the caller passes, as this file imports nothing.
/** Creates the warn icon at the start of a help line in the document doc, drawing the declared icon icon in the tone of tone. */
export function controlsHelpIconElement(doc, { icon, tone = null, iconMarkup } = {}) {
  const el = doc.createElement("span");
  el.className = "set-help__icon";
  if (tone !== null) el.dataset.tone = tone;
  el.innerHTML = iconMarkup;
  return el;
}
// generated:end controlsHelpIcon

// generated:begin controlsHelpText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the message of a help line, in the error or the warn color in the document doc, showing text. */
export function controlsHelpTextElement(doc, { text, warn = false } = {}) {
  const el = doc.createElement("span");
  el.className = "set-help__text";
  el.classList.toggle("set-help__text--warn", warn);
  el.textContent = text;
  return el;
}
// generated:end controlsHelpText

// generated:begin controlsSlider by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the div of Slider: the range filled in rail up to the value with a round thumb, followed by the value box, a group named label, in the document doc and returns it. */
export function controlsSliderElement(doc, { label = "" } = {}) {
  return controlsSliderApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of controlsSlider on root, an element that the caller holds, and returns root. */
export function controlsSliderApply(root, { label = "" } = {}) {
  root.className = "set-slider";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end controlsSlider

// generated:begin controlsSliderRange by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the range of a Slider: a track in edge filled in rail up to the value, with a round thumb in the document doc, showing value from min to max, exposed as the element name; change runs with the value and whether it is done at each input and at the change. */
export function controlsSliderRangeElement(doc, { name, value, min, max, step = 1, label, disabled = false, change = null } = {}) {
  const el = doc.createElement("input");
  el.className = "set-range";
  el.type = "range";
  el.disabled = disabled;
  el.dataset.expose = name;
  el.setAttribute("aria-label", label);
  Object.assign(el, { min: String(min), max: String(max), step: String(step), value: String(value) });
  // The fill runs to the share of the value in the range, at each input too.
  const fill = () => el.style.setProperty("--fill-to", `${((Number(el.value) - min) / (max - min)) * 100}%`);
  fill();
  el.addEventListener("input", fill);
  if (change !== null) {
    el.addEventListener("input", () => change(Number(el.value), false));
    el.addEventListener("change", () => change(Number(el.value), true));
  }
  return el;
}
// generated:end controlsSliderRange

// generated:begin settingsRowBranch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the line of a sub row in the box of its section (.c-row.sub): the row, which carries its padding and starts set-row-sub-pad inside the box, and a branch line in edge from the line above the row down to its middle, which turns toward the row in the document doc and returns it. */
export function settingsRowBranchElement(doc) {
  return settingsRowBranchApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsRowBranch on root, an element that the caller holds, and returns root. */
export function settingsRowBranchApply(root) {
  root.className = "set-row-branch";
  return root;
}
// generated:end settingsRowBranch

// generated:begin controlsActivityDot by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** Creates the activity dot of a layer tab chip in the document doc, in the tone of activity. */
export function controlsActivityDotElement(doc, { activity = null } = {}) {
  const el = doc.createElement("span");
  el.className = "set-activity-dot";
  if (activity !== null) el.dataset.activity = activity;
  return el;
}
// generated:end controlsActivityDot

// generated:begin settingsSurface by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the surface of the form components in a document of its own, such as a view: a column of the text color, font, size and line height of the settings tab, the container of its rows, in border boxes and whole words in the document doc and returns it. */
export function settingsSurfaceElement(doc) {
  return settingsSurfaceApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSurface on root, an element that the caller holds, and returns root. */
export function settingsSurfaceApply(root) {
  root.className = "set-surface";
  return root;
}
// generated:end settingsSurface
