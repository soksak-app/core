// The services of the loaded plugins of the window (docs/spec/plugins.md#services). Each service is a view surface
// `service/<window>/<plugin>` that every placement holds with a seat that is never shown, so the commands and statuses of its plugin
// do not depend on the layout, the sidebars or the sidebar sets of environment.json.
import { service as declaredService, services } from "./registry.js";
import { hideError, showError } from "./shown-errors.js";
import { isServiceSurface } from "./exposure.js";

/** The surface id of the service of plugin in the window named window. */
export const serviceSurfaceId = (window, plugin) => `service/${window}/${plugin}`;

/** The plugin of a service surface id whose plugin runs a service, or null for any other surface. */
export function serviceSurfacePlugin(surface) {
  if (!isServiceSurface(surface)) return null;
  const parts = surface.split("/");
  return parts.length === 3 && declaredService(parts[2]) !== null ? parts[2] : null;
}

/** The place of the error display of the service of plugin. */
const errorPlace = (plugin) => `service ${plugin}`;

/* The seat of a service: it has no place and is never shown, and it takes the layer of a card
   (docs/spec/native-surfaces.md#surface-host-container). */
const NOWHERE = { x: 0, y: 0, w: 0, h: 0 };
const SERVICE_LAYER = 10;

/**
 * The placement candidates of the services of the window named window, one per loaded plugin with a service, each with a seat that is
 * not visible.
 */
export function serviceCandidates(window) {
  return services().map(({ plugin, surface }) => {
    const id = serviceSurfaceId(window, plugin);
    return { id, plugin, layer: SERVICE_LAYER, declared: NOWHERE, applied: NOWHERE, visible: false, dim: false, surface: surface(id) };
  });
}

/** The service surface of plugin in the window named window; a plugin without a service in the window is refused. */
export function serviceSurfaceOf(window, plugin) {
  if (typeof plugin !== "string" || declaredService(plugin) === null) throw new Error(`plugin ${plugin} has no service in this window`);
  return serviceSurfaceId(window, plugin);
}

/**
 * Takes the placed services [{id, project}] of a placement, where project is the id of the project of their start values or null, and
 * returns the ids of the services placed before with another project: a view serves the project of its start values, so they restart.
 */
export function createProjectFollower() {
  const placed = new Map();
  return (entries) => {
    const restart = [];
    for (const { id, project } of entries) {
      if (placed.has(id) && placed.get(id) !== project) restart.push(id);
      placed.set(id, project);
    }
    return restart;
  };
}

/** Shows the error of a failed service in the error display with the place `service <plugin>`, and withdraws it when it loads again. */
export function showServiceState(plugin, state) {
  // default: an error that is not an Error is shown as its text.
  if (state.phase === "error") showError(document, errorPlace(plugin), state.error?.message ?? String(state.error));
  else hideError(document, errorPlace(plugin));
}
