// The entry of the file watch probe. Its view watches the paths that probefiles.watch names through runtime.files.watch, counts the
// files.changed events of each watch, shows each watch with its paths and its count in the page, and publishes the counts as the
// status probefiles.changes; probefiles.stop ends the watches of the view that answered a watch (docs/spec/native-surfaces.md#file-watches).
import { createExpose } from "@soksak/plugin-api";
import { createViewBridge, createViewReporter } from "@soksak/plugin-api/view";

const bridge = createViewBridge({
  handler: window.webkit.messageHandlers["sok-view"],
  report: createViewReporter({ reportError: window.reportError.bind(window), console: window.console }),
});
let ready = false;
const readyListeners = new Set();
const changeListeners = new Set();
// Each held watch: its paths, the count of its events and the stop functions of the calls that answered it.
const watches = new Map();
const counts = () => Object.fromEntries([...watches].map(([watch, { count }]) => [String(watch), count]));
const show = () => {
  document.getElementById("state").textContent = watches.size === 0 ? "no watch" : `${watches.size} watch${watches.size === 1 ? "" : "es"}`;
  const list = document.getElementById("watches");
  list.replaceChildren(...[...watches].map(([watch, { paths, count }]) => {
    const item = document.createElement("li");
    item.textContent = `watch ${watch}: ${count} change${count === 1 ? "" : "s"} of ${paths.join(", ")}`;
    return item;
  }));
  const value = counts();
  for (const listener of changeListeners) listener(value);
};
const expose = createExpose({
  register: bridge.exposure.register,
  reply: bridge.exposure.reply,
  changed: bridge.exposure.changed,
  report: (text) => bridge.runtime.error("probefiles exposure", text),
  onRequest: (answer) => bridge.runtime.native.on("exposure-request", answer),
}, () => window.sokSurface.declarations);
await bridge.commands.register("probefiles.watch", async ({ paths, recursive = false }) => {
  let held = null;
  const stop = bridge.runtime.files.watch(paths, ({ watch }) => {
    const entry = watches.get(watch);
    if (entry === undefined) return;
    entry.count += 1;
    show();
  }, { recursive });
  try {
    held = await stop.ready;
  } catch (error) {
    return { refused: error?.message ?? String(error) };
  }
  const entry = watches.get(held.watch) ?? { paths, count: 0, stops: [] };
  entry.stops.push(stop);
  watches.set(held.watch, entry);
  show();
  return held;
});
await bridge.commands.register("probefiles.stop", ({ watch }) => {
  const entry = watches.get(watch);
  if (entry === undefined) return { stopped: 0 };
  for (const stop of entry.stops) stop();
  watches.delete(watch);
  show();
  return { stopped: entry.stops.length };
});
await expose.status("probefiles.changes", counts, (listener) => {
  changeListeners.add(listener);
  return () => changeListeners.delete(listener);
});
ready = true;
for (const listener of readyListeners) listener(ready);
await expose.status("probefiles.ready", () => ready, (listener) => {
  readyListeners.add(listener);
  return () => readyListeners.delete(listener);
});
