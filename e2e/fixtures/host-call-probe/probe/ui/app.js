// The entry of the host call probe. Its view answers probehost.secret-get, probehost.secret-set and
// probehost.secret-delete by calling the host commands secret_get, secret_set and secret_delete directly from the page,
// which a plugin page may not do: the Tauri host refuses the call on its side (served_to_surface in
// packages/host/tauriv2/src/bindings.rs), and the command answers the text of that refusal, or the value when the host
// serves the call.
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
await bridge.composition.create({ regions: { page: document.getElementById("document") }, overlays: {} });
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
