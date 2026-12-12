// The surface of the kit row fixture: draws the rows of rows.js with the view component kit, then publishes their layout as kitrow.layout
// after each resize of the page, with the list of the open Select of each width.
import { createExpose } from "@soksak/plugin-api";
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";
import { createUi, viewBinder } from "@soksak/plugin-api/ui";
import { WIDTHS, drawRows, measureChoices, measureRows, openSelect } from "./rows.js";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
const expose = createExpose({
  register: bridge.exposure.register, reply: bridge.exposure.reply, changed: bridge.exposure.changed,
  report: (text) => bridge.runtime.error("kitrow exposure", text),
  onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
}, () => window.sokSurface.declarations);

const ui = createUi({ root: document, binder: viewBinder(bridge), report: (error) => bridge.runtime.error("kitrow kit", String(error?.message ?? error)) });
// A view registers its commands through the view bridge, which forwards their requests (docs/spec/native-surfaces.md#view-surfaces).
for (const name of ["kitrow.choose", "kitrow.switch", "kitrow.name", "kitrow.pick"]) await bridge.commands.register(name, () => ({}));
drawRows(ui, document);

let layout = null;
const listeners = new Set();
const measure = () => {
  layout = { rows: measureRows(document), choices: measureChoices(document), selects: Object.fromEntries(WIDTHS.map((width) => [width, openSelect(document, width)])) };
  for (const listener of listeners) listener(layout);
};
await expose.status("kitrow.layout", () => layout, (listener) => { listeners.add(listener); return () => listeners.delete(listener); });
// The kit fits a field of several lines to its content in the frame after a resize (controlsTextInputFit of ui-shapes.js), whose frame request
// the resize observer of the field makes before this one, so the layout is measured in the frame after the resize, once the field fits.
new ResizeObserver(() => requestAnimationFrame(measure)).observe(document.body);
