// The entry of the view call probe (docs/spec/host-parity.md#parity-facts, item 4). Its view answers viewprobe.call {call, params}
// by sending the view call call with params through the calls of the view bridge, as any view sends a call, and answers
// {answer, refused}: the answer of the workbench and null, or null and the text of the refusal. The runtime parity runner reaches
// the view calls of every workbench through this command, so no workbench offers a second entrance for them.
import { createExpose } from "@soksak/plugin-api";
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
await bridge.composition.create({ regions: { page: document.getElementById("document") }, overlays: {} });
// The status viewprobe.ready turns true after the command below is registered, so the runner waits for it before it calls.
let ready = false;
const readyListeners = new Set();
const expose = createExpose({
  register: bridge.exposure.register,
  reply: bridge.exposure.reply,
  changed: bridge.exposure.changed,
  report: (text) => bridge.runtime.error("viewprobe exposure", text),
  onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
}, () => window.sokSurface.declarations);
await bridge.commands.register("viewprobe.call", async ({ call, params }) => {
  try {
    const answer = await bridge.calls.request(call, params === undefined ? null : params);
    return { answer: answer === undefined ? null : answer, refused: null };
  } catch (error) {
    return { answer: null, refused: error?.message ?? String(error) };
  }
});
ready = true;
for (const listener of readyListeners) listener(ready);
await expose.status("viewprobe.ready", () => ready, (listener) => {
  readyListeners.add(listener);
  return () => readyListeners.delete(listener);
});
