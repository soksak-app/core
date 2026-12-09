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
import * as shapes from "./ui-shapes.js";
import { UI_STYLE } from "./ui-style.js";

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
          const style = this.ownerDocument.createElement("style");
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
          el.addEventListener("click", () => this.dispatchEvent(new view.CustomEvent("choose", { bubbles: true, composed: true, detail: value })));
        }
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
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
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
  get options() { return JSON.parse(this.getAttribute("options") ?? "[]"); }
  set options(value) { this.setAttribute("options", JSON.stringify(value)); }
  get now() { return this.getAttribute("now"); }
  set now(value) { if (value === null) this.removeAttribute("now"); else this.setAttribute("now", value); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(value) { this.toggleAttribute("disabled", Boolean(value)); }
  draw(doc) {
    const { box, segments } = shapes.formSegmented(doc, { label: this.label, disabled: this.disabled, options: this.options, now: this.now ?? undefined, report: (text) => this.reportError(text) });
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
// generated:begin roomBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-bubble>: a line of a member in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the start. */
ELEMENTS.set("sok-room-bubble", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = room.roomBubbleElement(doc.createElement("div"));
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end roomBubble

// generated:begin roomOwnerBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-owner-bubble>: a line of the owner in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the end. */
ELEMENTS.set("sok-room-owner-bubble", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = room.roomOwnerBubbleElement(doc.createElement("div"));
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end roomOwnerBubble

// generated:begin roomMention by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-mention>: an @name inside a bubble body, in the rail color, and in the text color of the owner bubble that holds it. */
ELEMENTS.set("sok-room-mention", (Base) => class extends Base {
  static observedAttributes = ["text", "owner"];
  static required = [];
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  get owner() { return this.hasAttribute("owner"); }
  set owner(value) { this.toggleAttribute("owner", Boolean(value)); }
  draw(doc) {
    return room.roomMentionElement(doc, { text: this.text, owner: this.owner });
  }
});
// generated:end roomMention

// generated:begin roomHead by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-head>: the head band of the room view: the group name, the summary Badges, then resume and stop at the end; below the room head width it stacks them. */
ELEMENTS.set("sok-room-head", (Base) => class extends Base {
  static observedAttributes = ["name"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  draw(doc) {
    const root = room.roomHeadElement(doc.createElement("div"));
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end roomHead

// generated:begin roomUnseenPill by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-unseen-pill>: the row of the pill over the bottom of the lines that counts the lines unseen while the person reads above. */
ELEMENTS.set("sok-room-unseen-pill", (Base) => class extends Base {
  static observedAttributes = [];
  static required = [];
  draw(doc) {
    const root = room.roomUnseenPillElement(doc.createElement("div"));
    root.append(doc.createElement("slot"));
    return root;
  }
});
// generated:end roomUnseenPill

// generated:begin roomComposer by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-composer>: the multi-line input of the room composer, which lists the names to mention above itself while the person types @. */
ELEMENTS.set("sok-room-composer", (Base) => class extends Base {
  static observedAttributes = ["name", "value", "hint", "people", "person"];
  static required = ["name", "person"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  get value() { return this.getAttribute("value") ?? ""; }
  set value(value) { this.setAttribute("value", value); }
  get hint() { return this.getAttribute("hint") ?? ""; }
  set hint(value) { this.setAttribute("hint", value); }
  get people() { return JSON.parse(this.getAttribute("people") ?? "[]"); }
  set people(value) { this.setAttribute("people", JSON.stringify(value)); }
  get person() { return this.getAttribute("person"); }
  set person(value) { if (value === null) this.removeAttribute("person"); else this.setAttribute("person", value); }
  draw(doc) {
    return room.roomComposerElement(doc, { name: this.name, value: this.value, hint: this.hint, person: this.person });
  }
});
// generated:end roomComposer

/** Defines each element of elements in the window view whose name the window does not define yet. */
export function defineElements(view = globalThis.window, elements = ELEMENTS) {
  const base = baseElement(view);
  for (const [name, element] of elements) if (view.customElements.get(name) === undefined) view.customElements.define(name, element(base));
}

// A view that imports the module uses the elements by their names.
if (globalThis.window?.customElements !== undefined) defineElements(globalThis.window);
