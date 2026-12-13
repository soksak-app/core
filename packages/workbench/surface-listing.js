// The core.surfaces entries of the mounted views that the compositor record does not hold (docs/spec/exposure.md#plugin-processes).
import { stateCards } from "./layout-tree.js";

/**
 * The surfaces of the commit record surfaces that the memory saver takes as shown tabs (docs/spec/plugins.md#memory-saver): a seated tab
 * is shown, but not the tab of a hidden layer, whose seat is hidden, which hiddenLayer(id) tells (docs/spec/plugins.md#layers); a section
 * surface has a seat while it is folded or in an unselected tab, so only its visible seat is shown (docs/spec/plugins.md#sections); and a
 * tab whose shown overlay holds its seat is shown, so the memory saver keeps it as the person sees its overlay
 * (docs/spec/plugins.md#tab-overlays).
 */
export function memoryShownTabs(surfaces, hiddenLayer, shownSpecs = []) {
  const shown = new Set(surfaces.filter((surface) => (surfaceKindOf(surface.surface).kind === "tab" && !hiddenLayer(surface.id)) || surface.visible)
    // default: a surface without an overlay is shown as itself.
    .map((surface) => surface.surface.overlay?.tab ?? surface.id));
  // A shown spec surface has no seat in the record, because the page draws it, and it is shown as a seated surface is.
  for (const id of shownSpecs) if (!hiddenLayer(id)) shown.add(id);
  return shown;
}

/**
 * The kind of a surface, the sidebar of a section surface and the dialog of a dialog surface, as core.surfaces reports them
 * (docs/spec/plugins.md#sections, docs/spec/plugins.md#dialogs): a descriptor with a section is a section surface of that sidebar, a
 * descriptor with a dialog is the dialog surface {name, opener}, a descriptor with an overlay is a tab overlay, and any other is a tab
 * surface with sidebar and dialog null.
 */
export function surfaceKindOf(descriptor) {
  // default: a tab descriptor has no section and no dialog.
  const section = descriptor.section ?? null;
  // default: a tab or a section descriptor has no dialog.
  const dialog = descriptor.dialog ?? null;
  // A modal is a dialog surface that presents the surface of a tab (docs/spec/plugins.md#presentations).
  if (dialog !== null && descriptor.modal === true) return { kind: "modal", sidebar: null, dialog: { name: dialog.name, opener: dialog.opener } };
  if (dialog !== null) return { kind: "dialog", sidebar: null, dialog: { name: dialog.name, opener: dialog.opener } };
  // A service presents nothing and has no section or dialog (docs/spec/plugins.md#services).
  if (descriptor.service === true) return { kind: "service", sidebar: null, dialog: null };
  // A tab overlay covers a tab and is not a tab (docs/spec/plugins.md#tab-overlays).
  // default: a descriptor of a tab, a section, a dialog or a service has no overlay.
  if ((descriptor.overlay ?? null) !== null) return { kind: "overlay", sidebar: null, dialog: null };
  return section === null ? { kind: "tab", sidebar: null, dialog: null } : { kind: "section", sidebar: section.sidebar, dialog: null };
}

/**
 * Returns the entries of the mounted views whose surface is not in the seated record. Only a view composition is a retained
 * view; a mount of another composition is not listed. A retained view has no placement, so visible is false and dim, declared
 * and applied are null. Each mount carries the exposes, composition, state, kind and sidebar that core.surfaces reports for it.
 */
export function retainedSurfaceEntries(mounts, seatedIds) {
  if (!Array.isArray(mounts) || !(seatedIds instanceof Set)) {
    throw new TypeError("retained surfaces require the mounted views and the set of seated surface ids");
  }
  return mounts.filter((mount) => mount.composition === "view" && !seatedIds.has(mount.surface)).map((mount) => ({
    surface: mount.surface, plugin: mount.plugin, visible: false, dim: null, declared: null, applied: null,
    exposes: mount.exposes, status: mount.status, placeholder: null, composition: mount.composition, state: mount.state,
    // default: a mount whose descriptor is no dialog has the dialog null of core.surfaces.
    kind: mount.kind, sidebar: mount.sidebar, dialog: mount.dialog ?? null,
  }));
}

/**
 * Returns the entries of the mounted spec surfaces, which the page draws in their slots, so the compositor record holds none of them
 * (docs/spec/exposure.md#plugin-processes). seats holds the seat {visible, dim, frame} of each spec surface with a slot, its frame in
 * window points; a spec surface without a slot is not visible and has no placement. No host frame is applied to a spec surface.
 */
export function specSurfaceEntries(mounts, seats) {
  return mounts.filter((mount) => mount.composition === "spec").map((mount) => {
    // default: a mounted spec surface without a slot has no seat.
    const seat = seats.get(mount.surface) ?? null;
    return {
      surface: mount.surface, plugin: mount.plugin, visible: seat !== null && seat.visible, dim: seat === null ? null : seat.dim,
      declared: seat === null ? null : seat.frame, applied: null, exposes: mount.exposes, status: mount.status, placeholder: null,
      composition: mount.composition, state: mount.state, kind: mount.kind, sidebar: mount.sidebar,
      // default: a mount whose descriptor is no dialog has the dialog null of core.surfaces.
      dialog: mount.dialog ?? null,
    };
  });
}

/**
 * Returns each tab of the stored layouts of the spaces of projects with its card and the holder that names its space and project,
 * as { tab, card, holder }. skip(project, space) leaves out a space whose layout the current plane holds.
 */
export function storedSpaceTabs(projects, skip) {
  const out = [];
  for (const project of projects) {
    for (const space of project.spaces) {
      if (skip(project, space)) continue;
      for (const card of stateCards(space.layout.state)) {
        // default: a stored card without data holds no tabs (stateCards of layout-tree.js names data optional).
        for (const tab of card.data?.tabs ?? []) out.push({ tab, card, holder: `the stored layout of space ${space.id}, project ${project.id}` });
      }
      // The layers without a home of the space have no card (docs/spec/plugins.md#layers).
      // default: a layout without layers without a home stores no member layers.
      for (const tab of space.layout.layers ?? []) out.push({ tab, card: null, holder: `the stored layout of space ${space.id}, project ${project.id}` });
    }
  }
  return out;
}
