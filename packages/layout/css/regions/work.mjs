// The styles of the components of the regions home, work-empty, work-area and plane at the default theme, the tables of notes/regions-work.md (F2190).
// region-styles.mjs reads them until the component specs state the same CSS.
import { STYLES as BARS } from "./bars.mjs";

/** The regions whose components stand in STYLES. */
export const REGIONS = ["home", "work-empty", "plane"];

const pad = (top, right, bottom, left) => ({ "padding-top": top, "padding-right": right, "padding-bottom": bottom, "padding-left": left });
const line = { "border-top-width": 1, "border-right-width": 1, "border-bottom-width": 1, "border-left-width": 1 };
const gap = (n) => ({ "column-gap": n, "row-gap": n });
const col = { "flex-direction": "column" }, mid = { "align-items": "center" }, fix = { "flex-shrink": 0 }, full = { width: "100%" };
const cut = { "flex-shrink": 1, "min-width": 0 };
const grow = { "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0 };
const row = (p) => ({ ...mid, ...fix, ...gap(12), "min-height": 48, ...pad(7, 8, 7, 12), ...(p.separated ? { "border-top-width": 1 } : {}) });
/** A leaf has the size that its case gives for its whole box, so no leaf states its padding or its border here. The styles of each component: (props, holder, holder of the holder) => the CSS properties that differ from those of every node. */
export const STYLES = {
  // the column, the space row and the window sidebar stand inside the work area
  ...BARS,
  sidebarWindow: (p, up) => ({ ...BARS.sidebarWindow(p, up), ...(up === undefined ? {} : grow) }),
  // home
  homeScreen: () => ({ ...col, "overflow-y": "scroll" }),
  homePad: () => ({ ...col, ...mid, ...fix, ...full, ...pad(48, 24, 28, 24) }),
  homePanel: () => ({ ...col, ...fix, ...full, ...gap(12), "max-width": 660 }),
  homeBrand: () => ({ ...mid, ...fix, ...gap(10), "margin-bottom": 6 }), homeLogo: () => fix, homeQuestion: () => cut,
  homeSearchBox: () => ({ ...mid, ...fix, ...full, ...gap(10), height: 46, ...pad(0, 11, 0, 13), ...line }),
  homeSearchIcon: () => fix, homeSearchField: () => grow,
  controlsSearchKey: () => ({ ...mid, ...fix, height: 18, ...pad(0, 4, 0, 4), ...line }), controlsSearchKeyText: () => fix,
  homeActions: () => ({ ...fix, ...gap(6), "flex-wrap": "wrap" }), homeActionButton: () => ({ ...fix, height: 32 }),
  homeList: () => ({ ...col, ...fix, ...line }),
  homeGroupTitle: () => fix,
  homeRow: row, homeRowConfirm: row, projectMark: () => ({ ...fix, width: 28, height: 28 }),
  homeRowMain: () => ({ ...col, ...grow }),
  homeRowName: () => ({ ...cut, ...mid, ...gap(6), "align-self": "flex-start" }), controlsBadge: () => ({ ...fix }),
  homeRowPath: () => cut, homeRowMissing: () => cut,
  homeRowMeta: () => ({ ...col, ...fix, "align-items": "flex-end" }), homeRowMetaLine: () => fix,
  homeRowActions: () => ({ ...fix, ...gap(2) }), homeRowPin: () => fix, homeRowRemove: () => fix,
  homeRowQuestion: () => ({ ...cut, "flex-grow": 1 }), homeRowConfirmButtons: () => ({ ...fix, ...gap(6) }),
  controlsButton: (p) => ({ ...fix, height: p.size === "sm" ? 24 : 28 }),
  homeEntry: () => ({ ...mid, ...fix, ...full, ...gap(10), ...pad(18, 14, 18, 14) }), homeEntryHint: () => fix, homeEntryValue: () => cut, homeNoResults: () => ({ ...fix, ...full }), homeCloneProgress: () => ({ ...fix, ...full }),
  homeFoot: () => ({ ...mid, ...fix, ...gap(14), ...pad(2, 4, 2, 4), "flex-wrap": "wrap" }), homeFootKey: () => ({ ...mid, ...fix, ...gap(4) }),
  homeFootCap: () => fix, homeFootLabel: () => fix,
  // work-empty
  workEmptyState: () => ({ "flex-direction": "column-reverse", ...gap(10), "flex-wrap": "wrap", "align-content": "flex-start", "justify-content": "center" }),
  workEmptyAction: () => ({ ...fix, ...full, "justify-content": "center" }),
  workEmptyLine: () => ({ ...fix, ...full, "margin-bottom": 13 }),
  workPlaceholder: () => ({ ...col, ...mid, ...gap(10), "justify-content": "center" }), workPlaceholderLine: () => ({ ...fix, "margin-bottom": 13 }),
  cardButton: () => fix,
  // work-area
  workArea: () => ({}), workScreen: () => ({ ...col, ...grow }),
  // At the seam the stage lies on the line of the bar above, below and at the side of the column.
  planeStage: (p) => ({ ...grow, "min-height": 0, ...line, ...pad(p.inset, p.inset, p.inset, p.inset),
    ...(p.seam ? { "margin-top": -1, "margin-bottom": -1, ...(p.place === "left" || p.place === "right" ? { [`margin-${p.place}`]: -1 } : {}) } : {}) }),
  Seat: () => ({ ...grow, "min-height": 0 }),
  // plane
  planeGutter: () => grow,
  planeSeat: (p) => ({ position: "absolute", left: p.left, top: p.top, width: p.width, height: p.height }),
  planeRule: () => grow, planeRail: () => grow, planeDivider: () => grow, planeDropPreview: () => grow,
};
