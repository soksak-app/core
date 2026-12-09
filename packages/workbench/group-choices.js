// The subscriptions of the views of owner tabs to the event group-choice, which a press of a segment of the header of a group that the tab
// owns sends (docs/spec/groups.md#owned-groups). The plane sends the event and the view calls of a surface subscribe to it through
// runtime.native.on, so both reach this module.

/* The listeners of the event group-choice by surface. */
const listeners = new Map();

/**
 * Subscribes listener to the event group-choice {group, choice} of the view of the tab surface; returns the function that ends the
 * subscription.
 */
export function onGroupChoice(surface, listener) {
  // default: a surface without a listener holds none yet.
  const held = listeners.get(surface) ?? new Set();
  held.add(listener);
  listeners.set(surface, held);
  return () => {
    held.delete(listener);
    if (held.size === 0 && listeners.get(surface) === held) listeners.delete(surface);
  };
}

/** Sends the event group-choice with data to each listener of the view of the tab surface; a view that did not subscribe receives nothing. */
export function sendGroupChoice(surface, data) {
  // default: a surface without a listener receives nothing.
  for (const listener of [...(listeners.get(surface) ?? [])]) listener(data);
}
