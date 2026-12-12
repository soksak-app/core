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

// generated:begin controlsSelect by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-select>: the select of a choice: the chosen choice and a chevron in one box of the field height, and the list of the choices under it. */
export interface SokControlsSelectElement extends HTMLElement {
  name: string | null;
  option: string | null;
  current: string | null;
  label: string | null;
  options: { value: string | number; text: string; hint?: string }[];
  now: string | null;
  disabled: boolean;
  addEventListener<K extends keyof SokControlsSelectEventMap>(type: K, listener: (this: SokControlsSelectElement, event: SokControlsSelectEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-select>: choose, with the value of the option that the person chooses, and part-error, with an error text. */
export interface SokControlsSelectEventMap extends HTMLElementEventMap {
  choose: CustomEvent<string | number>;
  "part-error": CustomEvent<string>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-select": SokControlsSelectElement;
  }
}
// generated:end controlsSelect

// generated:begin controlsSectionTitle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-section-title>: the title of a Section of the component set above its box, a heading of level 3 on one line that ends in an ellipsis; a named title is the element of its name. */
export interface SokControlsSectionTitleElement extends HTMLElement {
  name: string | null;
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-section-title": SokControlsSectionTitleElement;
  }
}
// generated:end controlsSectionTitle

// generated:begin controlsSectionDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-section-description>: the description of a Section of the component set under its title, one paragraph that wraps within the reading width. */
export interface SokControlsSectionDescriptionElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-section-description": SokControlsSectionDescriptionElement;
  }
}
// generated:end controlsSectionDescription

// generated:begin controlsRowName by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-row-name>: the name line of a Row of the component set at the top of its label, one line of the row label of the design (.c-lab) that ends in an ellipsis. */
export interface SokControlsRowNameElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-row-name": SokControlsRowNameElement;
  }
}
// generated:end controlsRowName

// generated:begin controlsRowDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-row-description>: the description of a Row of the component set under its label, one paragraph of help text that wraps within the label column. */
export interface SokControlsRowDescriptionElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-row-description": SokControlsRowDescriptionElement;
  }
}
// generated:end controlsRowDescription
// generated:begin controlsBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-box>: the box of the rows of a Section of the component set, the card of the design (.c-card) in the rule line on the card fill, which its rows lay out by. */
export interface SokControlsBoxElement extends HTMLElement {
  label: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-box": SokControlsBoxElement;
  }
}
// generated:end controlsBox

// generated:begin toastUndo by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-toast-undo>: the undo toast of the foot of a settings tab: its text and its undo button. */
export interface SokToastUndoElement extends HTMLElement {
  name: string | null;
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-toast-undo": SokToastUndoElement;
  }
}
// generated:end toastUndo

// generated:begin toastUndoText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-toast-undo-text>: the text of the undo toast, on one line that ends in an ellipsis. */
export interface SokToastUndoTextElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-toast-undo-text": SokToastUndoTextElement;
  }
}
// generated:end toastUndoText

// generated:begin controlsCaption by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-caption>: one line of muted help text that wraps anywhere. */
export interface SokControlsCaptionElement extends HTMLElement {
  text: string;
  help: boolean;
  strong: boolean;
  regular: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-caption": SokControlsCaptionElement;
  }
}
// generated:end controlsCaption

// generated:begin controlsPath by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-path>: a file path in the small mono font in muted, which wraps anywhere or keeps its end on one line. */
export interface SokControlsPathElement extends HTMLElement {
  text: string;
  elide: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-path": SokControlsPathElement;
  }
}
// generated:end controlsPath

// generated:begin controlsTextInput by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-text-input>: the field of a text in one line or several lines. */
export interface SokControlsTextInputElement extends HTMLElement {
  name: string | null;
  now: string;
  secret: boolean;
  rows: number | null;
  placeholder: string | null;
  maxLength: number | null;
  mono: boolean;
  invalid: boolean;
  label: string | null;
  disabled: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-text-input": SokControlsTextInputElement;
  }
}
// generated:end controlsTextInput

