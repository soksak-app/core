import { isLayerTab } from "./card-data.js";

/** The host layer of a dormant surface follows the seat it will retain without its slot. */
export function dormantSurfaceLayer(tab) {
  return isLayerTab(tab) ? 20 : 10;
}
