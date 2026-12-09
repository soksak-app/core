// The view component kit (docs/spec/plugins.md#view-component-kit): the form components that core draws in its settings tab, for a view
// page, which the view import map serves as @soksak/plugin-api/ui. Each component draws the shape of ui-shapes.js, the tracked copy of the
// shapes that the settings components of the workbench draw (components-form.js of the workbench), and is styled by ui-style.js, the rules of
// those components that scripts/generate-view-ui.mjs takes from the stylesheet of the workbench, on the theme tokens that core sends to every
// view. So a view and the settings tab draw one object from one source; scripts/check-generated-copies.mjs fails when the copies differ.
//
// Every operable element of a component runs a declared command of the plugin through the binder of the view (the exposure of the view,
// createExpose over the view bridge) and carries its element name, as the exposure rules of a document require
// (docs/spec/exposure.md#user-interface). The module imports only modules of this package, so the core root serves it to a view.

import {
  BUTTON_SIZES, BUTTON_VARIANTS, TONES, contextIconMarkup, controlsButtonElement, designIconMarkup, formBadge, formButton, formCaption, formChip, formField, formHelp,
  formHelpText, formIcon, formKeyLine, formLink, formOverlayToggle, formPath, formRow, formSection, formSegmented, controlsToggleElement, formSelect, formSurface, formText, formToast, formValue, formChoice, setFormFolded,
} from "./ui-shapes.js";
import { createBinder } from "./binder.js";
import { CONTEXT_ICONS, DESIGN_ICONS, ICON_STROKES } from "./ui-icons.js";
import { SELECT_METRICS, UI_STYLE } from "./ui-style.js";

export { BUTTON_SIZES, BUTTON_VARIANTS, TONES, UI_STYLE };

/** The names of the core icons of icon(name), and of the design icons that the icon props of the components name. */
export const ICON_NAMES = Object.freeze(Object.keys(CONTEXT_ICONS));
export const DESIGN_ICON_NAMES = Object.freeze(Object.keys(DESIGN_ICONS));

/** The core icon name as SVG markup in the box of its declaration, stroke paths only, with no style: the icon(name) of a surface context.
 * Throws for an unknown name. */
export function icon(name) {
  if (!Object.hasOwn(CONTEXT_ICONS, name)) throw new Error(`unknown icon: ${name}`);
  const { svg, box } = CONTEXT_ICONS[name];
  return contextIconMarkup(svg, box);
}

/** The design icon name as SVG markup in the box and the shape of its declaration, drawn at the named stroke stroke of the declaration,
 * design for the icons of the settings design. Throws for an unknown name, and a TypeError for a stroke that is no name of iconStrokes. */
export function designIcon(name, stroke = "design") {
  if (!Object.hasOwn(DESIGN_ICONS, name)) throw new Error(`unknown design icon: ${name}`);
  // A width, such as 1.6 or "1.6", is a stroke of another kind since the strokes are named (F1987-6.9): refused, never drawn at no stroke.
  if (typeof stroke !== "string" || !Object.hasOwn(ICON_STROKES, stroke)) throw new TypeError("designIcon requires stroke as a name of iconStrokes");
  const { svg, box, shape } = DESIGN_ICONS[name];
  return designIconMarkup(svg, box, shape, ICON_STROKES[stroke]);
}

/**
 * The binder of a view over its view bridge: each press runs its command through runtime.command of the bridge, the one route of a view to
 * a command of core or of its plugin (docs/spec/native-surfaces.md#view-surfaces), and only a command that the start values of the view
 * declare can be bound. declarations defaults to the declarations of window.sokSurface.
 */
export function viewBinder(bridge, { declarations = globalThis.window?.sokSurface?.declarations } = {}) {
  if (typeof bridge?.runtime?.command !== "function") throw new TypeError("viewBinder requires the view bridge, createViewBridge of @soksak/plugin-api/view");
  if (!Array.isArray(declarations?.commands)) throw new TypeError("viewBinder requires the declarations of the view, with its commands");
  const declared = new Set(declarations.commands.map(({ name }) => name));
  return createBinder((name, params) => bridge.runtime.command(name, params), {
    check(name) {
      if (!declared.has(name)) throw new Error(`command ${name} is not declared`);
    },
  });
}