// generated:begin controlsChip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-chip>: a value chip: its text in a small bordered box on bg4, which ends at its remove button when it is removable and is dashed, faded and struck through when its plugin is missing. */
export interface SokControlsChipElement extends HTMLElement {
  name: string | null;
  label: string;
  tip: string | null;
  missing: boolean;
  removable: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-chip": SokControlsChipElement;
  }
}
// generated:end controlsChip

// generated:begin controlsChipText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-chip-text>: the text of a value chip, on one line. */
export interface SokControlsChipTextElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-chip-text": SokControlsChipTextElement;
  }
}
// generated:end controlsChipText

// generated:begin controlsChipRemove by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-chip-remove>: the remove button at the end of a removable chip. */
export interface SokControlsChipRemoveElement extends HTMLElement {
  name: string | null;
  label: string;
  addEventListener<K extends keyof SokControlsChipRemoveEventMap>(type: K, listener: (this: SokControlsChipRemoveElement, event: SokControlsChipRemoveEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-chip-remove>: press, when the person presses it. */
export interface SokControlsChipRemoveEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-chip-remove": SokControlsChipRemoveElement;
  }
}
// generated:end controlsChipRemove
// generated:begin controlsKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-text>: the label after the key of a shortcut line, in the help size in muted. */
export interface SokControlsKeyTextElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-key-text": SokControlsKeyTextElement;
  }
}
// generated:end controlsKeyText
// generated:begin controlsKeyItem by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-item>: one key of a shortcut line: the key box and its label, in a row. */
export interface SokControlsKeyItemElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-key-item": SokControlsKeyItemElement;
  }
}
// generated:end controlsKeyItem
// generated:begin controlsKeyLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-line>: a wrapping line of key items, each key box followed by its label, then the controls. */
export interface SokControlsKeyLineElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-key-line": SokControlsKeyLineElement;
  }
}
// generated:end controlsKeyLine
// generated:begin controlsChoiceText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-choice-text>: the text of a choice, in the row label weight, which wraps between words and inside a long word. */
export interface SokControlsChoiceTextElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-choice-text": SokControlsChoiceTextElement;
  }
}
// generated:end controlsChoiceText
// generated:begin controlsChoiceBody by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-choice-body>: the body of a choice: its text and the help caption under it, in a column that takes the rest of the row. */
export interface SokControlsChoiceBodyElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-choice-body": SokControlsChoiceBodyElement;
  }
}
// generated:end controlsChoiceBody
// generated:begin controlsChoiceRow by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-choice-row>: one choice of a list in a box: its body with the text and an optional help caption, and the small Button at the end, primary for the current choice. */
export interface SokControlsChoiceRowElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-choice-row": SokControlsChoiceRowElement;
  }
}
// generated:end controlsChoiceRow
// generated:begin controlsFolder by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-folder>: the folder control: the folder path, which wraps, and the small Browse button after it. */
export interface SokControlsFolderElement extends HTMLElement {
  label: string | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-folder": SokControlsFolderElement;
  }
}
// generated:end controlsFolder

// generated:begin controlsBadge by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-badge>: Status pill: text with an optional icon before it, in a tone color on that tone at its mix; tones ok, acc, warn, err, neutral; smaller inside a chip. */
export interface SokControlsBadgeElement extends HTMLElement {
  name: string | null;
  text: string;
  tone: "ok" | "acc" | "warn" | "err" | "neutral" | null;
  tip: string | null;
  chip: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-badge": SokControlsBadgeElement;
  }
}
// generated:end controlsBadge

// generated:begin controlsAppliedMark by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-applied-mark>: the applied mark of a project override in the common scope, the warn badge '<project>: <value>' whose press opens the project scope. */
export interface SokControlsAppliedMarkElement extends HTMLElement {
  name: string | null;
  label: string;
  addEventListener<K extends keyof SokControlsAppliedMarkEventMap>(type: K, listener: (this: SokControlsAppliedMarkElement, event: SokControlsAppliedMarkEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-applied-mark>: press, when the person presses it. */
export interface SokControlsAppliedMarkEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-applied-mark": SokControlsAppliedMarkElement;
  }
}
// generated:end controlsAppliedMark
// generated:begin controlsKeyBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-key-box>: the key of a shortcut line: its text in the mono font in a small edged box, in fg2. */
export interface SokControlsKeyBoxElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-key-box": SokControlsKeyBoxElement;
  }
}
// generated:end controlsKeyBox

