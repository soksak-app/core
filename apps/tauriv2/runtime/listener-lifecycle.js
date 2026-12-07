/** Registers native listeners and releases every registration when this page unloads. */
export function createLifecycleListener(register, root = globalThis.window) {
  const active = new Set();
  let unloaded = false;
  const dispose = (entry, off) => {
    if (entry.disposed) return;
    entry.disposed = true;
    active.delete(entry);
    if (typeof off === "function") off();
  };
  const unload = () => {
    if (unloaded) return;
    unloaded = true;
    for (const entry of active) dispose(entry, entry.off);
  };
  for (const event of ["pagehide", "beforeunload", "unload"]) {
    // default: The contract test may not provide a DOM root, and then there is no native listener to register.
    root?.addEventListener?.(event, unload, { once: true });
  }
  return (event, listener) => {
    if (unloaded) return Promise.reject(new Error("cannot register a native listener after page unload"));
    const entry = { disposed: false, off: null };
    active.add(entry);
    return Promise.resolve(register(event, listener)).then((off) => {
      if (typeof off !== "function") throw new TypeError(`native listener ${event} did not return an unlisten function`);
      if (unloaded) {
        if (!entry.disposed) dispose(entry, off);
        else off();
        return () => {};
      }
      entry.off = off;
      return () => dispose(entry, off);
    }, (error) => {
      active.delete(entry);
      throw error;
    });
  };
}

/**
 * Shares one native listener of each event among the listeners of the page. The end of a listener removes it from the listeners of its
 * event and leaves the native listener in place: Tauri drops the callback of a native listener in the page at once and removes the
 * listener in the host only when the host answers the unlisten command, so an event that the host sends in between finds no callback
 * and Tauri writes `Couldn't find callback id` to the console. The close of a tab ends the listeners of its surface while the host
 * still sends the last events of the surface, such as the state of its document region (docs/spec/native-host.md#event-listeners).
 * The native listener ends with the page, through the registration that `register` gives (createLifecycleListener).
 */
export function createSharedListener(register) {
  const events = new Map();
  return (event, listener) => {
    let shared = events.get(event);
    if (!shared) {
      const listeners = new Set();
      shared = { listeners, ready: null };
      shared.ready = Promise.resolve(register(event, (value) => {
        for (const entry of [...listeners]) {
          // A listener that ended while an earlier listener of the same event ran receives nothing more.
          if (!listeners.has(entry)) continue;
          try {
            entry.listener(value);
          } catch (error) {
            // Each listener had a native listener of its own, whose failure did not stop the other listeners of the event; the failure
            // is dispatched as an error event of the page, out of the loop.
            reportListenerError(error);
          }
        }
      })).catch((error) => {
        // A failed registration is tried again by the next listener of the event.
        if (events.get(event) === shared) events.delete(event);
        throw error;
      });
      events.set(event, shared);
    }
    const entry = { listener };
    const { listeners } = shared;
    listeners.add(entry);
    return shared.ready.then(() => () => { listeners.delete(entry); }, (error) => {
      listeners.delete(entry);
      throw error;
    });
  };
}

/** Gives the failure of a listener to the error event of the page, as an uncaught error of its own native listener would be. */
function reportListenerError(error) {
  if (typeof globalThis.reportError === "function") globalThis.reportError(error);
  // default: a page without reportError still receives the failure as an uncaught error.
  else queueMicrotask(() => { throw error; });
}