// The roots whose stylesheet the kit installed, so each root holds the stylesheet once.
const styled = new WeakSet();
// The count of the folded sections of each document, which names the box that the head of each one controls.
const folds = new WeakMap();

/** The document of a root: the root itself, or the document of a shadow root. */
const documentOf = (root) => (root.nodeType === 9 ? root : root.ownerDocument);

/**
 * Installs the stylesheet of the kit in root once: an adopted constructed stylesheet where the root has adoptedStyleSheets, else a style
 * element at the end of the head of the document or of the shadow root.
 */
function installStyle(root) {
  if (styled.has(root)) return;
  const doc = documentOf(root);
  const view = doc.defaultView;
  if (Array.isArray(root.adoptedStyleSheets) && typeof view.CSSStyleSheet?.prototype?.replaceSync === "function") {
    const sheet = new view.CSSStyleSheet();
    sheet.replaceSync(UI_STYLE);
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet];
  } else {
    const style = doc.createElement("style");
    style.textContent = UI_STYLE;
    (root.nodeType === 9 ? root.head : root).append(style);
  }
  styled.add(root);
}

/** Refuses a component prop that is not a non-empty text. */
function requireText(component, prop, value) {
  if (typeof value !== "string" || value === "") throw new TypeError(`${component} requires ${prop} as a non-empty text`);
}

/** Whether a value is a node of a document. */
const isNode = (value) => value !== null && typeof value === "object" && typeof value.nodeType === "number";

/** Refuses a component prop that is not a list of nodes. */
function requireNodes(component, prop, value) {
  if (!Array.isArray(value) || !value.every(isNode)) throw new TypeError(`${component} requires ${prop} as a list of nodes`);
}

/** Refuses a component prop that is not one node. A list or a text is refused, so it is never drawn as its text. */
function requireNode(component, prop, value) {
  if (!isNode(value)) throw new TypeError(`${component} requires ${prop} as a node`);
}

/** Refuses a component prop that is not a node or null. */
function requireNodeOrNull(component, prop, value) {
  if (value !== null && !isNode(value)) throw new TypeError(`${component} requires ${prop} as a node or null`);
}

/** Refuses a component prop that is not a text or null. */
function requireTextOrNull(component, prop, value) {
  if (value !== null && typeof value !== "string") throw new TypeError(`${component} requires ${prop} as a text or null`);
}

/** Refuses a component prop that is not a boolean. */
function requireBoolean(component, prop, value) {
  if (typeof value !== "boolean") throw new TypeError(`${component} requires ${prop} as a boolean`);
}

/** Refuses options that are not pairs [value, text], or with hints [value, text, hint] of texts. */
function requireOptions(component, options, hints, message) {
  const valid = (item) => Array.isArray(item) && (item.length === 2 || (hints && item.length === 3)) && typeof item[1] === "string" &&
    (item.length === 2 || typeof item[2] === "string");
  if (!options.every(valid)) throw new TypeError(`${component} requires options as ${message}`);
}

/** Refuses params that are not a plain object. */
function requireParams(component, params) {
  if (params === null || typeof params !== "object" || Array.isArray(params)) throw new TypeError(`${component} requires params as an object`);
}

/**
 * Creates the kit of one root of a view.
 *
 *     root     the document of the view, or a shadow root in it; the kit installs its stylesheet there once and draws in its document
 *     binder   the binder of the view: an object with bind(element, command, params, options) as createBinder makes it, such as
 *              viewBinder(bridge), which runs each command through the view bridge; each operable element of a component is bound with it
 *     report   report(error) receives a refused binding, such as a command that the view does not declare, and a run that failed
 *
 * Returns the frozen components. Every component that holds an operable element takes command, params and expose, the element name
 * of that element; a press runs command with params, and a value runs it with the value as valueName.
 */