// generated:begin controlsNumber by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-number>: the box of a number stepper: − [number unit] + in one field-high frame. */
export interface SokControlsNumberElement extends HTMLElement {
  name: string | null;
  disabled: boolean;
  label: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-number": SokControlsNumberElement;
  }
}
// generated:end controlsNumber

// generated:begin controlsStepButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-button>: the − or + button of a number stepper, disabled at its bound. */
export interface SokControlsStepButtonElement extends HTMLElement {
  name: string | null;
  label: string;
  disabled: boolean;
  addEventListener<K extends keyof SokControlsStepButtonEventMap>(type: K, listener: (this: SokControlsStepButtonElement, event: SokControlsStepButtonEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-step-button>: press, when the person presses it. */
export interface SokControlsStepButtonEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-step-button": SokControlsStepButtonElement;
  }
}
// generated:end controlsStepButton

// generated:begin controlsStepRule by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-rule>: the rule line before the number of a stepper. */
export interface SokControlsStepRuleElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-step-rule": SokControlsStepRuleElement;
  }
}
// generated:end controlsStepRule

// generated:begin controlsStepValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-value>: the number of a stepper, bare in its box, at the end of its line. */
export interface SokControlsStepValueElement extends HTMLElement {
  name: string | null;
  value: string;
  label: string | null;
  disabled: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-step-value": SokControlsStepValueElement;
  }
}
// generated:end controlsStepValue

// generated:begin controlsStepUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-unit>: the unit of a stepper with the rule line after it. */
export interface SokControlsStepUnitElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-step-unit": SokControlsStepUnitElement;
  }
}
// generated:end controlsStepUnit

// generated:begin controlsStepUnitText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-step-unit-text>: the text of the unit of a stepper. */
export interface SokControlsStepUnitTextElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-step-unit-text": SokControlsStepUnitTextElement;
  }
}
// generated:end controlsStepUnitText

// generated:begin controlsSliderValueBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-value-box>: the box of the value of a slider: the number and its unit in one field-high frame of the design width. */
export interface SokControlsSliderValueBoxElement extends HTMLElement {
  name: string | null;
  disabled: boolean;
  label: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-slider-value-box": SokControlsSliderValueBoxElement;
  }
}
// generated:end controlsSliderValueBox

// generated:begin controlsSliderValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-value>: the number of a slider, bare in its box, at the end of its line. */
export interface SokControlsSliderValueElement extends HTMLElement {
  name: string | null;
  value: string;
  label: string | null;
  disabled: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-slider-value": SokControlsSliderValueElement;
  }
}
// generated:end controlsSliderValue

// generated:begin controlsSliderUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-unit>: the unit of a slider after its number. */
export interface SokControlsSliderUnitElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-slider-unit": SokControlsSliderUnitElement;
  }
}
// generated:end controlsSliderUnit

// generated:begin controlsSearchBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-box>: the box of a search field: the search icon, the field and the key hint in one field-high frame. */
export interface SokControlsSearchBoxElement extends HTMLElement {
  name: string | null;
  label: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-search-box": SokControlsSearchBoxElement;
  }
}
// generated:end controlsSearchBox

// generated:begin controlsSearchIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-icon>: the search icon at the start of a search box. */
export interface SokControlsSearchIconElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-search-icon": SokControlsSearchIconElement;
  }
}
// generated:end controlsSearchIcon

// generated:begin controlsIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-icon>: the bare icon a view of the component kit draws, the svg of its markup. */
export interface SokControlsIconElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-icon": SokControlsIconElement;
  }
}
// generated:end controlsIcon

// generated:begin controlsSearchField by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-field>: the text of a search, bare in its box between the icon and the key hint. */
export interface SokControlsSearchFieldElement extends HTMLElement {
  name: string | null;
  now: string;
  placeholder: string | null;
  label: string | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-search-field": SokControlsSearchFieldElement;
  }
}
// generated:end controlsSearchField

