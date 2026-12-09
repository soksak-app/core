// Checks a stored space layout. Opening a layout and the project home preview use the same check, so the preview
// filters out a layout that cannot be opened and does not draw it (docs/spec/projects.md).
import { Soksak, checkState } from "soksak";
import { pluginUnits } from "./environment.js";
import { readGroupTree } from "./group-tree.js";
import { layoutTabs, stateCards } from "./layout-tree.js";
import { reportError, restoreOrigin } from "./tab-reports.js";
import { windowSidebar } from "./window-sidebars.js";

// The members of a stored space layout (docs/spec/groups.md#storage), with groups, the earlier group list that readGroupTree refuses.
const LAYOUT_MEMBERS = ["state", "leader", "lastCard", "focusedId", "named", "sidebars", "windowSidebars", "groups", "layers"];

// A plugin whose declared surface is a view (docs/spec/native-surfaces.md#view-surfaces). A plugin that is not loaded is not a view.
const viewPlugin = (id) => pluginUnits().find(unit => unit.id === id)?.composition === "view";

const FINGERPRINT = /^[0-9a-f]{16}$/;
const ROLE_RECORD_MEMBERS = ["id", "generation", "fingerprint", "confirmedFingerprint"];

/**
 * Checks the member role of a stored tab: null, or the whole record of its agent role with exactly the four members of
 * docs/spec/agent-roles.md#tab-role-state. A tab without the member, or with another value, is refused with its id.
 */
function checkTabRole(tab) {
  if (!Object.hasOwn(tab, "role")) throw new Error(`tab ${tab.id} member role is missing`);
  if (tab.role === null) return;
  const role = tab.role;
  const valid = role !== null && typeof role === "object" && !Array.isArray(role)
    && Object.keys(role).sort().join() === [...ROLE_RECORD_MEMBERS].sort().join()
    && typeof role.id === "string" && /^[a-z][a-z0-9-]{0,63}$/.test(role.id)
    && Number.isInteger(role.generation) && role.generation >= 1
    && typeof role.fingerprint === "string" && FINGERPRINT.test(role.fingerprint)
    && (role.confirmedFingerprint === null || (typeof role.confirmedFingerprint === "string" && FINGERPRINT.test(role.confirmedFingerprint)));
  if (!valid) throw new Error(`tab ${tab.id} member role is invalid`);
}

/**
 * Checks the member overlay of a stored tab, the tab overlay that it shows (docs/spec/plugins.md#tab-overlays): absent while the tab shows
 * its own content, or an overlay name `<plugin>.<id>`. A stored name of an overlay that no loaded plugin declares opens, and the tab shows
 * itself; any other value is refused with the id of the tab.
 */