export function createUi({ root, binder, report }) {
  if (root?.nodeType !== 9 && root?.nodeType !== 11) throw new TypeError("createUi requires the document of the view or a shadow root as root");
  if (typeof binder?.bind !== "function") throw new TypeError("createUi requires the binder of the view, an object with bind");
  if (typeof report !== "function") throw new TypeError("createUi requires the report function of a refused binding");
  const doc = documentOf(root);
  installStyle(root);
  const bind = (component, el, command, params, expose, options) => {
    requireText(component, "command", command);
    requireText(component, "expose", expose);
    el.dataset.expose = expose;
    // A run that fails reaches report as a refused binding does, so no failure of a press is lost.
    const done = binder.bind(el, command, params, { ...options, failed: report });
    if (typeof done?.then === "function") done.then(undefined, report);
    return el;
  };
  const iconOf = (name) => (name === null ? null : designIcon(name));

  /** Surface: the text color, font, size and line height of the settings tab, the container of the components of a page. */
  function Surface({ children = [] } = {}) {
    requireNodes("Surface", "children", children);
    return formSurface(doc, children);
  }

  /** Button: a variant (primary, secondary, ghost or danger), a size (md 28 or sm 24), an optional design icon before the label, and the icon-only form. */
  function Button({ label, variant = "secondary", size = "md", icon: name = null, iconOnly = false, disabled = false, title = null, command, params = {}, expose }) {
    requireText("Button", "label", label);
    requireBoolean("Button", "iconOnly", iconOnly);
    requireBoolean("Button", "disabled", disabled);
    requireTextOrNull("Button", "title", title);
    requireParams("Button", params);
    // The icon-only form is the generated controlsButton of the spec (docs/spec/components/controls.json).
    const el = iconOnly
      ? controlsButtonElement(doc, { name: expose ?? "", label, variant, size, icon: iconOf(name), iconOnly: true, disabled })
      : formButton(doc, { label, variant, size, icon: iconOf(name), disabled, title });
    if (iconOnly && title !== null) el.title = title;
    return bind("Button", el, command, params, expose);
  }

  /**
   * Link: the text of a web address whose press opens it in the window of the view with core.url.open {url, target?}, where target is the
   * target of docs/spec/cli.md#opening-an-address (modal when absent); the anchor does not navigate the document of the view.
   */
  function Link({ text, url, target = null, expose }) {
    requireText("Link", "text", text);
    requireText("Link", "url", url);
    requireTextOrNull("Link", "target", target);
    const el = formLink(doc, { text, url });
    el.addEventListener("click", (event) => event.preventDefault());
    return bind("Link", el, "core.url.open", target === null ? { url } : { url, target }, expose);
  }

  /** IconButton: the small ghost icon-only Button, whose label is its name and title. */
  function IconButton({ icon: name, label, variant = "ghost", size = "sm", disabled = false, command, params = {}, expose }) {
    requireText("IconButton", "icon", name);
    return Button({ label, variant, size, icon: name, iconOnly: true, disabled, command, params, expose });
  }

  /** OverlayToggle: the toggle of a tab overlay of a card head, whose press runs command with params and the other state as valueName. */
  function OverlayToggle({ label, shown, command, params = {}, valueName = "shown", expose }) {
    requireText("OverlayToggle", "label", label);
    requireBoolean("OverlayToggle", "shown", shown);
    requireParams("OverlayToggle", params);
    return bind("OverlayToggle", formOverlayToggle(doc, { label, pressed: shown }), command, { ...params, [valueName]: !shown }, expose);
  }

  /** Toggle: the switch, whose press runs command with params and the other state as valueName. */
  function Toggle({ now, label, disabled = false, command, params = {}, valueName = "value", expose }) {
    if (typeof now !== "boolean") throw new TypeError(`Toggle ${label} shows ${String(now)}, which is not a boolean`);
    requireText("Toggle", "label", label);
    requireBoolean("Toggle", "disabled", disabled);
    requireParams("Toggle", params);
    return bind("Toggle", controlsToggleElement(doc, { name: expose, label, now, disabled }), command, { ...params, [valueName]: !now }, expose);
  }

  /** Segmented: two or more segments [value, text] in one box; a segment runs command with params and its value as valueName. */
  function Segmented({ options, now, icons = {}, label = null, disabled = false, command, params = {}, valueName = "value", expose }) {
    if (!Array.isArray(options) || options.length < 2) throw new TypeError("Segmented takes at least 2 options");
    requireOptions("Segmented", options, false, "a list of [value, text]");
    if (!options.some(([value]) => value === now)) throw new TypeError(`Segmented shows ${String(now)}, which is not one of its options`);
    requireTextOrNull("Segmented", "label", label);
    if (icons === null || typeof icons !== "object" || Array.isArray(icons)) throw new TypeError("Segmented requires icons as an object");
    requireBoolean("Segmented", "disabled", disabled);
    requireParams("Segmented", params);
    // A choice of the radios is {value, text, icon?}, the icon as the markup of its design icon (docs/spec/host-parity.md).
    const choices = options.map(([value, text]) => ({ value, text, ...(Object.hasOwn(icons, value) ? { icon: designIcon(icons[value]) } : {}) }));
    const { box, segments } = formSegmented(doc, { label, options: choices, now, disabled, report: (text) => report(new Error(text)) });
    for (const { value, el } of segments) bind("Segmented", el, command, { ...params, [valueName]: value }, expose);
    return box;
  }

  /**
   * Select: the value and the chevron in one box and the list of its options ([value, label] or [value, label, hint]); a chosen option runs
   * command with params and its value as valueName, and the press of the box only opens the list.
   */
  function Select({ options, now, label = null, disabled = false, command, params = {}, valueName = "value", expose }) {
    if (!Array.isArray(options) || options.length < 1) throw new TypeError("Select takes at least 1 option");
    requireOptions("Select", options, true, "a list of [value, label] or [value, label, hint] with texts");
    if (!options.some(([value]) => value === now)) throw new TypeError(`Select shows ${String(now)}, which is not one of its options`);
    requireTextOrNull("Select", "label", label);
    requireBoolean("Select", "disabled", disabled);
    requireParams("Select", params);
    const choose = (value, box) => box.dispatchEvent(new (box.ownerDocument.defaultView.CustomEvent)("ui-choose", { detail: value }));
    const option = (item) => { item.dataset.expose = expose; };
    // A choice of the select is {value, text, hint?} (docs/spec/host-parity.md).
    const choices = options.map(([value, text, hint]) => ({ value, text, ...(hint === undefined ? {} : { hint }) }));
    const { wrap, box } = formSelect(doc, { options: choices, now, label, disabled, report: (text) => report(new Error(text)), chevron: designIcon("settings-down"),
      check: designIcon("settings-check"), gap: SELECT_METRICS["set-pop-gap"], edge: SELECT_METRICS["set-pop-edge"], choose, option });
    bind("Select", box, command, (e) => ({ ...params, [valueName]: e.detail }), expose, { event: "ui-choose" });
    return wrap;
  }

  /**
   * Text: one line, or several lines with multiline, that runs command with params and its text as valueName when it changes (Enter or
   * blur for one line, blur for several). validate(text) gives the message of a text that is not stored: the field keeps the text, shows the
   * message on its error line and runs no command. mono draws a field of code in the mono font.
   */
  function Text({ now = "", multiline = false, rows = 3, placeholder = null, maxLength = null, mono = false, label, disabled = false, validate = null,
    command, params = {}, valueName = "value", expose }) {
    if (typeof now !== "string") throw new TypeError("Text requires now as a text");
    requireText("Text", "label", label);
    requireBoolean("Text", "multiline", multiline);
    requireBoolean("Text", "mono", mono);
    requireBoolean("Text", "disabled", disabled);
    requireTextOrNull("Text", "placeholder", placeholder);
    if (maxLength !== null && (!Number.isInteger(maxLength) || maxLength < 1)) throw new TypeError("Text requires maxLength as a positive integer or null");
    requireParams("Text", params);
    if (validate !== null && typeof validate !== "function") throw new TypeError("Text validate is a function of the text");
    const input = formField(doc, { now, rows: multiline ? rows : null, placeholder, maxLength, mono, label, disabled });
    const line = formHelp(doc);
    const show = (message) => {
      input.classList.toggle("set-input--invalid", message !== null);
      input.setAttribute("aria-invalid", String(message !== null));
      formHelpText(line, designIcon("badge-warn"), message);
    };
    const messageOf = (value) => (validate === null ? null : validate(value));
    input.addEventListener("input", () => { if (validate !== null) show(messageOf(input.value)); });
    bind("Text", input, command, () => ({ ...params, [valueName]: input.value }), expose, {
      event: "change",
      when: () => {
        const message = messageOf(input.value);
        show(message);
        return message === null;
      },
    });
    if (validate !== null) show(messageOf(now));
    return formText(doc, input, line);
  }

  /** Badge: a tone (ok, warn, err, acc or neutral), an optional design icon before the text, and an optional title. */
  function Badge({ text, tone = "neutral", icon: name = null, title = null }) {
    requireText("Badge", "text", text);
    requireTextOrNull("Badge", "title", title);
    return formBadge(doc, { text, tone, icon: iconOf(name), title });
  }

  /**
   * Chip: a text, the missing form with its reason, and the remove button × of a removable chip: remove is {command, params, expose, label},
   * and its press runs command with params.
   */
  function Chip({ text, missing = null, remove = null }) {
    requireText("Chip", "text", text);
    requireTextOrNull("Chip", "missing", missing);
    if (remove !== null && (typeof remove !== "object" || Array.isArray(remove))) throw new TypeError("Chip requires remove as an object or null");
    // default: a remove without params runs its command with no params.
    const removeParams = remove === null || remove.params === undefined ? {} : remove.params;
    if (remove !== null) {
      requireText("Chip", "remove.label", remove.label);
      requireParams("Chip", removeParams);
    }
    const { el, x } = formChip(doc, { text, missing, remove: remove === null ? null : { label: remove.label, icon: designIcon("settings-close") } });
    if (x !== null) bind("Chip", x, remove.command, removeParams, remove.expose);
    return el;
  }

  /**
   * Section: the title and the description outside the box, then the before parts, the rows in one box (or a card in the box, or a
   * content without the box), and the after parts. fold makes the whole head row the toggle of the box: {folded, command, params, expose,
   * end, summary}; a press runs command with params and folded as the other state, end holds the nodes at the end of the head, such as a
   * count Badge, and summary is a node that the head shows while the section is folded. A folded section hides its box only.
   */
  function Section({ label = null, description = null, rows = null, card = null, content = null, before = [], after = [], fold = null }) {
    if ([rows, card, content].filter((part) => part !== null).length !== 1) throw new TypeError("Section takes one of rows, a card or a content");
    if (rows !== null) requireNodes("Section", "rows", rows);
    if (card !== null) requireNode("Section", "card", card);
    if (content !== null) requireNode("Section", "content", content);
    requireTextOrNull("Section", "label", label);
    requireTextOrNull("Section", "description", description);
    requireNodes("Section", "before", before);
    requireNodes("Section", "after", after);
    const box = content !== null ? null : card !== null ? [card] : rows.length > 0 ? rows : null;
    let shapeFold = null;
    // default: a fold without params runs its command with the fold state only, and a fold without end or summary shows none.
    const { params: foldParams = {}, end = [], summary = null } = fold === null ? {} : fold;
    if (fold !== null) {
      requireParams("Section", foldParams);
      requireNodes("Section", "fold.end", end);
      requireNodeOrNull("Section", "fold.summary", summary);
      const count = folds.has(doc) ? folds.get(doc) + 1 : 1;
      folds.set(doc, count);
      shapeFold = { folded: fold.folded, chevron: designIcon("chevron-right", "icon"), end, summary, id: `sok-ui-fold-${count}` };
    }
    const { el, head } = formSection(doc, { label, description, before, box, after: content !== null ? [content, ...after] : after, fold: shapeFold });
    // The press runs the command with the other state of the section as it stands at the press, so a section folded by setFolded stays right.
    if (head !== null) bind("Section", head, fold.command, () => ({ ...foldParams, folded: el.dataset.folded !== "true" }), fold.expose);
    return el;
  }

  /** Folds or unfolds a folded Section in place: its state, the expanded state of its head and its box. */
  function setFolded(section, folded) {
    if (!isNode(section) || section.dataset?.folded === undefined) throw new TypeError("setFolded requires a folded Section");
    if (typeof folded !== "boolean") throw new TypeError("setFolded requires folded as a boolean");
    setFormFolded(section, folded);
  }

  /**
   * Row: the label, an optional description under it (a text or a node) and the badges after it, and the control with its extras in the
   * control column; wide gives the control the whole row under the label.
   */
  function Row({ label = "", description = null, control = null, extras = [], badges = [], wide = false, indent = false }) {
    if (typeof label !== "string") throw new TypeError("Row requires label as a text");
    if (description !== null && typeof description !== "string" && !isNode(description)) {
      throw new TypeError("Row requires description as a text, a node or null");
    }
    requireNodeOrNull("Row", "control", control);
    requireNodes("Row", "extras", extras);
    requireNodes("Row", "badges", badges);
    requireBoolean("Row", "wide", wide);
    requireBoolean("Row", "indent", indent);
    return formRow(doc, { label, description, control, extras, badges, wide, indent });
  }

  /** Caption: one line of muted text that wraps; help draws the help caption of a row. */
  function Caption({ text, help = false }) {
    requireText("Caption", "text", text);
    requireBoolean("Caption", "help", help);
    return formCaption(doc, { text, help });
  }

  /** Toast: the status line with its text and its actions, such as a ghost sm Button. */
  function Toast({ text, actions = [] }) {
    requireText("Toast", "text", text);
    requireNodes("Toast", "actions", actions);
    return formToast(doc, { text, actions });
  }

  /** KeyLine: a wrapping line of pairs [key text, label], each key in a key box followed by its label, then the controls. */
  function KeyLine({ pairs, controls = [] }) {
    if (!Array.isArray(pairs) || !pairs.every((pair) => Array.isArray(pair) && pair.length === 2 && pair.every((text) => typeof text === "string"))) {
      throw new TypeError("KeyLine requires pairs as a list of [key, label] texts");
    }
    requireNodes("KeyLine", "controls", controls);
    return formKeyLine(doc, pairs, controls);
  }

  /**
   * Choice: one choice of a list as a row of a Section box: the text, which wraps and is never cut, an optional description under it,
   * and the small Button label at the end, primary for the current choice; its press runs command with params.
   */
  function Choice({ text, current, label = "선택", description = null, command, params = {}, expose }) {
    requireText("Choice", "text", text);
    requireBoolean("Choice", "current", current);
    requireText("Choice", "label", label);
    requireTextOrNull("Choice", "description", description);
    requireParams("Choice", params);
    const { el, button } = formChoice(doc, { text, current, label, description });
    bind("Choice", button, command, params, expose);
    return el;
  }

  /** Value: a read-only value in one line in the text color at the size of the rows, or in the mono font with mono; a long value ends in an ellipsis and keeps the whole value as its title. */
  function Value({ text, mono = false }) {
    requireText("Value", "text", text);
    requireBoolean("Value", "mono", mono);
    return formValue(doc, { text, mono });
  }

  /** Path: a path in one line in the mono font, which elides its front so its end stays; the whole path is its title. */
  function Path({ text }) {
    requireText("Path", "text", text);
    return formPath(doc, { text, elide: true });
  }

  /** Icon: the element of the core icon name (icon(name)), drawn with the stroke of the core icons at the icon size. */
  function Icon(name) {
    return formIcon(doc, icon(name));
  }

  /** DesignIcon: the element of the design icon name (designIcon(name)), the icons that the components draw. */
  function DesignIcon(name) {
    return formIcon(doc, designIcon(name));
  }

  return Object.freeze({
    Surface, Section, setFolded, Row, Choice, Caption, Value, Button, IconButton, Link, OverlayToggle, Toggle, Segmented, Select, Text, Badge, Chip, Toast, KeyLine, Path, Icon, DesignIcon,
  });
}