// generated:begin controlsSearchKey by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-key>: the key hint at the end of a search box: the key text in an edged box. */
export interface SokControlsSearchKeyElement extends HTMLElement {
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-search-key": SokControlsSearchKeyElement;
  }
}
// generated:end controlsSearchKey

// generated:begin controlsSearchKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-search-key-text>: the key text of the hint of a search box. */
export interface SokControlsSearchKeyTextElement extends HTMLElement {
  text: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-search-key-text": SokControlsSearchKeyTextElement;
  }
}
// generated:end controlsSearchKeyText

// generated:begin controlsButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-button>: the button of the component set: a label with an optional icon before it, the variants secondary, primary, ghost and danger, the sizes md and sm, an icon-only square and disabled. */
export interface SokControlsButtonElement extends HTMLElement {
  name: string | null;
  label: string;
  tip: string | null;
  variant: "secondary" | "primary" | "ghost" | "danger";
  size: "md" | "sm";
  iconOnly: boolean;
  disabled: boolean;
  selected: boolean;
  addEventListener<K extends keyof SokControlsButtonEventMap>(type: K, listener: (this: SokControlsButtonElement, event: SokControlsButtonEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-controls-button>: press, when the person presses it. */
export interface SokControlsButtonEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-button": SokControlsButtonElement;
  }
}
// generated:end controlsButton
// generated:begin controlsToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-toggle>: the switch of a setting: a track of the toggle width and height in edge, and a knob at the start, in the rail track and at the end while checked. */
export interface SokControlsToggleElement extends HTMLElement {
  name: string | null;
  label: string;
  now: string | null;
  disabled: string | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-toggle": SokControlsToggleElement;
  }
}
// generated:end controlsToggle

// generated:begin controlsTextBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-text-box>: Text: the field and its error line under it, in one column of the width of the field. */
export interface SokControlsTextBoxElement extends HTMLElement {
  name: string | null;
  label: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-text-box": SokControlsTextBoxElement;
  }
}
// generated:end controlsTextBox

// generated:begin controlsHelpLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-help-line>: the help line under a control: its warn icon and its message at the error or the warn color, hidden while no message is shown. */
export interface SokControlsHelpLineElement extends HTMLElement {
  name: string | null;
  shown: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-help-line": SokControlsHelpLineElement;
  }
}
// generated:end controlsHelpLine

// generated:begin controlsHelpIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-help-icon>: the warn icon at the start of a help line. */
export interface SokControlsHelpIconElement extends HTMLElement {
  tone: "warn" | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-help-icon": SokControlsHelpIconElement;
  }
}
// generated:end controlsHelpIcon

// generated:begin controlsHelpText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-help-text>: the message of a help line, in the error or the warn color. */
export interface SokControlsHelpTextElement extends HTMLElement {
  text: string;
  warn: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-help-text": SokControlsHelpTextElement;
  }
}
// generated:end controlsHelpText

// generated:begin controlsSlider by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider>: Slider: the range filled in rail up to the value with a round thumb, followed by the value box. */
export interface SokControlsSliderElement extends HTMLElement {
  label: string;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-slider": SokControlsSliderElement;
  }
}
// generated:end controlsSlider

// generated:begin controlsSliderRange by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-slider-range>: the range of a Slider: a track in edge filled in rail up to the value, with a round thumb. */
export interface SokControlsSliderRangeElement extends HTMLElement {
  name: string | null;
  value: number;
  min: number;
  max: number;
  step: number;
  label: string;
  disabled: boolean;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-slider-range": SokControlsSliderRangeElement;
  }
}
// generated:end controlsSliderRange

// generated:begin controlsActivityDot by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block
/** <sok-controls-activity-dot>: the activity dot of a layer tab chip. */
export interface SokControlsActivityDotElement extends HTMLElement {
  activity: "attention" | "running" | "failed" | "idle" | null;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-controls-activity-dot": SokControlsActivityDotElement;
  }
}
// generated:end controlsActivityDot
