// The custom elements of the plugin binding (docs/spec/host-parity.md#targets-of-the-generator): an element sok-<name> for each component
// of the families that a plugin draws (controls and room), so a view of plain JavaScript, React, Vue, Svelte or another framework draws a
// component with the element that every framework uses. scripts/generate-components.mjs writes the block of each component from its spec;
// the rest of this file is the runtime that the blocks share.
//
// Each element draws its part with the page factory of its component (ui-shapes.js, ui-room.js) in an open shadow root, so the plugin
// draws the shape, the role and the state of the page, and the binder of a view finds its element name through the open shadow roots of
// the document. Every element of a window adopts the one stylesheet of the kit, so the CSS of a plugin does not change the shape of a
// component; the theme tokens, the CSS custom properties of the view, pass the shadow boundary and set its colors and metrics.
import * as room from "./ui-room.js";
import { ROOM_STYLE } from "./ui-room-style.js";
import { kitSheetElement } from "./ui-frames.js";
import { DESIGN_ICONS, ICON_STROKES } from "./ui-icons.js";
import * as shapes from "./ui-shapes.js";
import { SELECT_METRICS, UI_STYLE } from "./ui-style.js";

/** The elements by element name: each generated block adds the function of the base class of a window to the class of its element. */
export const ELEMENTS = new Map();

const STYLE = `${UI_STYLE}\n${ROOM_STYLE}`;
// The one stylesheet of the kit of each window, which every element of the window adopts.
const sheets = new WeakMap();
// The base class of the elements of each window.
const bases = new WeakMap();

/** The stylesheet of the kit of a window, built once. */
function kitSheet(view) {
  if (!sheets.has(view)) {
    const sheet = new view.CSSStyleSheet();
    sheet.replaceSync(STYLE);
    sheets.set(view, sheet);
  }
  return sheets.get(view);
}

/**
 * The base class of the elements of a window. An element draws its part when it is connected and again when an observed attribute
 * changes, and draws nothing while an attribute of static required is missing. A shadow root without adoptedStyleSheets holds the rules
 * of the kit in a style element.
 */
