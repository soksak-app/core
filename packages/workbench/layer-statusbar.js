import { statusLayerIconElement } from "./components-bars.js";
import { drawActivity } from "./activity.js";

/** Draws the status icon of every layer in the workbench status bar. */
export function drawLayerStatusIcons(root, layers, bind) {
  for (const previous of root.querySelectorAll(":scope > [data-layer-status-item]")) previous.remove();
  const spacer = root.querySelector(":scope > .statusbar__spacer");
  if (!spacer) return;

  for (const layer of layers) {
    const button = statusLayerIconElement(root.ownerDocument, {
      name: "core.statusbar.layer",
      label: layer.title ?? layer.plugin,
      icon: "",
      item: layer.tab,
      activity: layer.activity ?? "idle",
      pressed: layer.shown,
    });
    button.dataset.layerStatusItem = layer.tab;
    const glyph = button.querySelector("svg");
    glyph?.setAttribute("data-plugin-icon", layer.tab);
    glyph.innerHTML = layer.icon ?? "";
    drawActivity(button, button.querySelector(".statusbar__layer__label"), layer.activity ?? null, "core.activity.layer");
    bind(button, layer.shown ? "core.layer.hide" : "core.layer.show", { tab: layer.tab });
    root.insertBefore(button, spacer);
  }
}
