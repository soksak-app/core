// The fold stage of a card head (docs/spec/example-model.md#card-tabs). The shared layout cases of docs/spec/cases/layout/head.json state
// it, and the Go layout model of packages/workbench-mygo meets the same cases, so both workbenches fold a head at the same widths.

import { scaleProperties } from "./scale.js";

/**
 * The stage of the tabs, of the tools and of the overlay toggles of a card head, from its measured widths.
 *
 * The head folds in this order: the other tabs, the tools into the ⋯ menu beside the kept tools down to the minimum width of the title,
 * the kept tools into the menu down to the grab width of the title, the overlay toggles into the menu, then the title. The first stage
 * whose condition holds is used. head gives the width of the head, its paddingLeft and paddingRight, the width of the elements that lead
 * it (lead), the width of the row of the overlay toggles of the shown tab (overlaysWidth, 0 without one), the gap between its elements,
 * the width of its tools (toolsWidth), of its ⋯ button (moreWidth) and of the tools that the menu stage keeps beside ⋯ with their gaps,
 * the fullscreen toggle and the leader mark (keptWidth), the widths of its tabs (tabWidths) and the gap between them (tabGap), and the
 * chrome metrics tab-peek-w (peek: the spare width beside the widest tab that keeps every tab), tab-min-w (minTab: the width under which
 * the kept tools fold) and tab-grab-w (grab: the width under which the active tab drops). Each condition takes the widest tab in place of
 * the active tab, so the stage is the same whichever tab is active (docs/spec/example-model.md#card-tabs). Returns fit (strip: every tab,
 * one: the active tab, ham: no tab), tools (bar, menu: ⋯ with the kept tools, all: ⋯ alone) and overlays (bar: the toggles stand in the
 * head with the lead, menu: they fold into the ⋯ menu, which the head keeps) and choices (bar: the choices of an owned group, of width
 * choicesWidth, stand after the name with the lead; menu: they fold into the ⋯ menu before the toggles, when the grab width of the name
 * and ⋯ no longer fit beside them).
 */
export function fitHead(head) {
  // The toggles stand with the lead and the head gap after them in every stage that holds them (docs/spec/plugins.md#tab-overlays).
  const toggles = head.overlaysWidth > 0 ? head.overlaysWidth + head.gap : 0;
  // The choices of an owned group stand after the name with the head gap, counted with the lead (docs/spec/groups.md#owned-groups).
  // default: a head of no owned group measures no choices, so they take no width.
  const choices = (head.choicesWidth ?? 0) > 0 ? head.choicesWidth + head.gap : 0;
  const stage = foldStage(head, head.lead + choices + toggles);
  if ((toggles === 0 && choices === 0) || stage.fit !== "ham") return { ...stage, overlays: "bar", choices: "bar" };
  // The grab width of the name and ⋯ do not fit beside the choices, so the choices fold into the ⋯ menu first.
  if (choices > 0) {
    const rest = foldStage(head, head.lead + toggles);
    if (toggles === 0 || rest.fit !== "ham") return { fit: rest.fit === "ham" ? "ham" : "one", tools: "all", overlays: "bar", choices: "menu" };
  }
  // The grab width of the tab and ⋯ do not fit beside the toggles, so the toggles fold into the menu before the tab drops.
  const { fit } = foldStage(head, head.lead);
  return { fit: fit === "ham" ? "ham" : "one", tools: "all", overlays: "menu", choices: choices > 0 ? "menu" : "bar" };
}

/** The stage of the tabs and of the tools of a head whose elements before the tabs take lead. */
function foldStage(head, lead) {
  const inner = head.width - head.paddingLeft - head.paddingRight - (lead + head.gap);
  const whole = head.tabWidths.reduce((n, w) => n + w, 0) + Math.max(0, head.tabWidths.length - 1) * head.tabGap;
  const withTools = inner - head.toolsWidth - head.gap;
  const withKept = inner - head.moreWidth - head.keptWidth - head.gap;
  const withMore = inner - head.moreWidth - head.gap;
  const widest = Math.max(0, ...head.tabWidths);
  if (withTools >= Math.min(whole, widest + head.peek)) return { fit: "strip", tools: "bar" };
  if (withTools >= widest) return { fit: "one", tools: "bar" };
  if (withKept >= Math.min(widest, head.minTab)) return { fit: "one", tools: "menu" };
  if (withMore >= Math.min(widest, head.grab)) return { fit: "one", tools: "all" };
  return { fit: "ham", tools: "all" };
}

/** The diameter of the accent dot of a card head: the step u-3 of cardHeadDot in docs/spec/components/card.json. */
const HEAD_DOT = parseFloat(scaleProperties()["u-3"]);

/**
 * The width of the elements that lead a card head before its tabs: the accent dot (cardHeadDot, the step u-3), the head gap after it and
 * the leading button (card-button), as cardHead draws them (docs/spec/groups.md#minimum-size).
 */
export function headLead(metrics) {
  return HEAD_DOT + metricLength(metrics, "card-head-gap") + metricLength(metrics, "card-button");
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

