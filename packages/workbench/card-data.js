// The values of a card that the layout reads: the order of its tabs, its active tab, its text size and the tab name whose width the head
// measures. The shared layout cases of docs/spec/cases/layout/tabs.json state them, and the Go layout model of packages/workbench-mygo meets
// the same cases, so both workbenches order and select tabs alike.

// default: the fixed left and right sidebar cards have null data, so they have no surface tab.
export const tabsOf = (card) => card?.data?.tabs ?? [];
export const activeTab = (card) => tabsOf(card).find((t) => t.id === card.data.activeId);
/** Whether the tab is the tab of a layer, which its card holds but neither selects nor draws (docs/spec/plugins.md#layers). */
export const isLayerTab = (tab) => tab?.layer !== undefined;
/** The tabs that the card draws: its tabs without the tabs of its layers, in their order (docs/spec/plugins.md#layers). */
export const drawnTabsOf = (card) => tabsOf(card).filter((t) => !isLayerTab(t));
/** The notice target {card, tab, plugin, label} of a tab id among the cards, or null when no card holds the tab; the label is the title of the tab's layout entry (docs/spec/notifications.md#card-status-line). */
export function noticeTargetIn(cards, tabId) {
  const card = cards.find((c) => tabsOf(c).some((t) => t.id === tabId));
  const tab = card ? tabsOf(card).find((t) => t.id === tabId) : undefined;
  return tab ? { card: card.id, tab: tab.id, plugin: tab.plugin, label: tab.title } : null;
}
// default: a card that was never resized shows its text at the factor 1.
export const cardTextSize = (card) => card?.data?.textSize ?? 1;

/** Takes a tab out of the card. The others keep their order, and the active tab stays until settleActiveTab. */
export function removeTab(card, tabId) {
  card.data.tabs = tabsOf(card).filter((t) => t.id !== tabId);
}

/** Puts a tab at the end of the card and makes it the active tab. */
export function appendTab(card, tab) {
  card.data.tabs.push(tab);
  card.data.activeId = tab.id;
}

/** Selects the first tab that the card draws when the active tab has left the card or became the tab of a layer. */
export function settleActiveTab(card) {
  if (drawnTabsOf(card).some((t) => t.id === card.data?.activeId)) return;
  // default: a card with no drawn tab left has no active tab (null).
  if (card.data) card.data.activeId = drawnTabsOf(card)[0]?.id ?? null;
}

/** The name on a tab: the title that its surface reported, or the title of its layout entry, with a dot before a modified tab. */
export function tabName(tab, reported, modified) {
  // default: a tab whose surface reported no title shows the title of its layout entry.
  return `${modified ? "● " : ""}${reported ?? tab.title}`;
}

/**
 * The members of a tab that the layout of the window description and core.grid report (docs/spec/exposure.md#window-snapshot):
 * {tab, plugin, title, active, params}, where title is the name the tab shows without the mark of a modified tab, active tells whether
 * the tab is the active tab of its card, and params are the stored parameters or null.
 */
export function tabDescription(card, tabId, reported) {
  const tab = tabsOf(card).find((t) => t.id === tabId);
  if (!tab) throw new Error(`tab ${tabId} is not in card ${card.id}`);
  return recordDescription(tab, card.data.activeId === tab.id, reported);
}

/** The description of the tab of a layer without a home, which no card selects (docs/spec/plugins.md#layers). */
export const looseTabDescription = (tab, reported) => recordDescription(tab, false, reported);

// default: a tab stored without params has the params null.
const recordDescription = (tab, active, reported) => ({ tab: tab.id, plugin: tab.plugin, title: tabName(tab, reported, false), active,
  // default: a tab stored without params has its params null.
  params: tab.params ?? null });
