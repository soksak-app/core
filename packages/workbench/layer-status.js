// The layers of the status bar (docs/spec/plugins.md#layers, Status bar): a layer that is shown or whose activity is attention, running or
// failed keeps a button of its own, and the other layers, the idle layers, fold into the waiting button of their room, the home of a layer,
// the layers without a home forming one more room. mygo and gpuikit fold the layers alike (docs/spec/cases/layer-status.json).

/** The activities that keep the button of a hidden layer: a layer that needs the person, runs or failed. */
const BUSY = new Set(["attention", "running", "failed"]);

/** Whether the layer layer, an entry of core.layers, is idle: hidden and with the activity idle or none. */
export const idleLayer = (layer) => !layer.shown && !BUSY.has(layer.activity);

/**
 * Folds layers, the entries of core.layers in their order, into {layers, rooms}: layers are the layers that keep a button of their own,
 * and rooms the rooms of the idle layers, each {room, layers}, the home of its layers or null, in the order in which the first idle layer
 * of each room stands in layers.
 */
export function foldLayers(layers) {
  const rooms = new Map();
  const own = [];
  for (const layer of layers) {
    if (!idleLayer(layer)) {
      own.push(layer);
      continue;
    }
    const room = layer.home ?? null; // default: layers without a home fold into the null room.
    if (!rooms.has(room)) rooms.set(room, []);
    rooms.get(room).push(layer);
  }
  return { layers: own, rooms: [...rooms].map(([room, idle]) => ({ room, layers: idle })) };
}

/**
 * The values layers and rooms of the work status bar from layers, the entries of core.layers with the icon of the plugin of each: the
 * layers with a button of their own, and each room as {room, count}.
 */
export function statusLayers(layers) {
  const folded = foldLayers(layers);
  return { layers: folded.layers, rooms: folded.rooms.map(({ room, layers: idle }) => ({ room, count: idle.length })) };
}

/** The priority of a layer button by its activity: attention first, then running, then failed, then the others. */
const PRIORITY = { attention: 0, running: 1, failed: 2 };
const priority = (layer) => PRIORITY[layer.activity] ?? 3; // default: absent or other activities have the lowest priority.

/**
 * The drawn items of the layer buttons of the status bar for its room (docs/spec/plugins.md#layers, Status bar overflow). layers are the
 * layers that keep a button of their own in the order of core.layers, each {tab, activity, title, short, icon}, the widths of its button
 * with its full title, its elided title and its icon only; room is the width that the other items leave, gap the gap between two items,
 * and fold the width of the progress button +N; the check button A · +B is the last step, drawn whatever its width. Returns the items
 * in their order: {tab, form} of the form title, short or icon, {fold: tabs} and {lump: tabs, attention}. Each step is taken only
 * while the step before does not fit.
 */
export function overflowLayers({ layers, room, gap, fold }) {
  // The buttons stand in the order of their priority, and in the order of core.layers within one priority.
  // default: equal-priority buttons retain their original core.layers order.
  const sorted = layers.map((layer, index) => ({ layer, index })).sort((a, b) => priority(a.layer) - priority(b.layer) || a.index - b.index)
    .map(({ layer }) => layer);
  if (sorted.length === 0) return [];
  const fits = (widths) => widths.reduce((sum, width) => sum + width, 0) + gap * Math.max(0, widths.length - 1) <= room;
  const drawn = (forms) => sorted.map((layer, index) => ({ tab: layer.tab, form: forms[index] }));
  for (const form of ["title", "short"]) {
    if (fits(sorted.map((layer) => layer[form]))) return drawn(sorted.map(() => form));
  }
  // The buttons that need no person, from the lowest priority up, show their icons, then fold into the progress button +N; a button of
  // attention keeps its elided title.
  const rest = sorted.map((layer, index) => index).filter((index) => sorted[index].activity !== "attention");
  for (let count = 1; count <= rest.length; count += 1) {
    const icons = new Set(rest.slice(rest.length - count));
    const forms = sorted.map((_, index) => (icons.has(index) ? "icon" : "short"));
    if (fits(sorted.map((layer, index) => layer[forms[index]]))) return drawn(forms);
  }
  for (let count = 1; count <= rest.length; count += 1) {
    const folded = new Set(rest.slice(rest.length - count));
    const kept = sorted.filter((_, index) => !folded.has(index));
    const form = (layer) => (layer.activity === "attention" ? "short" : "icon");
    if (fits([...kept.map((layer) => layer[form(layer)]), fold])) {
      return [...kept.map((layer) => ({ tab: layer.tab, form: form(layer) })), { fold: sorted.filter((_, index) => folded.has(index)).map((layer) => layer.tab) }];
    }
  }
  return [{ lump: sorted.map((layer) => layer.tab), attention: sorted.filter((layer) => layer.activity === "attention").length }];
}

/**
 * The values layers, folds and rooms of the work status bar for its room (docs/spec/plugins.md#layers, Status bar overflow drawing).
 * entries are the entries of core.layers with the icon of the plugin of each; measure gives the widths as the bar draws them:
 * layer(entry, form) of a layer button in the form title, short or icon, fold(count) of the running fold of count buttons, and gap,
 * the bar gap between two items. room is the width that the other items of the bar leave, or a function of the rooms of the waiting
 * buttons that gives it. layers are the entries that keep a button
 * of their own in the order of overflowLayers, each with its form, and folds the fold buttons, each {kind, label, attention, tabs}:
 * the running fold of kind fold and the attention and running lump of kind lump, drawn in warn.
 */
export function drawnLayers(entries, measure, room) {
  const { layers: own, rooms } = statusLayers(entries);
  const space = typeof room === "function" ? room(rooms) : room;
  const widths = own.map((entry) => ({ tab: entry.tab, activity: entry.activity, title: measure.layer(entry, "title"),
    short: measure.layer(entry, "short"), icon: measure.layer(entry, "icon") }));
  const byTab = new Map(own.map((entry) => [entry.tab, entry]));
  const layers = [];
  const folds = [];
  for (const item of overflowLayers({ layers: widths, room: space, gap: measure.gap, fold: measure.fold(own.length) })) {
    if (item.fold !== undefined) folds.push({ kind: "fold", label: `진행 +${item.fold.length}`, attention: false, tabs: item.fold });
    else if (item.lump !== undefined) {
      folds.push({ kind: "lump", label: `확인 ${item.attention} · 진행 +${item.lump.length - item.attention}`, attention: true, tabs: item.lump });
    } else layers.push({ ...byTab.get(item.tab), form: item.form });
  }
  return { layers, folds, rooms };
}
