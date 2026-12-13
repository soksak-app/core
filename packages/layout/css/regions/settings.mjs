// The layout of the components of the settings regions in the form of the field layout of a component spec (F2190): CSS properties without
// shorthands whose values are numbers, keywords, percentages and names of lengths. region-styles.mjs reads it until the specs state it.
//
// layout: the component. modifiers: the layout while a prop has its value. first, between: the first child of a holder, each later child of
// this one. below: the layout in a container narrower than a length, the wider length first. parts: the boxes between the component and its
// children, each with its key; {slot} is the place of the children of that slot.

/** The regions whose components stand in STYLES. settings-row and settings-accounts are drawn inside settings-rows and alone. */
export const REGIONS = ["settings-frame", "settings-rows", "settings-row", "settings-look", "settings-plugins", "settings-accounts", "setup"];

/** The layout of each component. */
export const STYLES = {
  Row: {"layout": {"align-items": "center", "row-gap": "u-3", "column-gap": "u-3"}},
  cardHeadDot: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "u-3", "height": "u-3"}},
  controlsAppliedMark: {
    "layout": {"align-items": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "padding-top": 0, "padding-right": "set-badge-pad", "padding-bottom": 0, "padding-left": "set-badge-pad", "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0, "height": "set-badge-h"},
    "parts": [{"key": "label", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}],
  },
  controlsBadge: {
    "layout": {"align-items": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "row-gap": "u-2", "column-gap": "u-2", "padding-top": 0, "padding-right": "set-badge-pad", "padding-bottom": 0, "padding-left": "set-badge-pad", "height": "set-badge-h", "justify-content": "center"},
    "modifiers": [{"prop": "chip", "layout": {"height": "set-chip-badge-h", "padding-top": 0, "padding-right": "set-chip-badge-pad", "padding-bottom": 0, "padding-left": "set-chip-badge-pad"}}],
    "parts": [{"key": "icon"}, {"key": "text", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}],
  },
  controlsBox: {
    "layout": {"flex-direction": "column", "overflow-x": "hidden", "overflow-y": "hidden", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
    "between": {"border-top-width": "bw"},
  },
  controlsButton: {
    "layout": {"align-items": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "row-gap": "u-3", "column-gap": "u-3", "padding-top": 0, "padding-right": "set-btn-pad", "padding-bottom": 0, "padding-left": "set-btn-pad", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw", "height": "field-h", "justify-content": "center"},
    "modifiers": [{"prop": "size", "value": "sm", "layout": {"height": "button-sm-h", "padding-top": 0, "padding-right": "set-btn-sm-pad", "padding-bottom": 0, "padding-left": "set-btn-sm-pad"}}, {"prop": "iconOnly", "layout": {"padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "aspect-ratio": 1}}],
    "parts": [{"key": "icon"}, {"key": "label", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}],
  },
  controlsCaption: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  controlsChip: {
    "layout": {"align-items": "center", "row-gap": "set-chip-gap", "column-gap": "set-chip-gap", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "height": "set-chip-h", "padding-top": 0, "padding-right": "u-4", "padding-bottom": 0, "padding-left": "u-4", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
    "modifiers": [{"prop": "removable", "layout": {"padding-right": "set-chip-rm-pad"}}],
  },
  controlsChipRemove: {
    "layout": {"align-items": "center", "justify-content": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-chip-x", "height": "set-chip-x", "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0},
  },
  controlsChipText: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  controlsFolder: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "flex-wrap": "wrap", "width": "100%"},
  },
  controlsHelpIcon: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-menu-icon", "height": "set-menu-icon"}},
  controlsHelpLine: {
    "layout": {"display": "none", "align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "margin-top": "u-2", "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
    "modifiers": [{"prop": "shown", "layout": {"display": "flex"}}],
  },
  controlsHelpText: {},
  controlsKeyBox: {
    "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "padding-top": 0, "padding-right": "u-2", "padding-bottom": 0, "padding-left": "u-2", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsKeyItem: {"layout": {"align-items": "center"}},
  controlsKeyLine: {
    "layout": {"column-gap": "set-keys-gap-x", "row-gap": "set-keys-gap-y", "flex-wrap": "wrap", "margin-top": "u-4", "margin-right": 0, "margin-bottom": 0, "margin-left": 0, "width": "100%"},
  },
  controlsKeyText: {},
  controlsNumber: {
    "layout": {"align-items": "stretch", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "overflow-x": "hidden", "overflow-y": "hidden", "height": "field-h", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsPath: {"modifiers": [{"prop": "elide", "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}}]},
  controlsRowDescription: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  controlsRowName: {"layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}},
  controlsSearchBox: {
    "layout": {"align-items": "center", "row-gap": "u-3", "column-gap": "u-3", "height": "field-h", "padding-top": 0, "padding-right": "u-3", "padding-bottom": 0, "padding-left": "u-4", "width": "100%", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsSearchField: {"layout": {"width": "100%", "min-width": 0, "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0}},
  controlsSearchIcon: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-menu-icon", "height": "set-menu-icon"}},
  controlsSearchKey: {
    "layout": {"align-items": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "height": "set-kbd-h", "padding-top": 0, "padding-right": "u-2", "padding-bottom": 0, "padding-left": "u-2", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsSearchKeyText: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  controlsSectionDescription: {
    "layout": {"padding-top": 0, "padding-right": 0, "padding-bottom": "set-grp-d-gap", "padding-left": "set-grp-indent", "max-width": "w-reading", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  controlsSectionTitle: {
    "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden", "padding-top": 0, "padding-right": 0, "padding-bottom": "set-grp-t-gap", "padding-left": "set-grp-indent", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  controlsSegmented: {
    "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "row-gap": "set-seg-pad", "column-gap": "set-seg-pad", "height": "field-h", "padding-top": "set-seg-pad", "padding-right": "set-seg-pad", "padding-bottom": "set-seg-pad", "padding-left": "set-seg-pad", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsSelect: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "width": "100%", "height": "field-h", "padding-top": 0, "padding-right": "u-4", "padding-bottom": 0, "padding-left": "set-input-pad", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsSlider: {"layout": {"align-items": "center", "row-gap": "set-slider-gap", "column-gap": "set-slider-gap", "width": "100%", "min-width": 0}},
  controlsSliderRange: {
    "layout": {"flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto", "min-width": "set-range-min-w", "height": "set-range-h", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  controlsSliderUnit: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  controlsSliderValue: {
    "layout": {"padding-top": 0, "padding-right": "u-1", "padding-bottom": 0, "padding-left": "u-3", "width": "100%", "min-width": 0, "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0},
  },
  controlsSliderValueBox: {
    "layout": {"align-items": "center", "row-gap": "u-1", "column-gap": "u-1", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "height": "field-h", "padding-top": 0, "padding-right": "u-4", "padding-bottom": 0, "padding-left": 0, "width": "w-number-box", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsStepButton: {
    "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "w-step", "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0, "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0},
  },
  controlsStepRule: {"layout": {"align-items": "stretch", "border-left-width": "bw"}},
  controlsStepUnit: {"layout": {"align-items": "center", "border-right-width": "bw"}},
  controlsStepUnitText: {
    "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "padding-top": 0, "padding-right": "u-4", "padding-bottom": 0, "padding-left": "set-unit-in-pad-start"},
  },
  controlsStepValue: {
    "layout": {"padding-top": 0, "padding-right": "u-1", "padding-bottom": 0, "padding-left": "u-1", "width": "w-step-number", "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0},
  },
  controlsTextBox: {"layout": {"flex-direction": "column", "width": "100%"}},
  controlsTextInput: {
    "layout": {"height": "field-h", "padding-top": 0, "padding-right": "set-input-pad", "padding-bottom": 0, "padding-left": "set-input-pad", "width": "100%", "min-width": 0, "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  controlsToggle: {
    "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-toggle-w", "height": "set-toggle-h", "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0},
  },
  projectMark: {"layout": {"padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "width": "mark", "height": "mark"}},
  settingsAccount: {"layout": {"flex-direction": "column", "row-gap": "u-4", "column-gap": "u-4", "width": "100%"}},
  settingsAccountButtons: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "flex-wrap": "wrap"}},
  settingsAccountHead: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "flex-wrap": "wrap"}},
  settingsAccountKey: {"layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "width": "100%"}},
  settingsAccountKind: {"layout": {"width": "set-account-kind-w", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsAccountKindBox: {"layout": {"flex-direction": "column", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-account-kind-w"}},
  settingsAccountList: {"layout": {"flex-direction": "column", "width": "100%"}},
  settingsAccountModel: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "width": "100%"}},
  settingsAccountModels: {"layout": {"flex-direction": "column", "align-items": "flex-start", "row-gap": "u-2", "column-gap": "u-2", "width": "100%"}},
  settingsAccountName: {},
  settingsAccountNew: {"layout": {"flex-direction": "column", "align-items": "flex-start", "row-gap": "u-4", "column-gap": "u-4", "width": "100%"}},
  settingsBackLink: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "margin-top": 0, "margin-right": 0, "margin-bottom": "set-back-space", "margin-left": 0, "padding-top": "set-back-pad-y", "padding-right": 0, "padding-bottom": "set-back-pad-y", "padding-left": 0, "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0},
    "parts": [{"key": "icon"}, {"key": "label", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}],
  },
  settingsBody: {
    "layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto", "min-width": 0, "min-height": 0, "padding-top": "u-8", "padding-right": "set-pad-x", "padding-bottom": "set-pane-pad-b", "padding-left": "set-pad-x", "overflow-x": "scroll", "overflow-y": "scroll"},
  },
  settingsBrowseBox: {
    "layout": {"align-items": "center", "justify-content": "space-between", "row-gap": "set-browse-card-gap", "column-gap": "set-browse-card-gap", "padding-top": "set-browse-card-pad-y", "padding-right": "set-browse-card-pad-x", "padding-bottom": "set-browse-card-pad-y", "padding-left": "set-browse-card-pad-x", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  settingsBrowseCard: {
    "layout": {"flex-direction": "column", "padding-top": "set-browse-card-mt", "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "width": "100%"},
  },
  settingsBrowseCategory: {"layout": {"flex-wrap": "wrap", "row-gap": "set-browse-cats-gap", "column-gap": "set-browse-cats-gap"}},
  settingsBrowseColumn: {"layout": {"flex-direction": "column", "row-gap": "u-6", "column-gap": "u-6", "width": "100%"}},
  settingsBrowseCount: {"layout": {"margin-left": "auto"}},
  settingsBrowseHead: {"layout": {"flex-direction": "column", "row-gap": "u-4", "column-gap": "u-4"}},
  settingsBrowseHide: {"layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4"}},
  settingsBrowseHideText: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsBrowseSearch: {
    "layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": "set-browse-search-min", "min-width": 0, "min-height": 0},
  },
  settingsBrowseSort: {"layout": {"flex-direction": "column", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-browse-sort-w"}},
  settingsBrowseSub: {"layout": {"align-items": "center", "row-gap": "set-browse-sub-gap", "column-gap": "set-browse-sub-gap", "flex-wrap": "wrap"}},
  settingsBrowseText: {"layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0}},
  settingsBrowseTitle: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsBrowseTop: {"layout": {"align-items": "center", "row-gap": "set-browse-top-gap", "column-gap": "set-browse-top-gap", "flex-wrap": "wrap"}},
  settingsChips: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "flex-wrap": "wrap"}},
  settingsFoot: {
    "layout": {"align-items": "center", "justify-content": "space-between", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "height": "set-foot-h", "padding-top": 0, "padding-right": "u-8", "padding-bottom": 0, "padding-left": "u-8", "width": "100%", "border-top-width": "bw"},
  },
  settingsFootLine: {"layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsFootOk: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-menu-icon", "height": "set-menu-icon"}},
  settingsFootSaved: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsHeadFolder: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsHeadScope: {"layout": {"flex-direction": "column", "align-items": "flex-start", "min-width": 0}},
  settingsHeadText: {"layout": {"flex-direction": "column", "align-items": "flex-start", "min-width": 0}},
  settingsMain: {"layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0, "height": "100%"}},
  settingsMenu: {
    "layout": {"flex-direction": "column", "row-gap": "set-menu-gap", "column-gap": "set-menu-gap", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "padding-top": "set-menu-pad-y", "padding-right": "set-menu-pad-x", "padding-bottom": "set-menu-pad-y", "padding-left": "set-menu-pad-x", "width": "set-menu-w", "border-right-width": "bw", "height": "100%", "min-height": 0, "overflow-x": "scroll", "overflow-y": "scroll"},
  },
  settingsMenuCount: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsMenuDot: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "u-3", "height": "u-3"}},
  settingsMenuItem: {
    "layout": {"align-items": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "row-gap": "u-4", "column-gap": "u-4", "padding-top": 0, "padding-right": "u-4", "padding-bottom": 0, "padding-left": "set-menu-item-pad-start", "width": "100%", "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0, "height": "set-menu-item-h"},
    "parts": [{"key": "icon"}, {"key": "label", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}, {"key": "end", "layout": {"align-items": "center", "margin-left": "auto"}, "parts": [{"slot": "children"}]}],
  },
  settingsMenuLabel: {
    "layout": {"padding-top": "u-6", "padding-right": "set-menu-item-pad-start", "padding-bottom": "u-2", "padding-left": "set-menu-item-pad-start", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  settingsOrderList: {
    "layout": {"flex-direction": "column", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0, "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "overflow-x": "hidden", "overflow-y": "hidden", "width": "100%", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  settingsOrderRow: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "height": "set-order-row-h", "padding-top": 0, "padding-right": "set-order-pad-end", "padding-bottom": 0, "padding-left": "set-order-pad-start", "width": "100%", "border-top-width": "bw"},
    "first": {"border-top-width": 0},
    "parts": [{"key": "n", "layout": {"width": "set-order-n", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"key": "number", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "100%"}}]}, {"key": "name", "layout": {"min-width": 0, "align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"key": "label", "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}}, {"slot": "marks"}]}, {"key": "moves", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"key": "moves", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"slot": "moves"}]}]}, {"slot": "children"}],
  },
  settingsPageDescription: {
    "layout": {"padding-top": "set-head-desc-gap", "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  settingsPageHead: {
    "layout": {"align-items": "flex-start", "justify-content": "space-between", "row-gap": "u-8", "column-gap": "u-8", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "flex-wrap": "wrap", "padding-top": "u-8", "padding-right": "set-pad-x", "padding-bottom": "set-head-pad-b", "padding-left": "set-pad-x", "border-bottom-width": "bw"},
  },
  settingsPageTitle: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsPluginAbout: {
    "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  settingsPluginActions: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-control-w"},
  },
  settingsPluginHead: {"layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0}},
  settingsPluginLab: {
    "layout": {"align-items": "center", "row-gap": "set-plugin-lab-gap", "column-gap": "set-plugin-lab-gap", "flex-wrap": "wrap", "min-height": "set-plugin-lab-min-h"},
  },
  settingsPluginList: {"layout": {"flex-direction": "column", "width": "100%"}, "between": {"border-top-width": "bw"}},
  settingsPluginMeta: {
    "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden", "padding-top": "set-plugin-meta-gap", "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  settingsPluginName: {
    "layout": {"align-items": "center", "border-top-width": 0, "border-right-width": 0, "border-bottom-width": 0, "border-left-width": 0, "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0},
    "parts": [{"key": "label", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}],
  },
  settingsPluginNeed: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2"}},
  settingsPluginNeedName: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsPluginNeeds: {"layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-wrap": "wrap"}},
  settingsPluginOperation: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsPluginPage: {"layout": {"flex-direction": "column", "width": "100%"}},
  settingsPluginPreviewRow: {
    "layout": {"align-items": "center", "row-gap": "set-plugin-row-gap", "column-gap": "set-plugin-row-gap", "padding-top": "set-plugin-row-pad-y", "padding-right": "set-plugin-row-pad-x", "padding-bottom": "set-plugin-row-pad-y", "padding-left": "set-plugin-row-pad-x", "width": "100%"},
    "below": [{"width": "bp-row-narrow", "layout": {"flex-direction": "column", "align-items": "stretch", "row-gap": "u-2", "column-gap": "u-2"}}],
    "parts": [{"key": "lead", "layout": {"min-width": 0, "align-items": "center", "row-gap": "set-lead-gap", "column-gap": "set-lead-gap", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"key": "lead", "layout": {"min-width": 0, "align-items": "center", "row-gap": "set-lead-gap", "column-gap": "set-lead-gap", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"slot": "lead"}]}], "below": [{"width": "bp-row-narrow", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}]}, {"slot": "children"}],
  },
  settingsPluginRemoval: {"layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4"}},
  settingsPluginRow: {
    "layout": {"align-items": "center", "row-gap": "set-plugin-row-gap", "column-gap": "set-plugin-row-gap", "padding-top": "set-plugin-row-pad-y", "padding-right": "set-plugin-row-pad-x", "padding-bottom": "set-plugin-row-pad-y", "padding-left": "set-plugin-row-pad-x", "width": "100%"},
    "below": [{"width": "bp-row-narrow", "layout": {"flex-direction": "column", "align-items": "stretch", "row-gap": "u-2", "column-gap": "u-2"}}],
    "parts": [{"key": "lead", "layout": {"min-width": 0, "align-items": "center", "row-gap": "set-plugin-lead-gap", "column-gap": "set-plugin-lead-gap", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"key": "lead", "layout": {"min-width": 0, "align-items": "center", "row-gap": "set-plugin-lead-gap", "column-gap": "set-plugin-lead-gap", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"slot": "lead"}]}], "below": [{"width": "bp-row-narrow", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}]}, {"slot": "children"}],
  },
  settingsPluginSections: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "flex-wrap": "wrap"}},
  settingsPluginTool: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-wrap": "wrap", "padding-top": 0, "padding-right": 0, "padding-bottom": "u-6", "padding-left": 0, "width": "100%"},
  },
  settingsPluginWarn: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2"}},
  settingsPluginWarnMark: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-menu-icon", "height": "set-menu-icon"}},
  settingsPluginWarnText: {"layout": {"margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0}},
  settingsPreview: {
    "layout": {"row-gap": "gutter", "column-gap": "gutter", "height": "set-preview-height", "padding-top": "gutter", "padding-right": "gutter", "padding-bottom": "gutter", "padding-left": "gutter", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  settingsPreviewBody: {
    "layout": {"overflow-x": "hidden", "overflow-y": "hidden", "padding-top": "set-preview-pad-y", "padding-right": "u-6", "padding-bottom": "set-preview-pad-y", "padding-left": "u-6", "flex-direction": "column"},
  },
  settingsPreviewCard: {
    "layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0, "overflow-x": "hidden", "overflow-y": "hidden", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  settingsPreviewHead: {
    "layout": {"align-items": "center", "row-gap": "card-head-gap", "column-gap": "card-head-gap", "height": "head-h", "padding-top": 0, "padding-right": "card-head-pad", "padding-bottom": 0, "padding-left": "card-head-pad", "border-bottom-width": "bw"},
  },
  settingsPreviewLine: {},
  settingsPreviewName: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsPreviewSpan: {},
  settingsRow: {
    "layout": {"align-items": "center", "row-gap": "set-row-gap", "column-gap": "set-row-gap", "min-height": "set-row-h", "padding-top": "set-row-pad-y", "padding-right": "set-row-pad-x", "padding-bottom": "set-row-pad-y", "padding-left": "set-row-pad-x", "width": "100%"},
    "modifiers": [{"prop": "sub", "layout": {"padding-left": "set-row-sub-pad"}}],
    "below": [{"width": "bp-row-narrow", "layout": {"row-gap": "u-6", "column-gap": "u-6", "padding-top": "u-2", "padding-right": "u-6", "padding-bottom": "u-2", "padding-left": "u-6", "min-height": 0}}, {"width": "bp-row-stack", "layout": {"flex-direction": "column", "align-items": "stretch", "row-gap": "u-2", "column-gap": "u-2", "padding-top": "u-4", "padding-right": "u-6", "padding-bottom": "u-4", "padding-left": "u-6"}}],
    "parts": [{"key": "label", "layout": {"flex-direction": "column", "row-gap": "u-2", "column-gap": "u-2", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0}, "parts": [{"key": "label", "layout": {"flex-direction": "column", "row-gap": "u-2", "column-gap": "u-2", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0}, "parts": [{"slot": "label"}]}], "below": [{"width": "bp-row-narrow", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "max-width": {"share": "set-row-label-max"}}}, {"width": "bp-row-stack", "layout": {"max-width": "none"}}]}, {"key": "control", "layout": {"width": "set-control-w", "align-items": "center", "justify-content": "flex-end", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "flex-wrap": "wrap"}, "parts": [{"key": "control", "layout": {"width": "set-control-w", "align-items": "center", "justify-content": "flex-end", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "flex-wrap": "wrap"}, "parts": [{"slot": "control"}]}], "below": [{"width": "bp-row-narrow", "layout": {"justify-content": "flex-start", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": "field-h"}}, {"width": "bp-row-stack", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "100%", "min-height": 0}}]}, {"slot": "children"}],
  },
  settingsRowBranch: {"layout": {"flex-direction": "column", "width": "100%"}},
  settingsRowPad: {
    "layout": {"flex-direction": "column", "padding-top": "set-row-pad-y", "padding-right": "set-row-pad-x", "padding-bottom": "set-row-pad-y", "padding-left": "set-row-pad-x", "width": "100%"},
    "modifiers": [{"prop": "sub", "layout": {"padding-left": "set-row-sub-pad"}}],
    "below": [{"width": "bp-row-narrow", "layout": {"padding-top": "u-2", "padding-right": "u-6", "padding-bottom": "u-2", "padding-left": "u-6"}}, {"width": "bp-row-stack", "layout": {"padding-top": "u-4", "padding-right": "u-6", "padding-bottom": "u-4", "padding-left": "u-6"}}],
  },
  settingsRowWide: {
    "layout": {"flex-direction": "column", "row-gap": "u-4", "column-gap": "u-4", "min-height": "set-row-h", "padding-top": "set-row-pad-y", "padding-right": "set-row-pad-x", "padding-bottom": "set-row-pad-y", "padding-left": "set-row-pad-x", "width": "100%"},
    "modifiers": [{"prop": "sub", "layout": {"padding-left": "set-row-sub-pad"}}],
    "below": [{"width": "bp-row-narrow", "layout": {"row-gap": "u-2", "column-gap": "u-2", "padding-top": "u-2", "padding-right": "u-6", "padding-bottom": "u-2", "padding-left": "u-6", "min-height": 0}}, {"width": "bp-row-stack", "layout": {"padding-top": "u-4", "padding-right": "u-6", "padding-bottom": "u-4", "padding-left": "u-6"}}],
    "parts": [{"key": "label", "layout": {"flex-direction": "column", "row-gap": "u-2", "column-gap": "u-2"}, "parts": [{"key": "label", "layout": {"flex-direction": "column", "row-gap": "u-2", "column-gap": "u-2"}, "parts": [{"slot": "label"}]}]}, {"key": "control", "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-wrap": "wrap"}, "parts": [{"key": "main", "layout": {"flex-direction": "column", "width": "100%"}, "parts": [{"key": "control", "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-wrap": "wrap"}, "parts": [{"slot": "control"}]}]}, {"slot": "marks"}]}, {"slot": "children"}],
  },
  settingsSearchCrumb: {
    "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  settingsSection: {"layout": {"flex-direction": "column", "margin-top": 0, "margin-right": 0, "margin-bottom": "set-grp-gap", "margin-left": 0, "width": "100%"}},
  settingsSectionNote: {
    "layout": {"padding-top": "set-desc-after-gap", "padding-right": 0, "padding-bottom": "set-grp-d-gap", "padding-left": "set-grp-indent", "max-width": "w-reading", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0},
  },
  settingsSetActions: {"layout": {"align-items": "center", "row-gap": "u-2", "column-gap": "u-2", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsSetBody: {
    "layout": {"flex-direction": "column", "row-gap": "set-card-line-gap", "column-gap": "set-card-line-gap", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0},
  },
  settingsSetCard: {
    "layout": {"align-items": "center", "row-gap": "set-card-gap", "column-gap": "set-card-gap", "padding-top": "set-card-pad-y", "padding-right": "set-card-pad-x", "padding-bottom": "set-card-pad-y", "padding-left": "set-card-pad-x", "width": "100%", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  settingsSetConfirm: {"layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4"}},
  settingsSetEditor: {
    "layout": {"flex-direction": "column", "row-gap": "u-4", "column-gap": "u-4", "padding-top": "u-6", "padding-right": "u-6", "padding-bottom": "u-6", "padding-left": "u-6", "width": "100%", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  settingsSetEditorLabel: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-label-w"}},
  settingsSetEditorLine: {"layout": {"align-items": "center", "row-gap": "u-6", "column-gap": "u-6", "width": "100%"}},
  settingsSetEditorName: {},
  settingsSetEditorSections: {"layout": {"flex-direction": "column", "row-gap": "u-2", "column-gap": "u-2"}},
  settingsSetEditorValue: {"layout": {"flex-direction": "column", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0}},
  settingsSetHead: {"layout": {"align-items": "center", "row-gap": "set-card-name-gap", "column-gap": "set-card-name-gap", "flex-wrap": "wrap"}},
  settingsSetList: {"layout": {"flex-direction": "column", "row-gap": "u-4", "column-gap": "u-4", "width": "100%"}},
  settingsSetNew: {"layout": {"align-items": "center"}},
  settingsSetTitle: {},
  settingsSideList: {
    "layout": {"flex-direction": "column", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0, "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "width": "100%"},
    "between": {"border-top-width": "bw"},
  },
  settingsSideMoves: {"layout": {"align-items": "center", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsSideNote: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}},
  settingsSideRow: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "min-height": "set-side-row-min-h", "padding-top": "set-side-pad-y", "padding-right": "set-side-pad-end", "padding-bottom": "set-side-pad-y", "padding-left": "set-side-pad-start", "width": "100%"},
    "parts": [{"key": "n", "layout": {"width": "set-side-n", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"key": "number", "layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}}]}, {"key": "name", "layout": {"width": "set-side-name-w", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"key": "label", "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}}]}, {"key": "spare", "layout": {"min-width": 0, "align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"slot": "marks"}]}, {"key": "controls", "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"key": "controls", "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"slot": "controls"}]}]}, {"slot": "children"}],
  },
  settingsSideSelect: {"layout": {"flex-direction": "column", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-order-select-w"}},
  settingsStatusList: {
    "layout": {"flex-direction": "column", "margin-top": 0, "margin-right": 0, "margin-bottom": 0, "margin-left": 0, "padding-top": 0, "padding-right": 0, "padding-bottom": 0, "padding-left": 0, "overflow-x": "hidden", "overflow-y": "hidden", "width": "100%", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
    "between": {"border-top-width": "bw"},
  },
  settingsStatusRow: {
    "layout": {"align-items": "center", "row-gap": "set-slider-gap", "column-gap": "set-slider-gap", "padding-top": "set-status-pad-y", "padding-right": "set-input-pad", "padding-bottom": "set-status-pad-y", "padding-left": "set-input-pad", "width": "100%"},
    "parts": [{"key": "badge", "layout": {"width": "set-status-badge-w", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"key": "badge", "layout": {"width": "set-status-badge-w", "flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto"}, "parts": [{"slot": "badge"}]}]}, {"key": "body", "layout": {"flex-direction": "column", "min-width": 0, "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0}, "parts": [{"key": "title", "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}}, {"key": "path", "layout": {"min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}}]}, {"slot": "children"}],
  },
  settingsTab: {
    "layout": {"overflow-x": "hidden", "overflow-y": "hidden", "width": "100%", "flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto", "min-width": 0, "min-height": 0, "height": "100%"},
    "modifiers": [{"prop": "hidden", "layout": {"display": "none"}}],
  },
  settingsThemeCard: {
    "layout": {"flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "min-height": 0, "border-top-width": "theme-box-border", "border-right-width": "theme-box-border", "border-bottom-width": "theme-box-border", "border-left-width": "theme-box-border", "height": "100%"},
  },
  settingsThemeDot: {"layout": {"position": "absolute", "bottom": "theme-dot-inset", "right": "theme-dot-inset", "height": "theme-dot", "width": "theme-dot"}},
  settingsThemeGrid: {
    "layout": {"display": "grid", "grid-template-columns": "repeat(auto-fill, minmax(theme-swatch-min-w, 1fr))", "row-gap": "theme-grid-gap", "column-gap": "theme-grid-gap", "padding-top": 0, "padding-right": 0, "padding-bottom": "theme-grid-margin", "padding-left": 0, "width": "100%"},
  },
  settingsThemePreview: {
    "layout": {"row-gap": "theme-pair-gap", "column-gap": "theme-pair-gap", "overflow-x": "hidden", "overflow-y": "hidden", "height": "theme-box-h", "padding-top": "theme-pair-inset", "padding-right": "theme-pair-inset", "padding-bottom": "theme-pair-inset", "padding-left": "theme-pair-left", "width": "100%", "border-top-width": "theme-box-border", "border-right-width": "theme-box-border", "border-bottom-width": "theme-box-border", "border-left-width": "theme-box-border"},
  },
  settingsThemeRail: {"layout": {"position": "absolute", "top": 0, "left": 0, "width": "theme-rail-w", "height": "100%"}},
  settingsThemeSwatch: {
    "layout": {"flex-direction": "column", "align-items": "center", "row-gap": "theme-swatch-gap", "column-gap": "theme-swatch-gap", "padding-top": "theme-swatch-pad", "padding-right": "theme-swatch-pad", "padding-bottom": "theme-swatch-pad", "padding-left": "theme-swatch-pad", "width": "100%", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
    "parts": [{"key": "children", "layout": {"flex-direction": "column", "align-self": "stretch"}, "parts": [{"slot": "children"}]}, {"key": "label"}],
  },
  settingsToolFill: {"layout": {"flex-grow": 1, "flex-shrink": 1, "flex-basis": "auto"}},
  settingsToolSearch: {"layout": {"flex-grow": 0, "flex-shrink": 0, "flex-basis": "auto", "width": "set-tool-search-w"}},
  setupStatus: {"layout": {"flex-direction": "column"}},
  setupSummary: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "flex-wrap": "wrap", "margin-top": 0, "margin-right": 0, "margin-bottom": "set-actions-margin", "margin-left": 0},
  },
  toastUndo: {
    "layout": {"align-items": "center", "row-gap": "u-4", "column-gap": "u-4", "height": "set-toast-h", "padding-top": 0, "padding-right": "u-2", "padding-bottom": 0, "padding-left": "set-toast-pad-l", "border-top-width": "bw", "border-right-width": "bw", "border-bottom-width": "bw", "border-left-width": "bw"},
  },
  toastUndoText: {"layout": {"flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-width": 0, "overflow-x": "hidden", "overflow-y": "hidden"}},
};
