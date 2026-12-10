// The edge buttons of the window sides (docs/spec/external-sidebars.md#sidebar-head-and-edge). A side that is hidden and has a choice shows
// its button, the plus icon and the side name, at its edge while the pointer is over the content area of the stage: the edge and its button
// are the generated sidebarEdge and sidebarEdgeButton. The button runs the side switch with the value true.
import { bind } from "./commands.js";
import { sidebarEdgeButtonElement, sidebarEdgeElement, sidebarEdgePlace } from "./components-sidebar.js";

const LABELS = { left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" };

/**
 * Adds one edge per side to stage, the content area of the stage. appliedPatch(side, value) gives the scope of the applied value of side,
 * links() gives the settings links and value(side) the applied value of side. draw(hidden) shows the edges that apply: a hidden side with a
 * choice, and no edge while hidden is true (the project home or the settings tab in front). An edge that does not apply has display none,
 * as the generated edge is a flex box that the hidden attribute would not hide.
 */
export function createSidebarEdges(stage, { appliedPatch, links, value }) {
  const doc = stage.ownerDocument;
  const edges = Object.keys(LABELS).map((side) => {
    const edge = sidebarEdgePlace(sidebarEdgeElement(doc, { side }), { side });
    const button = sidebarEdgeButtonElement(doc, { name: "core.sidebar.edge", label: LABELS[side], icon: "plus", item: side, side });
    bind(button, "core.settings.change", () => ({ key: side, value: true, scope: appliedPatch(side, true).scope }));
    edge.append(button);
    return edge;
  });
  stage.append(...edges);
  return {
    draw(hidden) {
      for (const edge of edges) {
        const side = edge.dataset.side;
        const choice = links().some((link) => link.place === side || link.place === `window-${side}`);
        edge.style.display = [hidden, value(side), !choice].some(Boolean) ? "none" : "";
      }
    },
  };
}
