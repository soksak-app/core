// The fold stage of a card head (docs/spec/example-model.md#card-tabs). The shared layout cases of docs/spec/cases/layout/head.json state
// it, and the Go layout model of packages/workbench-mygo meets the same cases, so both workbenches fold a head at the same widths.

/**
 * The stage of the tabs, of the tools and of the overlay toggles of a card head, from its measured widths.
 *
 * The head folds in this order: the other tabs into the chip +N, then every other tab, the tools into the ⋯ menu beside the kept tools down to the minimum width of the title,
 * the kept tools into the menu down to the grab width of the title, the overlay toggles into the menu, then the title. The first stage
 * whose condition holds is used. head gives the width of the head, its paddingLeft and paddingRight, the width of the elements that lead
 * it (lead), the width of the row of the overlay toggles of the shown tab (overlaysWidth, 0 without one), the gap between its elements,
 * the width of its tools (toolsWidth), of its ⋯ button (moreWidth) and of the tools that the menu stage keeps beside ⋯ with their gaps,
 * the fullscreen toggle and the leader mark (keptWidth), the widths of its tabs (tabWidths) and the gap between them (tabGap), the width of
 * the chip +N at its widest text, + and the number of the tabs less one (tabMoreWidth), and the chrome metrics tab-min-w (minTab: the width
 * under which the kept tools fold) and tab-grab-w (grab: the width under which the active tab drops). Each condition takes the widest tabs
 * in place of the shown ones, so the stage is the same whichever tab is active (docs/spec/example-model.md#card-tabs). Returns fit (strip:
 * every tab, some: the kept tabs and the chip of the others, one: the active tab, ham: no tab), tools (bar, menu: ⋯ with the kept tools,
 * all: ⋯ alone), overlays (bar: the toggles stand in the head with the lead, menu: they fold into the ⋯ menu, which the head keeps) and
 * kept, the number of the tabs that the head shows.
 */
export function fitHead(head) {
  // The toggles stand with the lead and the head gap after them in every stage that holds them (docs/spec/plugins.md#tab-overlays).
  const toggles = head.overlaysWidth > 0 ? head.overlaysWidth + head.gap : 0;
  const stage = foldStage(head, head.lead + toggles);
  if (toggles === 0 || stage.fit !== "ham") return { ...stage, overlays: "bar" };
  // The grab width of the tab and ⋯ do not fit beside the toggles, so the toggles fold into the menu before the tab drops.
  const { fit } = foldStage(head, head.lead);
  if (fit === "ham") return { fit: "ham", tools: "all", overlays: "menu", kept: 0 };
  return { fit: "one", tools: "all", overlays: "menu", kept: Math.min(1, head.tabWidths.length) };
}

/** The stage of the tabs and of the tools of a head whose elements before the tabs take lead. */
function foldStage(head, lead) {
  const inner = head.width - head.paddingLeft - head.paddingRight - (lead + head.gap);
  const whole = head.tabWidths.reduce((n, w) => n + w, 0) + Math.max(0, head.tabWidths.length - 1) * head.tabGap;
  const withTools = inner - head.toolsWidth - head.gap;
  const withKept = inner - head.moreWidth - head.keptWidth - head.gap;
  const withMore = inner - head.moreWidth - head.gap;
  const widest = Math.max(0, ...head.tabWidths);
  const count = head.tabWidths.length;
  if (withTools >= whole) return { fit: "strip", tools: "bar", kept: count };
  // The widest tabs stand for the kept ones, so the number is the same whichever tabs the head keeps: each kept tab takes a tab gap after
  // it, the last one the gap before the chip.
  const wide = [...head.tabWidths].sort((a, b) => b - a);
  for (let kept = count - 1, sum = wide.slice(0, kept).reduce((n, w) => n + w, 0); kept >= 1; sum -= wide[kept - 1], kept -= 1) {
    if (sum + kept * head.tabGap + head.tabMoreWidth <= withTools) return { fit: "some", tools: "bar", kept };
  }
  const one = Math.min(1, count);
  if (withTools >= widest) return { fit: "one", tools: "bar", kept: one };
  if (withKept >= Math.min(widest, head.minTab)) return { fit: "one", tools: "menu", kept: one };
  if (withMore >= Math.min(widest, head.grab)) return { fit: "one", tools: "all", kept: one };
  return { fit: "ham", tools: "all", kept: 0 };
}