function baseElement(view) {
  if (!bases.has(view)) {
    bases.set(view, class extends view.HTMLElement {
      static required = [];
      #styles = [];

      constructor() {
        super();
        const shadow = this.attachShadow({ mode: "open" });
        if (Array.isArray(shadow.adoptedStyleSheets) && typeof view.CSSStyleSheet?.prototype?.replaceSync === "function") {
          shadow.adoptedStyleSheets = [kitSheet(view)];
        } else {
          const style = kitSheetElement(this.ownerDocument);
          style.textContent = STYLE;
          this.#styles = [style];
        }
      }

      connectedCallback() {
        this.render();
      }

      attributeChangedCallback() {
        if (this.isConnected) this.render();
      }

      /** Draws the part of the element in its shadow root. */
      render() {
        const shown = this.constructor.required.every((name) => this.hasAttribute(name));
        this.shadowRoot.replaceChildren(...this.#styles, ...(shown ? [this.draw(this.ownerDocument)] : []));
      }

      /** Makes a press of the drawn element the event press of the element, which leaves the shadow root, and returns el. */
      pressOn(el) {
        // The press of a link is the press of the element too, so its anchor does not navigate the document: the plugin opens the
        // address with core.url.open.
        el.addEventListener("click", (event) => {
          event.preventDefault();
          this.dispatchEvent(new view.CustomEvent("press", { bubbles: true, composed: true, detail: null }));
        });
        return el;
      }

      /** Makes the press of each radio of segments the event choose of the element with the value of the radio as its detail. */
      chooseOn(segments) {
        for (const { value, el } of segments) {
          el.addEventListener("click", () => this.chooseValue(value));
        }
      }

      /** Sends the event choose of the element with value, the value of the choice that the person chose, as its detail. */
      chooseValue(value) {
        this.dispatchEvent(new view.CustomEvent("choose", { bubbles: true, composed: true, detail: value }));
      }

      /**
       * The value of the choice of options whose value reads as now, the string of an attribute, so a choice of a number value is the
       * chosen one; now itself when no choice holds it, which the part reports, and undefined for an absent now.
       */
      chosenValue(options, now) {
        if (now === null) return undefined;
        const choice = Array.isArray(options) ? options.find((each) => String(each.value) === now) : undefined;
        return choice === undefined ? now : choice.value;
      }

      /**
       * The markup of the declared design icon name at the named stroke stroke, as designIcon of the kit draws it; an undeclared icon or
       * stroke is reported as the event part-error and draws no icon.
       */
      iconOf(name, stroke) {
        if (!Object.hasOwn(DESIGN_ICONS, name)) {
          this.reportError(`the design icon ${name} is not declared`);
          return "";
        }
        if (!Object.hasOwn(ICON_STROKES, stroke)) {
          this.reportError(`the icon stroke ${stroke} is not declared`);
          return "";
        }
        const { svg, box, shape } = DESIGN_ICONS[name];
        return shapes.designIconMarkup(svg, box, shape, ICON_STROKES[stroke]);
      }

      /** The number of the chrome metric name that a part reads; an undeclared metric is reported as the event part-error and is 0. */
      metricOf(name) {
        if (!Object.hasOwn(SELECT_METRICS, name)) {
          this.reportError(`the chrome metric ${name} is not declared`);
          return 0;
        }
        return SELECT_METRICS[name];
      }

      /**
       * Reports the error text of the part as the event part-error of the element with the text as its detail, the error path of a view
       * that draws the element (docs/spec/host-parity.md).
       */
      reportError(text) {
        this.dispatchEvent(new view.CustomEvent("part-error", { bubbles: true, composed: true, detail: text }));
      }
    });
  }
  return bases.get(view);
}

// The generated blocks of the components follow, one for each component of controls and room.

// generated:begin controlsLink by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-link>: the link of a web address. */
ELEMENTS.set("sok-controls-link", (Base) => class extends Base {
  static observedAttributes = ["name", "text", "url"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  // default: an element without its url attribute takes the declared default of the parameter.
  get url() { return this.getAttribute("url") ?? ""; }
  set url(value) { this.setAttribute("url", value); }
  draw(doc) {
    const el = shapes.formLink(doc, { text: this.text, url: this.url });
    if (this.name !== null) el.dataset.expose = this.name;
    return this.pressOn(el);
  }
});
// generated:end controlsLink

// generated:begin controlsOverlayToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-overlay-toggle>: the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown. */
ELEMENTS.set("sok-controls-overlay-toggle", (Base) => class extends Base {
  static observedAttributes = ["name", "label", "pressed"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get pressed() { return this.hasAttribute("pressed"); }
  set pressed(value) { this.toggleAttribute("pressed", Boolean(value)); }
  draw(doc) {
    const el = shapes.formOverlayToggle(doc, { label: this.label, pressed: this.pressed });
    if (this.name !== null) el.dataset.expose = this.name;
    return this.pressOn(el);
  }
});
// generated:end controlsOverlayToggle

// generated:begin controlsValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-value>: a read-only value of a row. */
ELEMENTS.set("sok-controls-value", (Base) => class extends Base {
  static observedAttributes = ["name", "text", "mono"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  get mono() { return this.hasAttribute("mono"); }
  set mono(value) { this.toggleAttribute("mono", Boolean(value)); }
  draw(doc) {
    const el = shapes.formValue(doc, { text: this.text, mono: this.mono });
    if (this.name !== null) el.dataset.expose = this.name;
    return el;
  }
});
// generated:end controlsValue

// generated:begin controlsSegmented by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-segmented>: the segments of a choice in one box of the field height. */
ELEMENTS.set("sok-controls-segmented", (Base) => class extends Base {
  static observedAttributes = ["name", "choice", "label", "options", "now", "disabled"];
  static required = ["name", "choice"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get choice() { return this.getAttribute("choice"); }
  set choice(value) { if (value === null) this.removeAttribute("choice"); else this.setAttribute("choice", value); }
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  // default: an element without its options attribute has no options, the empty list.
  get options() { return JSON.parse(this.getAttribute("options") ?? "[]"); }
  set options(value) { this.setAttribute("options", JSON.stringify(value)); }
  get now() { return this.getAttribute("now"); }
  set now(value) { if (value === null) this.removeAttribute("now"); else this.setAttribute("now", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    const { box, segments } = shapes.formSegmented(doc, { label: this.label, disabled: this.disabled, options: this.options, now: this.chosenValue(this.options, this.now), report: (text) => this.reportError(text) });
    if (this.name !== null) box.dataset.expose = this.name;
    for (const { el } of segments) if (this.choice !== null) el.dataset.expose = this.choice;
    this.chooseOn(segments);
    return box;
  }
});
// generated:end controlsSegmented
// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-state-dot>: the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its session is open, none without an open session. */
ELEMENTS.set("sok-room-state-dot", (Base) => class extends Base {
  static observedAttributes = ["state"];
  static required = [];
  get state() { return this.getAttribute("state"); }
  set state(value) { if (value === null) this.removeAttribute("state"); else this.setAttribute("state", value); }
  draw(doc) {
    return room.roomStateDotElement(doc, { state: this.state });
  }
});
// generated:end roomStateDot

// generated:begin controlsSelect by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-select>: the select of a choice: the chosen choice and a chevron in one box of the field height, and the list of the choices under it. */
ELEMENTS.set("sok-controls-select", (Base) => class extends Base {
  static observedAttributes = ["name", "option", "current", "label", "options", "now", "disabled"];
  static required = ["name", "option", "current"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get option() { return this.getAttribute("option"); }
  set option(value) { if (value === null) this.removeAttribute("option"); else this.setAttribute("option", value); }
  get current() { return this.getAttribute("current"); }
  set current(value) { if (value === null) this.removeAttribute("current"); else this.setAttribute("current", value); }
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  // default: an element without its options attribute has no options, the empty list.
  get options() { return JSON.parse(this.getAttribute("options") ?? "[]"); }
  set options(value) { this.setAttribute("options", JSON.stringify(value)); }
  get now() { return this.getAttribute("now"); }
  set now(value) { if (value === null) this.removeAttribute("now"); else this.setAttribute("now", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    const { wrap, box, shown } = shapes.formSelect(doc, {
      label: this.label,
      disabled: this.disabled,
      options: this.options,
      now: this.chosenValue(this.options, this.now),
      report: (text) => this.reportError(text),
      chevron: this.iconOf("settings-down", "design"),
      check: this.iconOf("settings-check", "design"),
      gap: this.metricOf("set-pop-gap"),
      edge: this.metricOf("set-pop-edge"),
      choose: (value) => this.chooseValue(value),
      option: (each) => { if (this.option !== null) each.dataset.expose = this.option; },
    });
    if (this.name !== null) box.dataset.expose = this.name;
    if (this.current !== null) shown.dataset.expose = this.current;
    return wrap;
  }
});
// generated:end controlsSelect

// generated:begin controlsSectionTitle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-section-title>: the title of a Section of the component set above its box, a heading of level 3 on one line that ends in an ellipsis; a named title is the element of its name. */
ELEMENTS.set("sok-controls-section-title", (Base) => class extends Base {
  static observedAttributes = ["name", "text"];
  static required = [];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsSectionTitleElement(doc, { name: this.name, text: this.text });
  }
});
// generated:end controlsSectionTitle

// generated:begin controlsSectionDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-section-description>: the description of a Section of the component set under its title, one paragraph that wraps within the reading width. */
ELEMENTS.set("sok-controls-section-description", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsSectionDescriptionElement(doc, { text: this.text });
  }
});
// generated:end controlsSectionDescription

// generated:begin controlsRowName by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-row-name>: the name line of a Row of the component set at the top of its label, one line of the row label of the design (.c-lab) that ends in an ellipsis. */
ELEMENTS.set("sok-controls-row-name", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsRowNameElement(doc, { text: this.text });
  }
});
// generated:end controlsRowName

// generated:begin controlsRowDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-row-description>: the description of a Row of the component set under its label, one paragraph of help text that wraps within the label column. */
ELEMENTS.set("sok-controls-row-description", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsRowDescriptionElement(doc, { text: this.text });
  }
});
// generated:end controlsRowDescription
// generated:begin controlsBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-box>: the box of the rows of a Section of the component set, the card of the design (.c-card) in the rule line on the card fill, which its rows lay out by. */
ELEMENTS.set("sok-controls-box", (Base) => class extends Base {
  static observedAttributes = ["label"];
  static required = [];
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsBoxElement(doc, { label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsBox

// generated:begin toastUndo by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-toast-undo>: the undo toast of the foot of a settings tab: its text and its undo button. */
ELEMENTS.set("sok-toast-undo", (Base) => class extends Base {
  static observedAttributes = ["name", "text"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    const root = shapes.toastUndoElement(doc, { text: this.text });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end toastUndo

// generated:begin toastUndoText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-toast-undo-text>: the text of the undo toast, on one line that ends in an ellipsis. */
ELEMENTS.set("sok-toast-undo-text", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.toastUndoTextElement(doc, { text: this.text });
  }
});
// generated:end toastUndoText

// generated:begin controlsCaption by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-caption>: one line of muted help text that wraps anywhere. */
ELEMENTS.set("sok-controls-caption", (Base) => class extends Base {
  static observedAttributes = ["text", "help", "strong", "regular"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  get help() { return this.hasAttribute("help"); }
  set help(value) { this.toggleAttribute("help", Boolean(value)); }
  get strong() { return this.hasAttribute("strong"); }
  set strong(value) { this.toggleAttribute("strong", Boolean(value)); }
  get regular() { return this.hasAttribute("regular"); }
  set regular(value) { this.toggleAttribute("regular", Boolean(value)); }
  draw(doc) {
    const el = shapes.formCaption(doc, { text: this.text, help: this.help, strong: this.strong, regular: this.regular });
    return el;
  }
});
// generated:end controlsCaption

// generated:begin controlsPath by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-path>: a file path in the small mono font in muted, which wraps anywhere or keeps its end on one line. */
ELEMENTS.set("sok-controls-path", (Base) => class extends Base {
  static observedAttributes = ["text", "elide"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  get elide() { return this.hasAttribute("elide"); }
  set elide(value) { this.toggleAttribute("elide", Boolean(value)); }
  draw(doc) {
    const el = shapes.formPath(doc, { text: this.text, elide: this.elide });
    return el;
  }
});
// generated:end controlsPath

// generated:begin controlsTextInput by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-text-input>: the field of a text in one line or several lines. */
ELEMENTS.set("sok-controls-text-input", (Base) => class extends Base {
  static observedAttributes = ["name", "now", "secret", "rows", "placeholder", "max-length", "mono", "invalid", "label", "disabled"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its now attribute takes the declared default of the parameter.
  get now() { return this.getAttribute("now") ?? ""; }
  set now(value) { this.setAttribute("now", value); }
  get secret() { return this.hasAttribute("secret"); }
  set secret(value) { this.toggleAttribute("secret", Boolean(value)); }
  get rows() { const value = this.getAttribute("rows"); return value === null ? null : Number(value); }
  set rows(value) { if (value === null) this.removeAttribute("rows"); else this.setAttribute("rows", String(value)); }
  get placeholder() { return this.getAttribute("placeholder"); }
  set placeholder(value) { if (value === null) this.removeAttribute("placeholder"); else this.setAttribute("placeholder", value); }
  get maxLength() { const value = this.getAttribute("max-length"); return value === null ? null : Number(value); }
  set maxLength(value) { if (value === null) this.removeAttribute("max-length"); else this.setAttribute("max-length", String(value)); }
  get mono() { return this.hasAttribute("mono"); }
  set mono(value) { this.toggleAttribute("mono", Boolean(value)); }
  get invalid() { return this.hasAttribute("invalid"); }
  set invalid(value) { this.toggleAttribute("invalid", Boolean(value)); }
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    const el = shapes.formField(doc, { now: this.now, secret: this.secret, rows: this.rows, placeholder: this.placeholder, maxLength: this.maxLength, mono: this.mono, invalid: this.invalid, label: this.label, disabled: this.disabled });
    if (this.name !== null) el.dataset.expose = this.name;
    return el;
  }
});
// generated:end controlsTextInput

// generated:begin controlsChip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-chip>: a value chip: its text in a small bordered box on bg4, which ends at its remove button when it is removable and is dashed, faded and struck through when its plugin is missing. */
ELEMENTS.set("sok-controls-chip", (Base) => class extends Base {
  static observedAttributes = ["name", "label", "tip", "missing", "removable"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get tip() { return this.getAttribute("tip"); }
  set tip(value) { if (value === null) this.removeAttribute("tip"); else this.setAttribute("tip", value); }
  get missing() { return this.hasAttribute("missing"); }
  set missing(value) { this.toggleAttribute("missing", Boolean(value)); }
  get removable() { return this.hasAttribute("removable"); }
  set removable(value) { this.toggleAttribute("removable", Boolean(value)); }
  draw(doc) {
    const root = shapes.controlsChipElement(doc, { missing: this.missing, removable: this.removable, label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsChip

// generated:begin controlsChipText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-chip-text>: the text of a value chip, on one line. */
ELEMENTS.set("sok-controls-chip-text", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsChipTextElement(doc, { text: this.text });
  }
});
// generated:end controlsChipText

// generated:begin controlsChipRemove by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-chip-remove>: the remove button at the end of a removable chip. */
ELEMENTS.set("sok-controls-chip-remove", (Base) => class extends Base {
  static observedAttributes = ["name", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    return this.pressOn(shapes.controlsChipRemoveElement(doc, { name: this.name, item: this.item, label: this.label, icon: this.icon === null ? null : this.iconOf(this.icon, "design") }));
  }
});
// generated:end controlsChipRemove
// generated:begin controlsKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-text>: the label after the key of a shortcut line, in the help size in muted. */
ELEMENTS.set("sok-controls-key-text", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsKeyTextElement(doc, { text: this.text });
  }
});
// generated:end controlsKeyText
// generated:begin controlsKeyItem by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-item>: one key of a shortcut line: the key box and its label, in a row. */
ELEMENTS.set("sok-controls-key-item", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsKeyItemElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsKeyItem
// generated:begin controlsKeyLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-line>: a wrapping line of key items, each key box followed by its label, then the controls. */
ELEMENTS.set("sok-controls-key-line", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsKeyLineElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsKeyLine
// generated:begin controlsChoiceText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-choice-text>: the text of a choice, in the row label weight, which wraps between words and inside a long word. */
ELEMENTS.set("sok-controls-choice-text", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsChoiceTextElement(doc, { text: this.text });
  }
});
// generated:end controlsChoiceText
// generated:begin controlsChoiceBody by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-choice-body>: the body of a choice: its text and the help caption under it, in a column that takes the rest of the row. */
ELEMENTS.set("sok-controls-choice-body", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsChoiceBodyElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsChoiceBody
// generated:begin controlsChoiceRow by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-choice-row>: one choice of a list in a box: its body with the text and an optional help caption, and the small Button at the end, primary for the current choice. */
ELEMENTS.set("sok-controls-choice-row", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsChoiceRowElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsChoiceRow
// generated:begin controlsFolder by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-folder>: the folder control: the folder path, which wraps, and the small Browse button after it. */
ELEMENTS.set("sok-controls-folder", (Base) => class extends Base {
  static observedAttributes = ["label"];
  static required = [];
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsFolderElement(doc, { label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsFolder

// generated:begin controlsBadge by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-badge>: Status pill: text with an optional icon before it, in a tone color on that tone at its mix; tones ok, acc, warn, err, neutral; smaller inside a chip. */
ELEMENTS.set("sok-controls-badge", (Base) => class extends Base {
  static observedAttributes = ["name", "text", "tone", "tip", "chip"];
  static required = [];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  get tone() { return this.getAttribute("tone"); }
  set tone(value) { if (value === null) this.removeAttribute("tone"); else this.setAttribute("tone", value); }
  get tip() { return this.getAttribute("tip"); }
  set tip(value) { if (value === null) this.removeAttribute("tip"); else this.setAttribute("tip", value); }
  get chip() { return this.hasAttribute("chip"); }
  set chip(value) { this.toggleAttribute("chip", Boolean(value)); }
  draw(doc) {
    return shapes.controlsBadgeElement(doc, { name: this.name, text: this.text, icon: this.icon === null ? null : this.iconOf(this.icon, "design"), tone: this.tone, tip: this.tip, chip: this.chip });
  }
});
// generated:end controlsBadge

// generated:begin controlsAppliedMark by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-applied-mark>: the applied mark of a project override in the common scope, the warn badge '<project>: <value>' whose press opens the project scope. */
ELEMENTS.set("sok-controls-applied-mark", (Base) => class extends Base {
  static observedAttributes = ["name", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    return this.pressOn(shapes.controlsAppliedMarkElement(doc, { name: this.name, item: this.item, label: this.label }));
  }
});
// generated:end controlsAppliedMark
// generated:begin controlsKeyBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-box>: the key of a shortcut line: its text in the mono font in a small edged box, in fg2. */
ELEMENTS.set("sok-controls-key-box", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsKeyBoxElement(doc, { text: this.text });
  }
});
// generated:end controlsKeyBox

// generated:begin controlsNumber by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-number>: the box of a number stepper: − [number unit] + in one field-high frame. */
ELEMENTS.set("sok-controls-number", (Base) => class extends Base {
  static observedAttributes = ["name", "disabled", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsNumberElement(doc, { disabled: this.disabled, label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsNumber

// generated:begin controlsStepButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-button>: the − or + button of a number stepper, disabled at its bound. */
ELEMENTS.set("sok-controls-step-button", (Base) => class extends Base {
  static observedAttributes = ["name", "label", "disabled"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    return this.pressOn(shapes.controlsStepButtonElement(doc, { name: this.name, label: this.label, item: this.item, disabled: this.disabled }));
  }
});
// generated:end controlsStepButton

// generated:begin controlsStepRule by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-rule>: the rule line before the number of a stepper. */
ELEMENTS.set("sok-controls-step-rule", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsStepRuleElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsStepRule

// generated:begin controlsStepValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-value>: the number of a stepper, bare in its box, at the end of its line. */
ELEMENTS.set("sok-controls-step-value", (Base) => class extends Base {
  static observedAttributes = ["name", "value", "label", "disabled"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its value attribute takes the declared default of the parameter.
  get value() { return this.getAttribute("value") ?? ""; }
  set value(value) { this.setAttribute("value", value); }
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    return shapes.controlsStepValueElement(doc, { name: this.name, value: this.value, label: this.label, disabled: this.disabled });
  }
});
// generated:end controlsStepValue

// generated:begin controlsStepUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-unit>: the unit of a stepper with the rule line after it. */
ELEMENTS.set("sok-controls-step-unit", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsStepUnitElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsStepUnit

// generated:begin controlsStepUnitText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-unit-text>: the text of the unit of a stepper. */
ELEMENTS.set("sok-controls-step-unit-text", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsStepUnitTextElement(doc, { text: this.text });
  }
});
// generated:end controlsStepUnitText

// generated:begin controlsSliderValueBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-value-box>: the box of the value of a slider: the number and its unit in one field-high frame of the design width. */
ELEMENTS.set("sok-controls-slider-value-box", (Base) => class extends Base {
  static observedAttributes = ["name", "disabled", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsSliderValueBoxElement(doc, { disabled: this.disabled, label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsSliderValueBox

// generated:begin controlsSliderValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-value>: the number of a slider, bare in its box, at the end of its line. */
ELEMENTS.set("sok-controls-slider-value", (Base) => class extends Base {
  static observedAttributes = ["name", "value", "label", "disabled"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its value attribute takes the declared default of the parameter.
  get value() { return this.getAttribute("value") ?? ""; }
  set value(value) { this.setAttribute("value", value); }
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    return shapes.controlsSliderValueElement(doc, { name: this.name, value: this.value, label: this.label, disabled: this.disabled });
  }
});
// generated:end controlsSliderValue

// generated:begin controlsSliderUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-unit>: the unit of a slider after its number. */
ELEMENTS.set("sok-controls-slider-unit", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsSliderUnitElement(doc, { text: this.text });
  }
});
// generated:end controlsSliderUnit

// generated:begin controlsSearchBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-box>: the box of a search field: the search icon, the field and the key hint in one field-high frame. */
ELEMENTS.set("sok-controls-search-box", (Base) => class extends Base {
  static observedAttributes = ["name", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsSearchBoxElement(doc, { label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsSearchBox

// generated:begin controlsSearchIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-icon>: the search icon at the start of a search box. */
ELEMENTS.set("sok-controls-search-icon", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    return shapes.controlsSearchIconElement(doc, { icon: this.iconOf("search", "design") });
  }
});
// generated:end controlsSearchIcon

// generated:begin controlsIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-icon>: the bare icon a view of the component kit draws, the svg of its markup. */
ELEMENTS.set("sok-controls-icon", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    return shapes.controlsIconElement(doc, { icon: this.iconOf(this.icon, "icon") });
  }
});
// generated:end controlsIcon

// generated:begin controlsSearchField by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-field>: the text of a search, bare in its box between the icon and the key hint. */
ELEMENTS.set("sok-controls-search-field", (Base) => class extends Base {
  static observedAttributes = ["name", "now", "placeholder", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its now attribute takes the declared default of the parameter.
  get now() { return this.getAttribute("now") ?? ""; }
  set now(value) { this.setAttribute("now", value); }
  get placeholder() { return this.getAttribute("placeholder"); }
  set placeholder(value) { if (value === null) this.removeAttribute("placeholder"); else this.setAttribute("placeholder", value); }
  get label() { return this.getAttribute("label"); }
  set label(value) { if (value === null) this.removeAttribute("label"); else this.setAttribute("label", value); }
  draw(doc) {
    return shapes.controlsSearchFieldElement(doc, { name: this.name, now: this.now, placeholder: this.placeholder, label: this.label });
  }
});
// generated:end controlsSearchField

// generated:begin controlsSearchKey by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-key>: the key hint at the end of a search box: the key text in an edged box. */
ELEMENTS.set("sok-controls-search-key", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = shapes.controlsSearchKeyElement(doc);
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsSearchKey

// generated:begin controlsSearchKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-key-text>: the key text of the hint of a search box. */
ELEMENTS.set("sok-controls-search-key-text", (Base) => class extends Base {
  static observedAttributes = ["text"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    return shapes.controlsSearchKeyTextElement(doc, { text: this.text });
  }
});
// generated:end controlsSearchKeyText

/** Defines each element of elements in the window view whose name the window does not define yet. */
export function defineElements(view = globalThis.window, elements = ELEMENTS) {
  const base = baseElement(view);
  for (const [name, element] of elements) if (view.customElements.get(name) === undefined) view.customElements.define(name, element(base));
}

// A view that imports the module uses the elements by their names.
if (globalThis.window?.customElements !== undefined) defineElements(globalThis.window);

// generated:begin controlsButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-button>: the button of the component set: a label with an optional icon before it, the variants secondary, primary, ghost and danger, the sizes md and sm, an icon-only square and disabled. */
ELEMENTS.set("sok-controls-button", (Base) => class extends Base {
  static observedAttributes = ["name", "label", "tip", "variant", "size", "icon-only", "disabled", "selected"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get tip() { return this.getAttribute("tip"); }
  set tip(value) { if (value === null) this.removeAttribute("tip"); else this.setAttribute("tip", value); }
  // default: an element without its variant attribute takes the declared default of the parameter.
  get variant() { return this.getAttribute("variant") ?? "secondary"; }
  set variant(value) { this.setAttribute("variant", value); }
  // default: an element without its size attribute takes the declared default of the parameter.
  get size() { return this.getAttribute("size") ?? "md"; }
  set size(value) { this.setAttribute("size", value); }
  get iconOnly() { return this.hasAttribute("icon-only"); }
  set iconOnly(value) { this.toggleAttribute("icon-only", Boolean(value)); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  get selected() { return this.hasAttribute("selected"); }
  set selected(value) { this.toggleAttribute("selected", Boolean(value)); }
  draw(doc) {
    return this.pressOn(shapes.controlsButtonElement(doc, { name: this.name, label: this.label, item: this.item, tip: this.tip, icon: this.icon === null ? null : this.iconOf(this.icon, "design"), variant: this.variant, size: this.size, iconOnly: this.iconOnly, disabled: this.disabled, selected: this.selected }));
  }
});
// generated:end controlsButton
// generated:begin controlsToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-toggle>: the switch of a setting: a track of the toggle width and height in edge, and a knob at the start, in the rail track and at the end while checked. */
ELEMENTS.set("sok-controls-toggle", (Base) => class extends Base {
  static observedAttributes = ["name", "label", "now", "disabled"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get now() { return this.getAttribute("now"); }
  set now(value) { if (value === null) this.removeAttribute("now"); else this.setAttribute("now", value); }
  get disabled() { return this.getAttribute("disabled"); }
  set disabled(value) { if (value === null) this.removeAttribute("disabled"); else this.setAttribute("disabled", value); }
  draw(doc) {
    return shapes.controlsToggleElement(doc, { name: this.name, label: this.label });
  }
});
// generated:end controlsToggle

// generated:begin controlsTextBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-text-box>: Text: the field and its error line under it, in one column of the width of the field. */
ELEMENTS.set("sok-controls-text-box", (Base) => class extends Base {
  static observedAttributes = ["name", "label"];
  static required = [];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsTextBoxElement(doc, { label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsTextBox

// generated:begin controlsHelpLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-help-line>: the help line under a control: its warn icon and its message at the error or the warn color, hidden while no message is shown. */
ELEMENTS.set("sok-controls-help-line", (Base) => class extends Base {
  static observedAttributes = ["name", "shown"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get shown() { return this.hasAttribute("shown"); }
  set shown(value) { this.toggleAttribute("shown", Boolean(value)); }
  draw(doc) {
    const root = shapes.controlsHelpLineElement(doc, { shown: this.shown });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsHelpLine

// generated:begin controlsHelpIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-help-icon>: the warn icon at the start of a help line. */
ELEMENTS.set("sok-controls-help-icon", (Base) => class extends Base {
  static observedAttributes = ["tone"];
  static required = [];
  get tone() { return this.getAttribute("tone"); }
  set tone(value) { if (value === null) this.removeAttribute("tone"); else this.setAttribute("tone", value); }
  draw(doc) {
    return shapes.controlsHelpIconElement(doc, { icon: this.icon === null ? null : this.iconOf(this.icon, "design"), tone: this.tone });
  }
});
// generated:end controlsHelpIcon

// generated:begin controlsHelpText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-help-text>: the message of a help line, in the error or the warn color. */
ELEMENTS.set("sok-controls-help-text", (Base) => class extends Base {
  static observedAttributes = ["text", "warn"];
  static required = [];
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  get warn() { return this.hasAttribute("warn"); }
  set warn(value) { this.toggleAttribute("warn", Boolean(value)); }
  draw(doc) {
    return shapes.controlsHelpTextElement(doc, { text: this.text, warn: this.warn });
  }
});
// generated:end controlsHelpText

// generated:begin controlsSlider by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider>: Slider: the range filled in rail up to the value with a round thumb, followed by the value box. */
ELEMENTS.set("sok-controls-slider", (Base) => class extends Base {
  static observedAttributes = ["label"];
  static required = [];
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    const root = shapes.controlsSliderElement(doc, { label: this.label });
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end controlsSlider

// generated:begin controlsSliderRange by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-range>: the range of a Slider: a track in edge filled in rail up to the value, with a round thumb. */
ELEMENTS.set("sok-controls-slider-range", (Base) => class extends Base {
  static observedAttributes = ["name", "value", "min", "max", "step", "label", "disabled"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get value() { const value = this.getAttribute("value"); return value === null ? 0 : Number(value); }
  set value(value) { this.setAttribute("value", String(value)); }
  get min() { const value = this.getAttribute("min"); return value === null ? 0 : Number(value); }
  set min(value) { this.setAttribute("min", String(value)); }
  get max() { const value = this.getAttribute("max"); return value === null ? 0 : Number(value); }
  set max(value) { this.setAttribute("max", String(value)); }
  get step() { const value = this.getAttribute("step"); return value === null ? 1 : Number(value); }
  set step(value) { this.setAttribute("step", String(value)); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    return shapes.controlsSliderRangeElement(doc, { name: this.name, value: this.value, min: this.min, max: this.max, step: this.step, label: this.label, disabled: this.disabled });
  }
});
// generated:end controlsSliderRange

// generated:begin controlsActivityDot by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-activity-dot>: the activity dot of a layer tab chip. */
ELEMENTS.set("sok-controls-activity-dot", (Base) => class extends Base {
  static observedAttributes = ["activity"];
  static required = [];
  get activity() { return this.getAttribute("activity"); }
  set activity(value) { if (value === null) this.removeAttribute("activity"); else this.setAttribute("activity", value); }
  draw(doc) {
    return shapes.controlsActivityDotElement(doc, { activity: this.activity });
  }
});
// generated:end controlsActivityDot
