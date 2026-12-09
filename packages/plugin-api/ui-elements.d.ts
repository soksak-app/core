// The TypeScript declarations of the custom elements of the plugin binding (ui-elements.js, docs/spec/host-parity.md#targets-of-the-generator):
// scripts/generate-components.mjs writes the properties, the events and the tag name of the element of each component from its spec.

/** The elements by element name: the function of the base class of a window to the class of each element. */
export declare const ELEMENTS: Map<string, (base: typeof HTMLElement) => CustomElementConstructor>;

/** Defines each element of elements in the window view whose name the window does not define yet. */
export declare function defineElements(view?: Window & typeof globalThis, elements?: typeof ELEMENTS): void;

// The generated blocks of the components follow, one for each component of controls and room.
