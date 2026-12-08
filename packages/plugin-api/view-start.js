// The injected document-start script of a view page (docs/spec/plugin-processes.md, rule 4). The application injects this file's
// text into each view configuration before any page script runs. It has no import, so it runs as a plain script.
//
// The script posts the ready message with the document identifier of the page through the sok-view handler. It adds the
// window message listener, and it keeps each host message (a message event whose source is the window and that carries
// sok: 1) until a listener attaches. The one global is window.sokView, whose attach is the only way to read host messages.
// A message that fails a check is reported through the handler as an error and passed to no listener. A message past the
// queue limit is reported and dropped; the host ends the view process on that report. Each message is passed in its own call:
// one whose listener throws is reported, and the next message is still passed.
(() => {
  const QUEUE_LIMIT = 256;
  const MARKER = 1;
  // The plugin is the host of a soksak: origin, or the owner of an http://soksak.<owner>.localhost origin
  // (docs/spec/native-host.md#application-addresses).
  const plugin = window.location.protocol === "http:"
    // default: a page at an http host of another form names that host in its reports.
    ? /^soksak\.([^.]+)\.localhost$/.exec(window.location.host)?.[1] ?? window.location.host
    : window.location.host;
  const handler = window.webkit.messageHandlers["sok-view"];
  // Host messages waiting for the listener, in arrival order.
  const queue = [];
  let listener = null;

  const refuse = (reason) => {
    handler.postMessage({ event: "view.error", plugin, reason: `${reason} for ${plugin}` });
  };

  // Passes one message to the listener; a throw is reported through the handler and ends only this message. The reason is the
  // message of the thrown error, also of an error of another realm, which is no instance of the Error of this one.
  const pass = (next, message) => {
    try {
      next(message);
    } catch (error) {
      refuse(`message failed: ${typeof error?.message === "string" ? error.message : String(error)}`);
    }
  };

  const deliver = (message) => {
    if (listener) {
      pass(listener, message);
      return;
    }
    if (queue.length >= QUEUE_LIMIT) {
      refuse("queue full");
      return;
    }
    queue.push(message);
  };

  window.addEventListener("message", (event) => {
    if (event.source !== window) {
      refuse("message from another source");
      return;
    }
    const data = event.data;
    if (typeof data !== "object" || data === null || data.sok !== MARKER) {
      refuse("message without the sok marker");
      return;
    }
    deliver(data);
  });

  // A failure of the page before its first call is reported through the handler, the only channel before the page runs: a script that
  // fails to load (a module graph with an import that does not resolve), an uncaught error and an unhandled rejection. The host writes
  // each view.error to the application log (docs/spec/native-surfaces.md#view-surfaces). The capture listener also receives the error
  // events of the resources of the page, so each of them is reported with its element.
  const reportFailure = (reason) => handler.postMessage({ event: "view.error", plugin, reason });
  window.addEventListener("error", (event) => {
    if (event instanceof window.ErrorEvent) {
      reportFailure(`uncaught error: ${event.message}`);
      return;
    }
    const target = event.target;
    // A style sheet link names its address in href, and the other resource elements in src.
    const address = target instanceof window.HTMLLinkElement ? target.href : target.src;
    reportFailure(typeof address === "string" && address !== "" ? `${target.localName} ${address} failed to load` : `${target.localName} failed to load`);
  }, true);
  window.addEventListener("unhandledrejection", (event) => {
    const reason = event.reason;
    reportFailure(`unhandled rejection: ${reason instanceof Error ? reason.message : String(reason)}`);
  });

  // The page identity of the document is a UUID that it draws once: two documents can start in the same millisecond of
  // performance.timeOrigin, so the time origin does not identify a document (docs/spec/logging.md#event).
  const page = crypto.randomUUID();
  const timeOrigin = performance.timeOrigin;
  handler.postMessage({ event: "view.ready", plugin, document: page, time_origin: timeOrigin });

  window.sokView = Object.freeze({
    page,
    timeOrigin,
    attach(next) {
      if (typeof next !== "function") throw new TypeError("attach requires a listener function");
      if (listener) throw new Error(`view channel for ${plugin} already has a message listener`);
      listener = next;
      while (queue.length > 0 && listener === next) pass(next, queue.shift());
    },
  });
})();
