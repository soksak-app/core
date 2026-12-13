// The styles of the components of the regions home, work-empty, work-area, plane, card, group and document at the default theme, the tables of notes/regions-work.md (F2190).
// region-styles.mjs reads them until the component specs state the same CSS.
import { STYLES as BARS } from "./bars.mjs";

/** The regions whose components stand in STYLES. */
export const REGIONS = ["home", "work-empty", "work-area", "plane", "card", "group", "document"];

const pad = (top, right, bottom, left) => ({ "padding-top": top, "padding-right": right, "padding-bottom": bottom, "padding-left": left });
const line = { "border-top-width": 1, "border-right-width": 1, "border-bottom-width": 1, "border-left-width": 1 };
const gap = (n) => ({ "column-gap": n, "row-gap": n });
const col = { "flex-direction": "column" }, mid = { "align-items": "center" }, fix = { "flex-shrink": 0 }, full = { width: "100%" };
const cut = { "flex-shrink": 1, "min-width": 0 };
const grow = { "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0 };
const row = (p) => ({ ...mid, ...fix, ...gap(12), "min-height": 48, ...pad(7, 8, 7, 12), ...(p.separated ? { "border-top-width": 1 } : {}) });
// A region that fills its place in another region; alone it is the root.
const inBody = (up) => (up === undefined ? {} : { ...grow, "min-height": 0 });
/** A leaf has the size that its case gives for its whole box, so no leaf states its padding or its border here. The styles of each component: (props, holder, holder of the holder) => the CSS properties that differ from those of every node. */
export const STYLES = {
  // the column, the space row and the window sidebar stand inside the work area
  ...BARS,
  // home
  homeScreen: (p, up) => ({ ...inBody(up), ...col, "overflow-y": "scroll" }),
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
  workEmptyState: (p, up) => ({ ...inBody(up), "flex-direction": "column-reverse", ...gap(10), "flex-wrap": "wrap", "align-content": "flex-start", "justify-content": "center" }),
  workEmptyAction: () => ({ ...fix, ...full, "justify-content": "center" }),
  workEmptyLine: () => ({ ...fix, ...full, "margin-bottom": 13 }),
  workPlaceholder: (p, up) => ({ ...inBody(up), ...col, ...mid, ...gap(10), "justify-content": "center" }), workPlaceholderLine: () => ({ ...fix, "margin-bottom": 13 }),
  cardButton: () => fix,
  // work-area
  workArea: (p, up) => inBody(up), workScreen: () => ({ ...col, ...grow }),
  // At the seam the stage lies on the line of the bar above, below and at the side of the column.
  planeStage: (p) => ({ ...grow, "min-height": 0, ...line, ...pad(p.inset, p.inset, p.inset, p.inset),
    ...(p.seam ? { "margin-top": -1, "margin-bottom": -1, ...(p.place === "left" || p.place === "right" ? { [`margin-${p.place}`]: -1 } : {}) } : {}) }),
  Seat: () => ({ ...grow, "min-height": 0 }),
  // plane
  planeGutter: () => grow,
  planeSeat: (p) => ({ position: "absolute", left: p.left, top: p.top, width: p.width, height: p.height }),
  planeRule: () => grow, planeRail: () => grow, planeDivider: () => grow, planeDropPreview: () => grow,
  // card
  cardFrame: (p, up) => ({ ...col, ...(up === undefined ? {} : grow), ...(p.seam ? {} : line) }),
  // A card lower than both rows takes from each in proportion to its height.
  cardHead: () => ({ ...mid, ...gap(8), "flex-basis": 28, "min-height": 0, ...pad(0, 10, 0, 10), "border-bottom-width": 1 }), cardHeadDot: () => ({ ...fix, width: 6, height: 6 }),
  cardHeadButton: () => fix, cardTabStrip: () => ({ ...mid, ...gap(3), ...grow, "align-self": "stretch", "overflow-x": "scroll" }),
  cardTab: (p) => (p.hidden ? { display: "none" } : { ...mid, ...gap(4), ...(p.shrink ? cut : fix), "max-width": 200, ...pad(3, 7, 3, 7) }), cardTabName: () => cut, cardTabClose: () => fix,
  cardOverlayRow: (p) => (p.hidden ? { display: "none" } : { ...mid, ...gap(1), ...fix }), controlsOverlayToggle: () => fix,
  cardToolRow: (p) => (p.hidden ? { display: "none" } : { ...mid, ...gap(1), ...pad(1, 1, 1, 1), ...line, ...fix }), cardToolPair: () => ({ ...mid, ...gap(1), ...pad(1, 1, 1, 1), ...line, ...fix }),
  cardMiddle: () => ({ "flex-grow": 1, "flex-shrink": 1, "flex-basis": 22, "min-height": 0 }), cardColumn: () => ({ ...col, ...grow }),
  cardSideColumn: (p) => ({ ...fix, width: p.width }), cardSideRow: (p) => ({ ...fix, height: p.height }),
  sidebarCard: (p, up) => ({ ...BARS.sidebarCard(p, up), ...(up === undefined ? {} : grow) }),
  cardBody: () => ({ ...grow, "min-height": 0 }),
  cardStatus: () => ({ ...mid, "flex-basis": 22, "min-height": 0, ...pad(0, 8, 0, 8), "border-top-width": 1 }), cardStatusText: () => cut,
  cardSurfaceStatus: () => ({ ...mid, ...fix, ...gap(4), "margin-right": 6 }), cardSurfaceMark: () => fix, cardLineHold: () => ({ ...fix, ...full }),
  // group
  groupCard: (p, up) => ({ ...col, ...(up === undefined ? {} : grow) }), groupHead: (p) => ({ ...mid, ...fix, ...gap(8), height: 28, ...pad(0, p.seam ? 10 : 11, 0, p.seam ? 10 : 11), "border-bottom-width": 1 }),
  groupName: () => grow, controlsSegmented: () => fix,
  tabRenameField: (p, up) => (up?.kind === "groupHead" ? { ...grow, height: 26 } : BARS.tabRenameField(p, up)),
  // The gap after the icon is half the text size and not the gap of its holder.
  activityIcon: (p, up) => ({ ...fix, ...(up?.kind === "groupHead" ? { "margin-right": -2.5 } : up?.kind === "cardTab" ? { "margin-right": 1.5 } : {}) }),
  // document
  documentRoot: () => col, appBackground: () => ({ position: "absolute", top: 0, right: 0, bottom: 0, left: 0 }),
  chromeBar: (p) => ({ ...BARS.chromeBar(p), ...fix }), statusBar: () => ({ ...BARS.statusBar(), ...fix }),
};
