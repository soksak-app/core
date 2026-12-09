// The TypeScript declarations of the custom elements of the plugin binding (ui-elements.js, docs/spec/host-parity.md#targets-of-the-generator):
// scripts/generate-components.mjs writes the properties, the events and the tag name of the element of each component from its spec.

/** The elements by element name: the function of the base class of a window to the class of each element. */
export declare const ELEMENTS: Map<string, (base: typeof HTMLElement) => CustomElementConstructor>;

/** Defines each element of elements in the window view whose name the window does not define yet. */
export declare function defineElements(view?: Window & typeof globalThis, elements?: typeof ELEMENTS): void;

// The generated blocks of the components follow, one for each component of controls and room.

// generated:begin controlsLink by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-link>: the link of a web address. */
export interface SokControlsLinkElement extends HTMLElement {
  name: string | null;
  text: string;
  url: string;
  addEventListener<K extends keyof SokControlsLinkEventMap>(type: K, listener: (this: SokControlsLinkElement, event: SokControlsLinkEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-link>: press, when the person presses it. */
export interface SokControlsLinkEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-link": SokControlsLinkElement;
  }
}
// generated:end controlsLink

// generated:begin controlsOverlayToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-overlay-toggle>: the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown. */
export interface SokControlsOverlayToggleElement extends HTMLElement {
  name: string | null;
  label: string;
  pressed: boolean;
  addEventListener<K extends keyof SokControlsOverlayToggleEventMap>(type: K, listener: (this: SokControlsOverlayToggleElement, event: SokControlsOverlayToggleEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-overlay-toggle>: press, when the person presses it. */
export interface SokControlsOverlayToggleEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-overlay-toggle": SokControlsOverlayToggleElement;
  }
}
// generated:end controlsOverlayToggle

// generated:begin controlsValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-value>: a read-only value of a row. */
export interface SokControlsValueElement extends HTMLElement {
  name: string | null;
  text: string;
  mono: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-value": SokControlsValueElement;
  }
}
// generated:end controlsValue

// generated:begin controlsSegmented by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-segmented>: the segments of a choice in one box of the field height. */
export interface SokControlsSegmentedElement extends HTMLElement {
  name: string | null;
  choice: string | null;
  label: string | null;
  options: { value: string | number; text: string; icon?: string }[];
  now: string | null;
  disabled: boolean;
  addEventListener<K extends keyof SokControlsSegmentedEventMap>(type: K, listener: (this: SokControlsSegmentedElement, event: SokControlsSegmentedEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-segmented>: choose, with the value of the radio that the person chooses, and part-error, with an error text. */
export interface SokControlsSegmentedEventMap extends HTMLElementEventMap {
  choose: CustomEvent<string | number>;
  "part-error": CustomEvent<string>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-segmented": SokControlsSegmentedElement;
  }
}
// generated:end controlsSegmented
// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-state-dot>: the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its session is open, none without an open session. */
export interface SokRoomStateDotElement extends HTMLElement {
  state: "work" | "wait" | "idle" | "none" | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-state-dot": SokRoomStateDotElement;
  }
}
// generated:end roomStateDot
// generated:begin roomBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-bubble>: a line of a member in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the start. */
export interface SokRoomBubbleElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-bubble": SokRoomBubbleElement;
  }
}
// generated:end roomBubble

// generated:begin roomOwnerBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-owner-bubble>: a line of the owner in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of the lines wide, at the end. */
export interface SokRoomOwnerBubbleElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-owner-bubble": SokRoomOwnerBubbleElement;
  }
}
// generated:end roomOwnerBubble

// generated:begin roomMention by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-mention>: an @name inside a bubble body, in the rail color, and in the text color of the owner bubble that holds it. */
export interface SokRoomMentionElement extends HTMLElement {
  text: string;
  owner: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-mention": SokRoomMentionElement;
  }
}
// generated:end roomMention

// generated:begin roomHead by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-head>: the head band of the room view: the group name, the summary Badges, then resume and stop at the end; below the room head width it stacks them. */
export interface SokRoomHeadElement extends HTMLElement {
  name: string | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-head": SokRoomHeadElement;
  }
}
// generated:end roomHead

// generated:begin roomUnseenPill by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-unseen-pill>: the row of the pill over the bottom of the lines that counts the lines unseen while the person reads above. */
export interface SokRoomUnseenPillElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-unseen-pill": SokRoomUnseenPillElement;
  }
}
// generated:end roomUnseenPill

// generated:begin roomComposer by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block
/** <sok-room-composer>: the multi-line input of the room composer, which lists the names to mention above itself while the person types @. */
export interface SokRoomComposerElement extends HTMLElement {
  name: string | null;
  value: string;
  hint: string;
  people: { value: string | number; text: string; icon?: string }[];
  person: string | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-room-composer": SokRoomComposerElement;
  }
}
// generated:end roomComposer
