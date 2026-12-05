// The tab overlays that the loaded plugins declare in tabOverlays (docs/spec/plugins.md#tab-overlays): which overlays a tab has, and the
// surface id of an overlay over a tab. Core offers and shows them from the declarations alone, so no page of a plugin takes part.

/**
 * The declared overlays of the loaded plugins units, each {overlay, plugin, label, on, composition} with overlay <plugin>.<id>, in the
 * order of the plugin ids and, for one plugin, in the order of its list.
 */
export function declaredTabOverlays(units) {
  return [...units].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
    .flatMap((unit) => unit.tabOverlays.map(({ id, label, on, composition }) => ({ overlay: `${unit.id}.${id}`, plugin: unit.id, label, on, composition })));
}

/**
 * The overlays of declared on a tab whose plugin lists categories, whose program state is program, or null for none, on which the
 * overlays of open are open and whose stored shown overlay is shown, or null for none, as {overlay, label, shown} in their order: an
 * overlay that the plugin category and the app match, an overlay open on the tab and the stored shown overlay (docs/spec/plugins.md#tab-overlays).
 */
export function overlaysOnTab(declared, categories, program, open, shown) {
  return declared.filter(({ overlay, on }) => open.has(overlay) || overlay === shown || (categories.includes(on.category) &&
    // default: an overlay without apps is on every tab of its category.
    (on.apps === undefined || (program !== null && program.app !== null && on.apps.includes(program.app)))))
    .map(({ overlay, label }) => ({ overlay, label, shown: overlay === shown }));
}

/** The surface id of the overlay overlay over the tab tab: `overlay/<tab id>/<overlay>` (docs/spec/plugins.md#tab-overlays). */
export const overlaySurfaceId = (tab, overlay) => `overlay/${tab}/${overlay}`;

/** Whether a surface id names a tab overlay, `overlay/<tab id>/<plugin>.<id>`. */
export const isOverlaySurface = (surface) => typeof surface === "string" && surface.startsWith("overlay/");
