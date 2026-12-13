// The styles of the components of the regions sidebar, status-bar, space-row, project-column and title-bar at the default theme, the
// tables of notes/regions-bars.md (F2190). region-styles.mjs reads them until the component specs state the same CSS.

/** The regions whose components stand in STYLES. */
export const REGIONS = ["sidebar", "status-bar", "space-row", "project-column", "title-bar"];

const inset = (top, right, bottom, left) => ({ position: "absolute", top, right, bottom, left });
const pad = (top, right, bottom, left) => ({ "padding-top": top, "padding-right": right, "padding-bottom": bottom, "padding-left": left });
const gap = (n) => ({ "column-gap": n, "row-gap": n });
const col = { "flex-direction": "column" }, mid = { "align-items": "center" }, fix = { "flex-shrink": 0 }, gone = { display: "none" };
const cut = { "flex-shrink": 1, "min-width": 0 };
const grow = { "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0 };
const OPPOSITE = { left: "right", right: "left", top: "bottom", bottom: "top" };
const chip = { ...mid, ...gap(6), ...fix, "max-width": 220 };
const act = { width: 24, height: 22, ...fix };
/** The styles of each component: (props, holder, holder of the holder) => the CSS properties that differ from those of every node. */
export const STYLES = {
  // sidebar
  sidebarWindow: () => ({ ...col, ...grow, "min-width": 0, "min-height": 0, "border-top-width": 1, "border-right-width": 1, "border-bottom-width": 1, "border-left-width": 1 }),
  sidebarHead: () => ({ ...mid, ...fix, ...gap(6), height: 28, ...pad(0, 10, 0, 10) }),
  sidebarHeadOrder: () => fix, sidebarHeadTitle: () => cut, sidebarHeadLayout: () => fix,
  statusSpacer: () => ({ ...grow }),
  sidebarFoldHold: (p) => (p.hovered ? fix : gone), sidebarFold: () => fix,
  sidebarSet: (p, up) => ({ ...(p.horizontalList ? {} : col), "flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto", "min-height": 0, "min-width": 0, "overflow-y": "scroll",
    ...(up?.kind === "sidebarCard" ? { [`margin-${OPPOSITE[up.props.side]}`]: 6, ...(up.props.folded ? gone : {}) } : {}) }),
  sidebarTabStrip: () => ({ "flex-wrap": "wrap", ...gap(4), "margin-bottom": 6, ...fix }), sidebarTab: () => fix,
  sidebarSection: (p, up) => (p.hidden ? gone : up.props.horizontalList ? { ...col, ...grow, "min-width": 0 }
    : p.fill ? { ...col, "flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto" } : { ...col, "flex-grow": 0, "flex-shrink": 1, "flex-basis": "auto", "min-height": 0 }),
  sidebarSectionHeader: () => ({ ...mid, ...fix, ...gap(6), height: 24, ...pad(6, 8, 2, 8) }), sidebarSectionName: () => cut,
  sidebarSectionBody: (p, up, far) => (far.props.horizontalList ? { ...grow, "min-height": 0 } : up.props.fill ? { ...grow, "min-height": 32 }
    : { "flex-grow": 0, "flex-shrink": 1, "flex-basis": p.height, "min-height": 0 }),
  sidebarNoSet: () => fix,
  sidebarCard: (p) => ({ ...col, [`border-${OPPOSITE[p.side]}-width`]: 1 }),
  sidebarGrip: ({ side }) => (side === "left" || side === "right" ? { ...inset(0, side === "left" ? 0 : "auto", 0, side === "left" ? "auto" : 0), width: 6, "max-width": "100%" }
    : { ...inset(side === "top" ? "auto" : 0, 0, side === "top" ? 0 : "auto", 0), height: 6, "max-height": "100%" }),
  sidebarEdge: ({ side, hovered }) => ({ ...mid, "justify-content": "center", ...(hovered ? {} : gone), ...(side === "left" || side === "right"
    ? { ...inset("30%", side === "left" ? "auto" : 2, "30%", side === "left" ? 2 : "auto"), width: 22 } : { ...inset(side === "top" ? 2 : "auto", "30%", side === "top" ? "auto" : 2, "30%"), height: 22 }) }),
  sidebarEdgeButton: () => fix,
  // status-bar
  statusBar: () => ({ ...mid, ...gap(14), height: 24, ...pad(0, 10, 0, 10), "border-top-width": 1 }),
  statusButton: () => fix, statusText: (p) => (p.cut ? cut : fix), statusWaiting: () => fix,
  statusLayer: () => ({ ...mid, ...gap(14), ...fix, "align-self": "stretch" }),
  statusLayerIcon: () => ({ ...fix, "align-self": "stretch" }), statusFold: () => ({ ...fix, "align-self": "stretch" }), activityIcon: () => fix,
  // tabs
  barTabs: (p) => (p.place === "column" ? { ...col, ...gap(4), "flex-shrink": 1, "min-height": 0, "overflow-y": "scroll" }
    : { ...mid, ...gap(4), "flex-shrink": 1, "min-width": 0, "align-self": "stretch", "overflow-x": "scroll" }),
  barTabName: (p) => ({ "flex-shrink": 1, "min-width": p.place === "column" ? 0 : 24 }), tabRenameField: (p) => ({ ...fix, height: 26, width: p.fill ? "100%" : 180 }),
  spaceRow: () => ({ ...mid, ...gap(4), height: 31, ...pad(0, 8, 0, 8), "border-bottom-width": 1 }),
  spaceTab: () => ({ ...chip, "flex-shrink": 1, height: 22, ...pad(0, 10, 0, 10) }), spaceTabClose: () => fix,
  chromeBarAdd: (p) => ({ ...fix, height: p.place === "space" ? 22 : 24 }),
  projectColumn: (p) => ({ ...col, ...gap(4), width: 64, ...pad(5, 5, 5, 5), [`border-${OPPOSITE[p.place]}-width`]: 1 }),
  projectRow: () => ({ ...mid, ...gap(4), height: 35, ...pad(0, 5, 0, 5), "border-top-width": 1 }),
  projectTab: () => ({ ...chip, "flex-shrink": 1, height: 24, ...pad(0, 10, 0, 10) }), projectTabClose: () => fix,
  projectColumnTab: () => ({ ...chip, height: 36, ...pad(0, 4, 0, 4), "justify-content": "center" }), projectColumnTabClose: () => inset(2, 2, "auto", "auto"),
  // title-bar
  chromeBar: (p) => ({ ...mid, ...gap(12), height: p.height, ...pad(0, 8, 0, 12 + p.controls), "border-bottom-width": 1 }),
  chromeBrand: () => ({ ...fix, "margin-right": 2 }),
  // The tabs ask for the room of the smallest tab, the gap and the add button. The chip gives up its name before they go below it.
  projectTabs: () => ({ ...mid, ...gap(4), ...grow, "flex-basis": 88, "min-width": 0, height: 36 }),
  chromeSettingsChip: () => ({ ...mid, "flex-shrink": 10000, "padding-right": 2, "border-top-width": 1, "border-right-width": 1, "border-bottom-width": 1, "border-left-width": 1 }),
  chromeSettingsChipOpen: () => ({ "flex-shrink": 1, "min-width": 46, height: 24 }), chromeSettingsChipClose: () => ({ ...fix, width: 20, height: 20 }),
  chromeTools: () => ({ ...mid, ...gap(2), ...fix }),
  chromeAct: () => act, chromeSwitch: () => act, chromeBell: () => ({ ...act, "margin-left": 2 }),
  chromeToolSeparator: () => ({ ...fix, width: 1, height: 16, "margin-left": 4, "margin-right": 4 }),
  chromeBellCount: () => ({ ...inset(-3, -3, "auto", "auto"), height: 14, "min-width": 14 }),
};