function checkTabOverlay(tab) {
  const name = (value) => typeof value === "string" && /^[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$/.test(value);
  if (Object.hasOwn(tab, "overlay") && !name(tab.overlay)) throw new Error(`tab ${tab.id} member overlay is invalid`);
  // The overlays that matched the tab, which stay overlays of the tab (docs/spec/plugins.md#tab-overlays): a list of different names.
  if (Object.hasOwn(tab, "overlays") && (!Array.isArray(tab.overlays) || tab.overlays.length === 0 || !tab.overlays.every(name) ||
      new Set(tab.overlays).size !== tab.overlays.length)) {
    throw new Error(`tab ${tab.id} member overlays is invalid`);
  }
}

/**
 * Checks the members of a tab of an owned group (docs/spec/projects.md#owned-members): closable, only true, and home, the identifier of
 * a card as a text of one or more characters, which may name a card that the layout no longer holds.
 */
function checkTabOwned(tab) {
  if (Object.hasOwn(tab, "closable") && tab.closable !== true) throw new Error(`tab ${tab.id} member closable is invalid`);
  if (Object.hasOwn(tab, "home") && !(typeof tab.home === "string" && tab.home.length > 0)) throw new Error(`tab ${tab.id} member home is invalid`);
}

/** The least size of the frame of a layer, the size that core.layer.place accepts (docs/spec/plugins.md#layers). */
const LAYER_LEAST = { width: 200, height: 120 };

/**
 * Checks the member layer of a stored tab, the mark of the tab of a layer in its home card (docs/spec/projects.md#owned-members):
 * absent, or {frame, shown} with frame {x, y, width, height} of finite numbers of at least 200 by 120 and shown a boolean.
 */
function checkTabLayer(tab) {
  if (!Object.hasOwn(tab, "layer")) return;
  const { layer } = tab;
  const frame = isRecord(layer) ? layer.frame : undefined;
  const valid = isRecord(layer) && Object.keys(layer).sort().join() === "frame,shown" && typeof layer.shown === "boolean"
    && isRecord(frame) && Object.keys(frame).sort().join() === "height,width,x,y"
    && Object.values(frame).every((value) => typeof value === "number" && Number.isFinite(value))
    && frame.width >= LAYER_LEAST.width && frame.height >= LAYER_LEAST.height;
  if (!valid) throw new Error(`tab ${tab.id} member layer is invalid`);
}

/** Checks a stored tab of a content card against the loaded plugins units. */
function checkStoredTab(tab, units) {
  // A tab of a plugin that is not loaded opens as a placeholder, and a loaded plugin must have a surface (docs/spec/plugins.md).
  const unit = units.find(item => item.id === tab.plugin);
  if (unit && !unit.surface) throw new Error(`stored tab plugin ${tab.plugin} has no surface`);
  checkTabRole(tab);
  checkTabOverlay(tab);
  checkTabOwned(tab);
  checkTabLayer(tab);
}

/**
 * Checks the member layers of a stored layout, the tabs of the layers of the space without a home (docs/spec/projects.md#owned-members): a
 * list of stored tabs that each hold the mark of a layer and that no card and no earlier entry holds.
 */
function checkStoredLayers(kept, units) {
  if (!Object.hasOwn(kept, "layers")) return;
  if (!Array.isArray(kept.layers)) throw new Error("layout member layers is invalid");
  // default: a card without tabs holds no tab.
  const held = new Set(stateCards(kept.state).flatMap((card) => card.data?.tabs ?? []).map((tab) => tab.id));
  for (const tab of kept.layers) {
    if (!isRecord(tab) || !Object.hasOwn(tab, "layer")) throw new Error(`tab ${tab?.id} of layers holds no layer`);
    checkStoredTab(tab, units);
    if (held.has(tab.id)) throw new Error(`tab ${tab.id} is held twice`);
    held.add(tab.id);
  }
}

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

/**
 * Restores the origin of each tab of a stored layout, before any tab is created (docs/spec/projects.md#tab-origin). A refused view tab shows
 * its text on the tab. The refusals are returned as {tabId, text} so the caller logs them; a refusal never throws.
 */
export function recordStoredOrigins(kept, isViewTab = viewPlugin) {
  const refused = [];
  // The tabs of the cards and of the layers without a home (docs/spec/plugins.md#layers).
  for (const tab of layoutTabs(kept)) {
    const text = restoreOrigin(tab, isViewTab(tab.plugin));
    if (text === null) continue;
    reportError(tab.id, text);
    refused.push({ tabId: tab.id, text });
  }
  return refused;
}

/**
 * Throws an exception with the reason if the stored layout kept cannot be opened in the current environment. After the cards and the
 * sidebar choices, the grid and the group tree are read with the refusals of docs/spec/groups.md#storage on a grid of their own, so the
 * check changes no shown grid.
 */
export function checkStoredLayout(kept) {
  if (Object.hasOwn(kept, "sidebars") && (!kept.sidebars || typeof kept.sidebars !== "object" || Array.isArray(kept.sidebars)))
    throw new Error("invalid stored sidebar choices");
  if (Object.hasOwn(kept, "railWidth") || Object.hasOwn(kept, "edgeWidth")) throw new Error("obsolete window sidebar state");
  // A member that the storage does not define is refused, so a member of an earlier form is not dropped at the next write;
  // groups is refused by readGroupTree with the text of the earlier group list (docs/spec/groups.md#storage).
  const unknown = Object.keys(kept).filter((key) => !LAYOUT_MEMBERS.includes(key)).sort();
  if (unknown.length) throw new Error(`layout stores ${unknown.join(", ")}, which a space layout does not hold`);
  // The tree of the layout is read first, so a state in an earlier form is refused with what it holds before its cards are read.
  checkState(kept.state);
  const units = pluginUnits();
  for (const card of stateCards(kept.state)) {
    if (card.id.startsWith("window:")) throw new Error(`obsolete stored window sidebar ${card.id}`);
    if (card.id.startsWith("rail-")) throw new Error(`obsolete stored rail card ${card.id}`);
    const descriptor = windowSidebar(card.id);
    if (descriptor) {
      if (card.data !== null && card.data !== undefined) throw new Error(`invalid stored window sidebar data ${card.id}`);
    } else {
      // An earlier form of card sidebars is refused; the stored layout is not converted (AGENTS.md).
      for (const key of ["panels", "sidebar"]) {
        if (card.data && Object.hasOwn(card.data, key)) throw new Error(`card ${card.id} stores ${key}, an earlier form of sidebars`);
      }
      const tabs = card.data?.tabs;
      if (!Array.isArray(tabs)) throw new Error(`invalid stored content card ${card.id}`);
      // A tab of a plugin that is not loaded opens as a placeholder, and a loaded plugin must have a surface (docs/spec/plugins.md).
      for (const tab of tabs) checkStoredTab(tab, units);
      // A card without a tab that it draws, an empty card or a card whose every tab is a layer tab, stores the active id null, and a card
      // with a drawn tab the id of one drawn tab (docs/spec/projects.md#persistence).
      const drawn = tabs.filter((tab) => !Object.hasOwn(tab, "layer"));
      const active = drawn.length === 0 ? card.data.activeId === null : drawn.some(tab => tab.id === card.data.activeId);
      if (!active) throw new Error(`invalid stored active tab ${card.id}`);
    }
  }
  checkStoredLayers(kept, units);
  const content = new Set(stateCards(kept.state).filter((card) => card.data).map((card) => card.id));
  // default: sidebars is an optional field of a stored layout.
  for (const id of Object.keys(kept.sidebars ?? {})) {
    if (id.startsWith("rail-") || id.startsWith("window:")) throw new Error(`obsolete stored sidebar ${id}`);
    if (content.has(id)) throw new Error(`sidebar choice ${id} names card ${id}, an earlier form of ${id}:left`);
  }
  readGroupTree(kept, { gap: 0, minWidth: 0, minHeight: 0, head: 0 }, new Soksak());
}
