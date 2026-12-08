// The layer icons of the status bar (docs/spec/external-sidebars.md#layer-icons): which layers of the shown space have an icon of their
// own, in which order and in which form, and which fold into the more chip of the folded icons, the one chip of every icon and the idle chip, for the room of the bar. The
// workbench measures the forms and the chips and draws what this module returns. docs/spec/cases/status-layers.json holds the shared
// cases, which packages/workbench-mygo/src/status_layers.go and packages/workbench-gpuikit/src/status_layers.rs run too.

/** The activities that give a layer an icon of its own, hidden or shown. */
const EXPANDED = new Set(["attention", "running", "failed"]);

/** The priority of an expanded layer: attention, then shown, then running, then failed. */
function rank(layer) {
  if (layer.activity === "attention") return 0;
  if (layer.shown) return 1;
  if (layer.activity === "running") return 2;
  return 3;
}

/** Whether a layer keeps its icon in full through steps 1 and 2. */
const kept = (layer) => layer.activity === "attention" || layer.shown;

/**
 * The layer icons of the bar. layers is [{tab, title, shown, activity, note, since, room}] in the order of core.layers; measure is
 * {icon(tab, form), chip(text)}, the width of the form full, short or icon of the icon of a tab and the width of a chip; gap is the
 * distance between two items and width the room of the bar. Returns {stage, icons, more, idle}: stage wide, short, fold or one; icons
 * [{tab, form}] in order; more {text, alert, tabs} or null; idle {text, rooms: [{room, tabs}]} or null.
 */
export function layerIcons({ layers, measure, gap, width }) {
  const expanded = layers
    .map((layer, index) => ({ layer, index }))
    .filter(({ layer }) => EXPANDED.has(layer.activity) || layer.shown)
    .sort((a, b) => rank(a.layer) - rank(b.layer)
      || (rank(a.layer) === 2 ? b.layer.since - a.layer.since : 0)
      || a.index - b.index)
    .map(({ layer }) => layer);
  const idle = idleChip(layers.filter((layer) => !EXPANDED.has(layer.activity) && !layer.shown));
  const fits = (icons, more) => {
    const items = [...icons.map(({ tab, form }) => measure.icon(tab, form)), ...(more === null ? [] : [measure.chip(more.text)]),
      ...(idle === null ? [] : [measure.chip(idle.text)])];
    return items.reduce((sum, item) => sum + item, 0) + gap * Math.max(0, items.length - 1) <= width;
  };
  const answer = (stage, icons, more) => ({ stage, icons, more, idle });

  const forms = expanded.map((layer) => ({ tab: layer.tab, form: "full" }));
  if (expanded.length === 0 || fits(forms, null)) return answer("wide", forms, null);
  // Step 1: the titles of the icons that are not kept end in an ellipsis, then from the lowest priority up they drop their titles.
  const open = expanded.map((layer, at) => ({ layer, at })).filter(({ layer }) => !kept(layer)).map(({ at }) => at);
  for (const at of open) forms[at] = { tab: expanded[at].tab, form: "short" };
  if (fits(forms, null)) return answer("short", forms, null);
  for (const at of [...open].reverse()) {
    forms[at] = { tab: expanded[at].tab, form: "icon" };
    if (fits(forms, null)) return answer("short", forms, null);
  }
  // Step 2: from the lowest priority up the icons that are not kept fold into the more chip.
  const folded = new Set();
  for (const at of [...open].reverse()) {
    folded.add(at);
    const icons = forms.filter((_, index) => !folded.has(index));
    const tabs = expanded.filter((_, index) => folded.has(index)).map((layer) => layer.tab);
    const more = { text: `진행 +${tabs.length}`, alert: false, tabs };
    if (fits(icons, more)) return answer("fold", icons, more);
  }
  // Step 3: every icon folds into one chip.
  const attention = expanded.filter((layer) => layer.activity === "attention").length;
  const rest = expanded.length - attention;
  const text = attention > 0 ? `확인 ${attention} · 진행 +${rest}` : `진행 +${rest}`;
  return answer("one", [], { text, alert: attention > 0, tabs: expanded.map((layer) => layer.tab) });
}

/** The idle chip of the folded layers with their rooms in the order of first appearance, the layers without a room last. */
function idleChip(folded) {
  if (folded.length === 0) return null;
  const rooms = new Map();
  for (const layer of folded) {
    if (!rooms.has(layer.room)) rooms.set(layer.room, []);
    rooms.get(layer.room).push(layer.tab);
  }
  const named = [...rooms].filter(([room]) => room !== null).map(([room, tabs]) => ({ room, tabs }));
  const unnamed = rooms.has(null) ? [{ room: null, tabs: rooms.get(null) }] : [];
  return { text: `대기 ${folded.length}`, rooms: [...named, ...unnamed] };
}
