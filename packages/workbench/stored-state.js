// The stored state of a surface in the tab state store: the tab state of a tab, a section or a modal that declares unload, and the
// overlay state of a tab overlay that declares state (docs/spec/plugins.md#memory-saver, docs/spec/plugins.md#overlay-state).

/**
 * The read and write of the entry id of the tab state store `store` ({entry, write}) under the declaration {format, maxBytes}; owner
 * names the surface in the errors. A write after the surface was disposed is refused and reported once.
 */
export function storedState(store, id, owner, { format, maxBytes }, isDisposed) {
  let refused = false;
  return {
    // read({entry}) answers the stored entry {format, declared, value} of a format up to the declared one with entry true, and the value
    // of the declared format without it (docs/spec/plugins.md#older-stored-formats).
    // default: a read without options asks for the value of the declared format.
    read({ entry = false } = {}) {
      // default: a surface without an entry or without a state reads null (docs/spec/plugins.md#memory-saver).
      const stored = store.entry(id)?.state ?? null;
      if (stored === null) return null;
      if (entry && stored.format <= format) return { format: stored.format, declared: format, value: stored.value };
      if (stored.format !== format) throw new Error(`${owner} state format ${JSON.stringify(stored.format)} is not ${format}`);
      return stored.value;
    },
    write(value) {
      if (isDisposed()) {
        if (!refused) {
          refused = true;
          dispatchEvent(new ErrorEvent("error", { message: `${owner} state write refused: disposed` }));
        }
        return;
      }
      let text;
      try {
        text = JSON.stringify(value);
      } catch (error) {
        throw new TypeError(`${owner} state is not JSON: ${error.message}`);
      }
      if (text === undefined) throw new TypeError(`${owner} state is not JSON: ${typeof value}`);
      const bytes = new TextEncoder().encode(text).length;
      if (bytes > maxBytes) throw new RangeError(`${owner} state of ${bytes} bytes exceeds ${maxBytes}`);
      store.write(id, { format, value: JSON.parse(text) });
    },
  };
}

