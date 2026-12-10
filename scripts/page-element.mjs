// The element of a selector (F1987-27.104): a document of jsdom in which the selector matches its subject.

/** A document of jsdom with its html, head and body, not yet built. */
export function newDocument() {
  throw new Error("newDocument is not implemented");
}

/** The element of a selector, not yet built. */
export function elementOf() {
  throw new Error("elementOf is not implemented");
}

/** The elements of selectors, not yet built. */
export function elementsOf() {
  throw new Error("elementsOf is not implemented");
}
