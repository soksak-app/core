// The entry of the host call probe. Its view answers probehost.secret-get, probehost.secret-set and
// probehost.secret-delete by sending the host calls secret_get, secret_set and secret_delete directly from the page,
// which a plugin page may not do: each host refuses the call on its side, and the command answers the text of that
// refusal, or the value when the host serves the call.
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
// The call is sent as the view call runtime.native.call through the calls of the bridge, not through runtime.native, whose gate
// refuses the name in the page before the host sees it: the refusal that the command answers is the one of the host.
const hostCall = async (name, payload) => {
  try {
    const value = await bridge.calls.request("runtime.native.call", { name, payload });
    return { refused: null, value: value ?? null };
  } catch (error) {
    return { refused: error?.message ?? String(error), value: null };
  }
};
await bridge.commands.register("probehost.secret-get", ({ plugin, key }) => hostCall("secret_get", { plugin, key }));
await bridge.commands.register("probehost.secret-set", ({ plugin, key, value }) => hostCall("secret_set", { plugin, key, value }));
await bridge.commands.register("probehost.secret-delete", ({ plugin, key }) => hostCall("secret_delete", { plugin, key }));
ready = true;
for (const listener of readyListeners) listener(ready);
await expose.status("probehost.ready", () => ready, (listener) => {
  readyListeners.add(listener);
  return () => readyListeners.delete(listener);
});
