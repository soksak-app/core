// The items of the tab context menu come from the pickerItem component spec; a pick runs its declared command.

// A tab with either reason can never be unloaded, so it has no memory item.
const NEVER = new Set(["undeclared", "background"]);

/** The tab menu entries whose capability and memory data apply to the tab. */
export function tabMenuItems(tab, reasons, presentations = []) {
  const items = [];
  if (!reasons.some((reason) => NEVER.has(reason))) {
    const kept = reasons.includes("kept");
    items.push({ key: "keep", expose: "core.tab.menu-keep", name: "메모리에 유지", mark: "", svg: "", active: kept,
      command: "core.tab.keep", params: { tab, keep: !kept } });
  }
  if (presentations.includes("layer")) {
    items.push({ key: "layer", expose: "core.tab.menu-layer", name: "레이어로", mark: "", svg: "", active: false,
      command: "core.layer.place", params: { tab } });
  }
  return items;
}