/**
 * The tabs that a head shows and its chip +N (docs/spec/example-model.md#card-tabs), from the tabs of the card in their order, each
 * {id, activity}, the id of the active tab, and the stage fit and the number kept that fitHead returns. The head shows the first kept
 * tabs, or, when the active tab is not among them, the first kept - 1 and the active tab, in their order. Returns shown, the ids of those
 * tabs, and more, null outside the stage some and otherwise {count, alert}: the number of the other tabs and whether one of them has the
 * activity attention, which marks the chip with the warn outline.
 */
export function tabRow(tabs, active, fit, kept) {
  const at = tabs.findIndex((tab) => tab.id === active);
  // A head of the stage ham shows no tab; an active tab among the first kept ones keeps them as they are.
  const shown = kept === 0 ? [] : at < kept ? tabs.slice(0, kept) : [...tabs.slice(0, kept - 1), tabs[at]];
  if (fit !== "some") return { shown: shown.map((tab) => tab.id), more: null };
  const folded = tabs.filter((tab) => !shown.includes(tab));
  return { shown: shown.map((tab) => tab.id), more: { count: folded.length, alert: folded.some((tab) => tab.activity === "attention") } };
}

/**
 * The index in the tab list at which a tab dropped at the point x of a tab strip joins it (docs/spec/groups.md#target-search), from the
 * tabs of the strip in their order, each {id, drawn} with drawn its box {left, width} or null for a tab that the chip +N folds, and the id
 * of the moving tab, which the index leaves out: the place of the first drawn tab whose middle lies at or after x, or the end of the list
 * when no drawn tab does, so a point after the drawn tabs places the tab after the folded tabs as well, as the tab list shows its order.
 */
export function stripIndex(tabs, tab, x) {
  const others = tabs.filter((other) => other.id !== tab);
  for (const [index, other] of others.entries()) {
    if (other.drawn !== null && other.drawn.left + other.drawn.width / 2 >= x) return index;
  }
  return others.length;
}

/**
 * The width of the elements that lead a card head before its tabs: the accent dot (card-head-dot), the head gap after it and the leading
 * button (card-button), as cardHead draws them (docs/spec/groups.md#minimum-size).
 */
export function headLead(metrics) {
  return metricLength(metrics, "card-head-dot") + metricLength(metrics, "card-head-gap") + metricLength(metrics, "card-button");
}

/**
 * The smallest width of a content card whose active tab keeps the grab width of its title in the menu stage, which is the rule of
 * docs/spec/groups.md#minimum-size: the two card borders, the two head paddings, the lead (the accent dot, its gap and the leading
 * button), the gap after it, the gap before ⋯,
 * ⋯ and the title grab width (tab-grab-w). fitHead keeps the title when inner - moreWidth - gap reaches grab, and inner is the width
 * less the paddings and lead + gap, so the sum below is the width at which the fold keeps that title. borders are the border widths of
 * the themes, and the widest one is taken so the minimum holds for every theme. Each metric is a length of the declaration.
 */
export function minimumCardWidth(metrics, borders) {
  if (borders.length === 0 || borders.some((width) => !Number.isFinite(width))) throw new Error("theme border widths must be lengths");
  const border = Math.max(...borders);
  const length = (name) => metricLength(metrics, name);
  return 2 * border + 2 * length("card-head-pad") + headLead(metrics) + 2 * length("card-head-gap") + length("card-button") + length("tab-grab-w");
}

function metricLength(metrics, name) {
  const value = parseFloat(metrics[name]);
  if (!Number.isFinite(value)) throw new Error(`chrome metric ${name} is not a length: ${JSON.stringify(metrics[name])}`);
  return value;
}

