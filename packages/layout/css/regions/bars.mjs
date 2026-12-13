// The regions sidebar, status-bar, space-row, project-column and title-bar (notes/regions-bars.md, F2190): their styles are the field css of
// the component specs. A section of a sidebar follows the direction of its set, which its node reads once the tool draws a Region in its state.
import { specStyles } from "../spec-styles.mjs";

/** The regions whose components stand in STYLES. */
export const REGIONS = ["sidebar", "status-bar", "space-row", "project-column", "title-bar"];

const col = { "flex-direction": "column" }, gone = { display: "none" };
const grow = { "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0 };
/** The styles of each component: (props, holder, holder of the holder) => the CSS properties that differ from those of every node. */
export const STYLES = {
  ...specStyles(REGIONS),
  sidebarSection: (p, up) => (p.hidden ? gone : up.props.horizontalList ? { ...col, ...grow, "min-width": 0 }
    : p.fill ? { ...col, "flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto" } : { ...col, "flex-grow": 0, "flex-shrink": 1, "flex-basis": "auto", "min-height": 0 }),
  sidebarSectionBody: (p, up, far) => (far.props.horizontalList ? { ...grow, "min-height": 0 } : up.props.fill ? { ...grow, "min-height": 32 }
    : { "flex-grow": 0, "flex-shrink": 1, "flex-basis": p.height, "min-height": 0 }),
};
