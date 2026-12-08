// Runs when each document of a native web view that the application created starts.
(() => {
  const epoch = `${Date.now()}-${Math.random()}`;
  const pending = new Map();
  const listeners = new Map();
  let serial = 0;
  // The channel of the engine in force: the script message handler soksak of WebKit on macOS and Linux, or the web message of WebView2
  // on Windows, which has no script message handler (docs/spec/native-surfaces.md#native-web-views-on-windows).
  const handler = window.webkit?.messageHandlers?.soksak;
  const post = handler ? (text) => handler.postMessage(text) : (text) => window.chrome.webview.postMessage(text);
  window.__soksakNative = {
    call(method, args) {
      return new Promise((resolve, reject) => {
        const id = ++serial;
        pending.set(id, { resolve, reject });
        try {
          post(JSON.stringify({ epoch, id, method, args }));
        } catch (error) {
          pending.delete(id);
          reject(error);
        }
      });
    },
    on(name, fn) {
      if (!listeners.has(name)) listeners.set(name, new Set());
      listeners.get(name).add(fn);
      return Promise.resolve(() => listeners.get(name)?.delete(fn));
    },
    receive(message) {
      if (message.event) {
        // default: no listener is registered for that event, so there is nobody to notify.
        for (const fn of listeners.get(message.event) ?? []) fn(message.data);
        return;
      }
      if (message.epoch !== epoch) return;
      const reply = pending.get(message.id);
      if (!reply) return;
      pending.delete(message.id);
      if (message.error) reply.reject(new Error(message.error));
      else reply.resolve(message.result);
    },
  };
})();
