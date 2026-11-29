// The entry of the host call probe. Its view answers probehost.secret-get, probehost.secret-set and
// probehost.secret-delete by calling the host commands secret_get, secret_set and secret_delete directly from the page,
// which a plugin page may not do: the Tauri host refuses the call on its side (served_to_surface in
// packages/host/tauriv2/src/bindings.rs), and the command answers the text of that refusal, or the value when the host
// serves the call.
import { createExpose } from "@soksak/plugin-api";
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
await bridge.composition.create({ regions: { page: document.getElementById("document") }, overlays: {} });
// The status probehost.ready turns true after the commands below are registered, so a check waits for it before it calls one.
let ready = false;
const readyListeners = new Set();
const expose = createExpose({
  register: bridge.exposure.register,
  reply: bridge.exposure.reply,
  changed: bridge.exposure.changed,
  report: (text) => bridge.runtime.error("probehost exposure", text),
  onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
}, () => window.sokSurface.declarations);
await bridge.commands.register("probehost.secret-get", async ({ plugin, key }) => {
  try {
    const value = await window.__TAURI_INTERNALS__.invoke("secret_get", { plugin, key });
    return { refused: null, value: value ?? null };
  } catch (error) {
    return { refused: String(error), value: null };
  }
});
await bridge.commands.register("probehost.secret-set", async ({ plugin, key, value }) => {
  try {
    await window.__TAURI_INTERNALS__.invoke("secret_set", { plugin, key, value });
    return { refused: null, value: null };
  } catch (error) {
    return { refused: String(error), value: null };
  }
});
await bridge.commands.register("probehost.secret-delete", async ({ plugin, key }) => {
  try {
    await window.__TAURI_INTERNALS__.invoke("secret_delete", { plugin, key });
    return { refused: null, value: null };
  } catch (error) {
    return { refused: String(error), value: null };
  }
});
ready = true;
for (const listener of readyListeners) listener(ready);
await expose.status("probehost.ready", () => ready, (listener) => {
  readyListeners.add(listener);
  return () => readyListeners.delete(listener);
});
