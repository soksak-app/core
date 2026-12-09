package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"maps"
	"math"
	"slices"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/egoist/mygo/ui"

	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The shell of the native workbench: the chrome bar, the project home, the spaces and the cards of a project. It holds the state of one
// window. Every change runs in a step of the main thread: the binder presses in the step of the frame, a command of the endpoint in
// a step of Post, and an answer of the host in the later step of Calls (docs/spec/hosts.md#workbench).

// tints are the colors of new projects, as packages/workbench/library.js holds them.
var tints = []string{"#ffb36b", "#7fe3b0", "#7db4ff", "#e08bd8", "#f2d16b"}

// ShellOptions is what a shell needs from its window.
type ShellOptions struct {
	// Now is the clock of the window.
	Now      func() time.Time
	Declared *Declarations
	Calls    *Calls
	// Environment is the text of the environment declaration of the application.
	Environment []byte
	// Invalidate asks for a frame.
	Invalidate func()
	// FirstScreen tells the window that the start shows its first screen: the project home or the project of the window, or the failure
	// of the start. The window keeps the last frame of the previous workbench until then (docs/spec/native-host.md#page-start).
	FirstScreen func()
	// OnScreen runs run in a step of the main thread once the window went on the screen with the first screen, or at once when it did.
	// The start reports the window ready only then, so a ready window is one that the screen shows (docs/spec/native-host.md#page-start).
	OnScreen func(run func())
	// Backdrop sets the color of the window behind its content, which a surface without a background of its own shows.
	Backdrop func(color string) error
	// Post runs a task as a later step of the main thread.
	Post func(task func())
	// After runs run once in a step of the main thread after milliseconds and returns what cancels it, the timer of the spec host that
	// draws the elapsed texts again; without it they draw at the frames that other events ask for.
	After func(milliseconds int64, run func()) (cancel func())
	// Report writes a failure of the event writer to the application log.
	Report func(line string)
	// Reload starts the workbench of the window again.
	Reload func()
	// Detaching returns the surfaces of the window whose image detach is pending, which a start of the workbench holds.
	Detaching func() []string
	// ReduceMotion returns the reduced motion override of the window, or nil for the platform value. A nil function reads the platform
	// value only.
	ReduceMotion func() *bool
	// Project is the project that the address of the window names, and "" without one.
	Project string
	// Library is the project that the `library` address parameter of the window names as the one to return to, and "" without one (F1149-1).
	Library string
	// Located names the project that the window shows from now on, "" when it shows none, and held the project that the project home
	// returns to, "" when it shows a project or holds none.
	Located func(shown, held string)
	// Elements are the elements of the window, which the element requests answer from.
	Elements Elements
	// Element returns the surface host and the key view of the surface id, for its native view element.
	Element func(id string) (surface, key uintptr, ok bool)
	// OpenLayout opens the surface layout transaction of the window for the frame being drawn, before the frame sets the frames of
	// the surface hosts, and returns its ticket, or 0 while a layout transaction holds the frames of the window
	// (docs/spec/hosts.md#native-views).
	OpenLayout func() (uint64, error)
	// Installed is the document of the installed plugins.
	Installed []byte
	// Window reads the state of the window that core.window.workbench states.
	Window func() (WindowView, error)
	// Tabs returns the ports of the file commands, the memory saver, the tab stores and the background sessions of the shell. Without it
	// they are not registered.
	Tabs func(shell *Shell) TabPorts
	// Name is the identifier of the window in windows.list, which the errors of the layout operations name
	// (docs/spec/cli.md#acting-on-a-layout).
	Name string
	// Random is the source of the random bytes of new identifiers, the random source of the system in the application; a test gives a
	// source whose bytes repeat an identifier.
	Random io.Reader
}

// WindowView is the state of a window that core.window.workbench states.
type WindowView struct {
	// Visible is false while the window is minimized or not shown.
	Visible bool
	// Scale is the backing scale, and Width and Height are the content size in points.
	Scale, Width, Height float64
}

// environmentGrid is the grid of a new space of the environment declaration: the root node of its slicing tree, whose card nodes declare
// their tabs (docs/spec/groups.md#storage).
type environmentGrid struct {
	Root json.RawMessage `json:"root"`
}

// lineBox returns the height of a line of text of size at the line height multiple, as the text of the fork lays it out and as
// a line box of WebKit is: the whole points of size × multiple (17.4 is a line of 17).
func lineBox(size, multiple float32) float32 {
	return float32(math.Floor(float64(size*multiple) + 1e-3))
}

// metrics are the chrome metrics that the shell draws with.
type metrics struct {
	// The project column (.project-column of packages/workbench).
	space1, space2, space3, space4,
	fieldPadY,
	lineHeight, lineHeightTight, projectColumnW, projectColumnGap, projectColumnPad, projectTabH, projectTabPad, projectTabXInset, projectTabAddH,
	statusbarText, barTabRootPad, barTabRootW, barTabRootH, dropBorder, dropBand, dropBandMargin, groupFocusFade, tabDraggingOpacity, brandLogoAtBase, chromeH, chromeRowH, spaceGap, spacePad, chromeGap, statusbarPad, statusbarGap, barGap, barXPad, barXOpacity, textControlAtBase, textCaptionAtBase, chipMix, chipHoverMix, chipOnMix, projectTabMix float32
	projectChipH, projectChipPad               float32
	spaceStripPad, spaceStripPadY, spaceTabPad float32
	// sidebarEdgeW is the strip width of a hidden side's edge; sidebarEdgeInset is its gap from the window side; sidebarEdgeOffset is the
	// share of the window length left out at each end of a left, right, top or bottom edge (design: .edge, docs/design/settings-projects-plugins.html).
	sidebarEdgeW, sidebarEdgeInset, sidebarEdgeOffset float32
	barTabAtBase                                      float32
	sidebarSectionAtBase                              float32
	sidebarSectionLine                                float32
	sidebarSectionMt                                  float32
	sidebarSectionMb                                  float32
	barTabFont                                        string
	barTabRadius                                      float32

	// The width of the project home column, at most home-w (docs/design/settings-projects-plugins.html, .ln-in).
	homeW, homeConfirmMix float32

	// The padding of the project home column: the top, the sides and the bottom (docs/design/settings-projects-plugins.html, .ln-in).
	homePadTop, homePadX, homePadBottom float32

	// The radius of the project list of the home (docs/design/settings-projects-plugins.html, .ln-list).
	homeListR                                                                                                          float32
	homeRowPadY, homeRowMinH                                                                                           float32
	homeSearchH, homeSearchR, homeSearchText, homeSearchIcon, homeSearchPadStart, homeSearchPadEnd, homeSearchGap      float32
	homeBrandGap, homeBrandBelow, homeBrandMark, homeNameGap, homeRaGap, homeNameText, setText, setTextHelp, setTextXs float32
	// The two gaps of a key line (set-keys-gap-x and set-keys-gap-y), and the height, the padding and the gap of a choice row (set-row-h,
	// set-row-pad-x, set-row-pad-y and set-row-gap), which the generated controlsKeyLine and controlsChoiceRow read.
	setKeysGapX, setKeysGapY, setRowH, setRowPadX, setRowPadY, setRowGap float32
	// The gap of the actions of the debug list and the space below them (.dbg-card__actions), and the width of an action column of
	// a debug file row (.dbg-row__acts), the gap and the least height of a debug file row (.dbg-row).
	setActionsGap, setActionsMargin, dbgActW, dbgRowGap, dbgRowH float32
	// The space above the debug card in its layer and the declared shadow of the card, which the generated debugScrim and debugCard read
	// (set-card-top, set-card-shadow-y and set-card-shadow-blur; set-card-shadow-opacity is a chrome number).
	setCardTop, setCardShadowY, setCardShadowBlur float32
	// The height, the gap and the side padding of the head of the debug card (.set-card__head).
	setCardHeadH, setCardHeadGap, setCardHeadPadEnd, setCardHeadPadStart float32
	homeGroupPadTop, homeGroupPadX, homeGroupPadBottom, homeGroupWeight  float32
	homeEmptyPadY, homeEmptyPadX, homeEmptyGap, homeActsGap, homeActsH   float32
	// The launcher footer: the gap between its key pairs, its padding, and the radius, padding and gap of each key chip (.ln-foot, kbd).
	homeFootGap, homeFootPadY, homeFootPadX, homeKbdR, homeKbdPadX, homeKbdGap float32

	// The square, the corner radius, and the saturation and lightness of the hue of a mark (docs/design/settings-projects-plugins.html, .p-ic and pIcon).
	markSize, markRadius, markSaturation, markLightness float32
	// The colour of the letter of a mark (mark-fg) and its size (set-text-sm), which the size setting does not change.
	markFg    string
	setTextSm float32
	// The padding of a button of the component set and of its small size, and the opacity of a disabled button (set-btn-pad,
	// set-btn-sm-pad and set-disabled-opacity), which the generated controlsButton reads.
	setBtnPad, setBtnSmPad, setDisabledOpacity float32
	// The gap between the items of the head of the sidebar (sidebar-head-gap), which the generated sidebarHead reads.
	sidebarHeadGap float32
	// The lengths of a range of the spec in the chrome metrics of the Slider of the settings, which a generated range reads
	// (docs/spec/host-parity.md#components-from-one-spec): the height, the radius and the least width of its track, the diameter of its thumb and the
	// ring inside the edge of the thumb (set-range-h, set-range-r, set-range-min-w, set-range-thumb and set-range-thumb-ring).
	setRangeH, setRangeR, setRangeMinW, setRangeThumb, setRangeThumbRing float32
	// The gap between the range and the value box of a Slider (set-slider-gap), which the generated controlsSlider reads.
	setSliderGap float32
	// The lengths of the Segmented of the component set, which the generated controlsSegmented reads
	// (docs/spec/components/controls.json): the padding and the gap of its box, its height and radius, and the radius, the side
	// padding, the gap before the label and the icon of a segment. The close control of the settings chip (.tchip-x) reads the radius
	// and the icon size too.
	setSegPad, fieldH, setR, setRIn, setSegBPad, setSegBGap, setMenuIcon float32
	// The undo toast of the settings foot (toastUndo of the spec): its height and its start padding.
	setToastH, setToastPadL float32
	// The chip of the component set and its remove button, which the generated controlsChip and controlsChipRemove read
	// (docs/spec/components/controls.json): the height, the gap, the end padding of a removable chip and the side of its button.
	setChipH, setChipGap, setChipRmPad, setChipX float32
	// The line of a sub row in the box of its section, which the generated settingsRowBranch reads (docs/spec/components/settings.json):
	// its paddings and the start, the width and the corner of its branch line.
	setRowPadY, setRowPadX, setRowSubPad, setRowSubBranchX, setRowSubBranchW, setRowSubBranchR float32
	// The lengths of the Select of the component set, which the generated controlsSelect reads (docs/spec/components/controls.json): the
	// start padding of its box, the radius, the most height, the gap from the box, the room from the edge of the window and the shadow of
	// its list, the gap, the radius, the start padding and the hint gap of an option, and the width of the ring of the open box.
	setInputPad, setPopR, setPopMaxH, setPopGap, setPopEdge, setPopShadowY, setPopShadowBlur, setBtnGap, setRChip, setOptPadStart, setOptHintGap, setFocusRing float32
	// The padding before the unit of a Stepper and the text size of its steps, which the generated controlsStepUnitText and
	// controlsStepButton read (docs/spec/components/controls.json).
	setUnitInPadStart, setStepText float32
	// The height of the key hint of a search box and the size of its key text, which the generated controlsSearchKey and
	// controlsSearchKeyText read (docs/spec/components/controls.json).
	setKbdH, setTextKbd float32

	headH, footH, spaceTabH, actW, actH, buttonSmH, actIcon, activityIconEm, activityGapEm, tabsGap, tabsPad, barTabGap, barTabMaxW, tabMaxW, tabPeekW, tabMinW, tabGrabW float32
	// previewHeadAtBase is the head text size of the preview cards at the base text size, the card tab size of the declaration (card-tab-at-base).
	previewHeadAtBase float32
	// The focus mark at the corners of the focused card body (.focus-mark of packages/workbench/app.css).
	focusMarkLen, focusMarkT float32

	// The card head (.chrome of packages/workbench/app.css).
	cardTabAtBase                                                                                                                                                                                                                                                                                                                                    float32
	cardTabFont                                                                                                                                                                                                                                                                                                                                      string
	cardHeadGap, cardHeadPad, cardTabsGap, cardButton, cardIcon, cardActsGap, cardActsPad, cardActHalfOpacity, tabGap, tabPadY, tabPadX, tabXPad, tabXOpacity, cardGroupFramePad, cardGroupFrameRadius, disabledOpacity, buttonDisabledOpacity, radiusMiddleRatio, textSmallAtBase, textBase, chipSelMix, renameSelectionMix, insetMix, tabXHoverMix float32
	// The toasts of the notice path (#toasts, .toast and .toast__more of packages/workbench/app.css): the top right position, the card width,
	// the paddings, the gap, the height of the line form, the stack offset of the deck form, the bar and the counter padding.
	toastBottom, toastLineBottom, toastRight, toastWidth, toastGap, toastPadTop, toastPadRight, toastPadBottom, toastPadX, toastLineH, toastDeckLift, toastDeckScale, toastBar, toastMorePadX float32
	// The declared shadow of a toast (toast-shadow-y and toast-shadow-blur; toast-shadow-opacity is a chrome number).
	toastShadowY, toastShadowBlur float32
	// The declared shadow of the closed settings hint (closed-hint-shadow-y and closed-hint-shadow-blur; closed-hint-shadow-opacity is a chrome number).
	closedHintShadowY, closedHintShadowBlur float32
	// noticeCenterW, noticeCenterMaxH, noticeGlyph and noticeDotSize are the sizes of the notice center (notice-center-w and the others of workbench.json).
	noticeCenterW, noticeCenterMaxH, noticeGlyph, noticeBadgeMin, noticeBadgeRadius, orderBadgeMin, noticeBadgeOffset float32
	// The gap of the bar of the debug view, which the generated debugBar reads (dbg-bar-gap).
	dbgBarGap float32
	// The gap of the placeholder of a tab whose plugin is not loaded (placeholder-gap), which the generated workPlaceholder reads.
	placeholderGap float32
	// The notice panel shadows: the popover (notice-shadow-y, notice-shadow-blur, notice-shadow-alpha) and the drawer (notice-drawer-shadow-*).
	noticeShadowY, noticeShadowBlur, noticeShadowAlpha                                        float32
	noticeDrawerShadowX, noticeDrawerShadowY, noticeDrawerShadowBlur, noticeDrawerShadowAlpha float32
	// noticeRadius, noticeRadiusSm, noticeIconBox, noticeSegH, noticeDotTop and noticeDotLeft are the panel radius, the radius of an icon
	// button, the box of an icon button, the height of the filter segment and the place of the unread dot (notice-radius, notice-radius-sm,
	// notice-icon-box, notice-seg-h, notice-dot-top and notice-dot-left).
	noticeRadius, noticeRadiusSm, noticeIconBox, noticeSegH, noticeDotTop, noticeDotLeft float32
	// The paddings of the sections of the center, top, right, bottom and left (notice-head-pad, notice-bar-pad, notice-group-pad,
	// notice-item-pad, notice-foot-pad and notice-empty-pad).
	noticeHeadPad, noticeBarPad, noticeGroupPad, noticeItemPad, noticeFootPad, noticeEmptyPad [4]float32
	// noticeFilterPad is the side padding of a filter of the center (notice-filter-pad).
	noticeFilterPad float32
	// The texts of the center: the size of its title and of the time and source of an entry, and the radius of the source chip
	// (notice-title-size, notice-src-size and notice-radius-xs).
	noticeTitleSize, noticeSrcSize, noticeRadiusXs float32
	// setHeadTitle is the size of the title of a settings page head (set-head-title).
	setHeadTitle float32
	// setMenuItemPadStart is the start padding of an item and a group label of the settings menu (set-menu-item-pad-start).
	setMenuItemPadStart float32
	// setHeadDescGap is the space between the title and the description of a settings page head (set-head-desc-gap).
	setHeadDescGap float32
	// The section of the settings: the space under its title and under its description, and their start indent (set-grp-t-gap,
	// set-grp-d-gap and set-grp-indent).
	setGrpTGap, setGrpDGap, setGrpIndent float32
	// setDescAfterGap is the space between the box of a section and the note line under it (set-desc-after-gap).
	setDescAfterGap float32
	// setBoxR is the corner of the box of the rows of a section (set-box-r).
	setBoxR float32
	// setMenuW, setMenuGap, setMenuPadY and setMenuPadX are the width, the gap and the padding of the settings menu.
	setMenuW, setMenuGap, setMenuPadY, setMenuPadX float32
	// setBackPadY and setBackSpace are the padding of the back link of a plugin page and the space under it.
	setBackPadY, setBackSpace float32
	// setPadX and setPanePadB are the side padding of the settings pane and the padding under its sections.
	setPadX, setPanePadB float32
	// setPluginLabGap and setPluginLabMinH are the gap and the least height of the name line of a plugin row.
	setPluginLabGap, setPluginLabMinH float32
	// setPluginMetaGap is the space above the meta line of a plugin row (set-plugin-meta-gap).
	setPluginMetaGap float32
	// themeSwatchMinW is the least width of a column of the theme swatches, themeGridGap the gap of their grid and themeGridMargin the
	// space under it (theme-swatch-min-w, theme-grid-gap, theme-grid-margin).
	themeSwatchMinW, themeGridGap, themeGridMargin float32
	// setFootH is the height of the foot of the settings tab (set-foot-h); setToolSearchW is the width of the search of the toolbar of
	// Installed (set-tool-search-w); the card that opens Browse stands setBrowseCardMt under what is above it, and its dashed box holds its
	// items setBrowseCardGap apart, padded by setBrowseCardPadY and setBrowseCardPadX, with the corner setBrowseCardR (set-browse-card-*).
	setFootH, setToolSearchW, setBrowseCardMt, setBrowseCardGap, setBrowseCardPadY, setBrowseCardPadX, setBrowseCardR float32
	// The head of Browse lays its lines setBrowseTopGap and setBrowseSubGap apart inside them; its search grows from setBrowseSearchMin and its
	// select Sort is setBrowseSortW wide (set-browse-top-gap, set-browse-sub-gap, set-browse-search-min, set-browse-sort-w).
	setBrowseTopGap, setBrowseSubGap, setBrowseSearchMin, setBrowseSortW float32
	// The category chips of Browse stand setBrowseCatsGap apart; a chip is setCatH high, padded by setCatPadX, with its count setCatGap after
	// its text at setCatCountSize and the corner setCatR (set-browse-cats-gap, set-cat-h, set-cat-pad-x, set-cat-gap, set-cat-count-size,
	// set-cat-r).
	setBrowseCatsGap, setCatH, setCatPadX, setCatGap, setCatCountSize, setCatR float32
	// The box of the status rows has the corner setStatusR (set-status-r).
	setStatusR float32
	// The height and the side padding of a badge, and the corner of a pill (set-badge-h, set-badge-pad and set-r-pill).
	setBadgeH, setBadgePad, setRPill float32
	// The height of an item of the settings menu (set-menu-item-h).
	setMenuItemH float32
	// setControlW is the width of the control column of a settings row and the action column of a plugin row (set-control-w).
	setControlW float32
	// noticeLineH, noticeLineGap and noticeToneMix are the status line of a card notice (notice-line-h, notice-line-gap and notice-tone-mix of workbench.json).
	noticeLineH, noticeLineGap, noticeToneMix float32
	// debugH is the largest share of the window height of the debug view; its width is the step w-debug-card of the generated card.
	debugH float32
	// The grip of a divider and the dots of a folded side (.sp-divider and .card-sidebar__grip of packages/workbench/app.css).
	spGripThickness, spGripLength, gripMix, gripDot, gripDotSpacing float32
	gripTransition                                                  time.Duration
	// The state of the surface of the active tab in the status row of its card (.surface-status of packages/workbench/app.css).
	surfaceStatusGap, surfaceStatusMargin, spinner, spinnerBorder float32
	spinnerTurn                                                   time.Duration
	// groupFillFade is the share of bg in the body of a group card for each level, the chrome value group-fill-fade, read at the precision
	// of the page, which mixes in float64 (docs/spec/groups.md#drawing).
	groupFillFade float64
}

func readMetrics(declared *Declarations) (metrics, error) {
	var m metrics
	var failed error
	// read takes a number metric into a float32 and a box metric (one to four lengths, top right bottom left) into a [4]float32.
	read := func(name string, into any) {
		switch target := into.(type) {
		case *float32:
			value, ok := declared.Metric(name)
			if !ok {
				failed = fmt.Errorf("the chrome metric %s has no number", name)
			}
			*target = float32(value)
		case *[4]float32:
			value, ok := declared.Box(name)
			if !ok {
				failed = fmt.Errorf("the chrome metric %s is not a box of one to four lengths", name)
			}
			for i := range value {
				target[i] = float32(value[i])
			}
		default:
			panic(fmt.Sprintf("readMetrics takes no target of type %T for %s", into, name))
		}
	}
	for name, into := range map[string]*float32{"u-2": &m.space1, "u-4": &m.space2, "u-6": &m.space3, "u-8": &m.space4,
		"field-pad-y": &m.fieldPadY} {
		read(name, into)
	}
	read("line-height", &m.lineHeight)
	read("line-height-tight", &m.lineHeightTight)
	read("bar-tab-root-pad", &m.barTabRootPad)
	read("bar-tab-root-w", &m.barTabRootW)
	read("bar-tab-root-h", &m.barTabRootH)
	read("project-column-w", &m.projectColumnW)
	read("project-column-gap", &m.projectColumnGap)
	read("project-column-pad", &m.projectColumnPad)
	read("project-tab-h", &m.projectTabH)
	read("project-tab-pad", &m.projectTabPad)
	read("project-tab-x-inset", &m.projectTabXInset)
	read("project-tab-add-h", &m.projectTabAddH)
	read("drop-border", &m.dropBorder)
	// The width and the margin of the bands of the target search (docs/spec/groups.md#target-search).
	read("drop-band", &m.dropBand)
	read("drop-band-margin", &m.dropBandMargin)
	read("group-focus-fade", &m.groupFocusFade)
	read("tab-dragging-opacity", &m.tabDraggingOpacity)
	read("brand-logo-at-base", &m.brandLogoAtBase)
	read("chrome-h", &m.chromeH)
	read("chrome-row-h", &m.chromeRowH)
	read("sidebar-edge-w", &m.sidebarEdgeW)
	read("sidebar-edge-inset", &m.sidebarEdgeInset)
	if offset, ok := declared.Fraction("sidebar-edge-offset"); ok {
		m.sidebarEdgeOffset = float32(offset)
	} else {
		failed = fmt.Errorf("the chrome metric sidebar-edge-offset is not a percentage")
	}
	read("statusbar-pad", &m.statusbarPad)
	read("statusbar-gap", &m.statusbarGap)
	read("statusbar-text", &m.statusbarText)
	read("space-tabs-gap", &m.spaceGap)
	read("space-tabs-pad-x", &m.spaceStripPad)
	read("space-tabs-pad-y", &m.spaceStripPadY)
	read("space-tab-pad", &m.spaceTabPad)
	read("u-6", &m.spacePad)
	read("u-4", &m.chromeGap)
	read("bar-tab-gap", &m.barGap)
	read("bar-tab-x-pad", &m.barXPad)
	read("bar-tab-x-opacity", &m.barXOpacity)
	read("text-control-at-base", &m.textControlAtBase)
	read("text-caption-at-base", &m.textCaptionAtBase)
	share, ok := declared.HeightMetric("set-card-max-h")
	if !ok {
		failed = errors.New("the chrome metric set-card-max-h has no share of the height")
	}
	m.debugH = float32(share)
	read("head-h", &m.headH)
	read("foot-h", &m.footH)
	read("space-tab-h", &m.spaceTabH)
	read("project-chip-h", &m.projectChipH)
	read("project-chip-pad", &m.projectChipPad)
	read("bar-tab-at-base", &m.barTabAtBase)
	read("sidebar-section-at-base", &m.sidebarSectionAtBase)
	read("sidebar-section-line", &m.sidebarSectionLine)
	read("sidebar-section-mt", &m.sidebarSectionMt)
	read("sidebar-section-mb", &m.sidebarSectionMb)
	read("bar-tab-radius", &m.barTabRadius)
	m.barTabFont = declared.ChromeValue("bar-tab-font")
	if catalog, err := ReadSettingsCatalog(); err != nil {
		failed = err
	} else if stack, ok := catalog.FontStack(m.barTabFont); !ok {
		failed = fmt.Errorf("the bar tab font %s is not in the font catalog", m.barTabFont)
	} else {
		m.barTabFont = stack
	}
	read("home-w", &m.homeW)
	read("home-pad-top", &m.homePadTop)
	read("home-pad-x", &m.homePadX)
	read("home-pad-bottom", &m.homePadBottom)
	read("home-list-r", &m.homeListR)
	read("home-row-pad-y", &m.homeRowPadY)
	read("home-row-min-h", &m.homeRowMinH)
	read("home-search-h", &m.homeSearchH)
	read("home-search-r", &m.homeSearchR)
	read("home-search-text", &m.homeSearchText)
	read("home-search-icon", &m.homeSearchIcon)
	read("home-search-pad-start", &m.homeSearchPadStart)
	read("home-search-pad-end", &m.homeSearchPadEnd)
	read("home-search-gap", &m.homeSearchGap)
	read("home-brand-gap", &m.homeBrandGap)
	read("home-brand-below", &m.homeBrandBelow)
	read("home-brand-mark", &m.homeBrandMark)
	read("home-name-gap", &m.homeNameGap)
	read("home-ra-gap", &m.homeRaGap)
	read("home-name-text", &m.homeNameText)
	read("set-text", &m.setText)
	read("set-text-help", &m.setTextHelp)
	read("set-text-xs", &m.setTextXs)
	read("set-keys-gap-x", &m.setKeysGapX)
	read("set-keys-gap-y", &m.setKeysGapY)
	read("set-row-h", &m.setRowH)
	read("set-row-pad-x", &m.setRowPadX)
	read("set-row-pad-y", &m.setRowPadY)
	read("set-row-gap", &m.setRowGap)
	read("set-text-kbd", &m.setTextKbd)
	read("set-badge-h", &m.setBadgeH)
	read("set-badge-pad", &m.setBadgePad)
	read("set-r-pill", &m.setRPill)
	read("set-menu-item-h", &m.setMenuItemH)
	read("set-actions-gap", &m.setActionsGap)
	read("set-actions-margin", &m.setActionsMargin)
	read("dbg-act-w", &m.dbgActW)
	read("dbg-row-gap", &m.dbgRowGap)
	read("dbg-row-h", &m.dbgRowH)
	read("set-card-head-h", &m.setCardHeadH)
	read("set-card-head-gap", &m.setCardHeadGap)
	read("set-card-head-pad-end", &m.setCardHeadPadEnd)
	read("set-card-head-pad-start", &m.setCardHeadPadStart)
	read("set-card-top", &m.setCardTop)
	read("set-card-shadow-y", &m.setCardShadowY)
	read("set-card-shadow-blur", &m.setCardShadowBlur)
	read("home-group-pad-top", &m.homeGroupPadTop)
	read("home-group-pad-x", &m.homeGroupPadX)
	read("home-group-pad-bottom", &m.homeGroupPadBottom)
	read("home-group-weight", &m.homeGroupWeight)
	read("home-empty-pad-y", &m.homeEmptyPadY)
	read("home-empty-pad-x", &m.homeEmptyPadX)
	read("home-empty-gap", &m.homeEmptyGap)
	read("home-acts-gap", &m.homeActsGap)
	read("home-foot-gap", &m.homeFootGap)
	read("home-foot-pad-y", &m.homeFootPadY)
	read("home-foot-pad-x", &m.homeFootPadX)
	read("home-kbd-r", &m.homeKbdR)
	read("home-kbd-pad-x", &m.homeKbdPadX)
	read("home-kbd-gap", &m.homeKbdGap)
	read("home-acts-h", &m.homeActsH)
	read("mark", &m.markSize)
	read("set-text-sm", &m.setTextSm)
	read("set-btn-pad", &m.setBtnPad)
	read("set-btn-sm-pad", &m.setBtnSmPad)
	read("set-disabled-opacity", &m.setDisabledOpacity)
	read("sidebar-head-gap", &m.sidebarHeadGap)
	read("set-range-h", &m.setRangeH)
	read("set-range-r", &m.setRangeR)
	read("set-range-min-w", &m.setRangeMinW)
	read("set-range-thumb", &m.setRangeThumb)
	read("set-range-thumb-ring", &m.setRangeThumbRing)
	read("set-slider-gap", &m.setSliderGap)
	read("set-seg-pad", &m.setSegPad)
	read("field-h", &m.fieldH)
	read("set-r", &m.setR)
	read("set-toast-h", &m.setToastH)
	read("set-toast-pad-l", &m.setToastPadL)
	read("set-r-in", &m.setRIn)
	read("set-seg-b-pad", &m.setSegBPad)
	read("set-seg-b-gap", &m.setSegBGap)
	read("set-menu-icon", &m.setMenuIcon)
	read("set-input-pad", &m.setInputPad)
	read("set-pop-r", &m.setPopR)
	read("set-pop-max-h", &m.setPopMaxH)
	read("set-pop-gap", &m.setPopGap)
	read("set-pop-edge", &m.setPopEdge)
	read("set-pop-shadow-y", &m.setPopShadowY)
	read("set-pop-shadow-blur", &m.setPopShadowBlur)
	read("set-btn-gap", &m.setBtnGap)
	read("set-r-chip", &m.setRChip)
	read("set-chip-h", &m.setChipH)
	read("set-chip-gap", &m.setChipGap)
	read("set-chip-rm-pad", &m.setChipRmPad)
	read("set-chip-x", &m.setChipX)
	read("set-row-pad-y", &m.setRowPadY)
	read("set-row-pad-x", &m.setRowPadX)
	read("set-row-sub-pad", &m.setRowSubPad)
	read("set-row-sub-branch-x", &m.setRowSubBranchX)
	read("set-row-sub-branch-w", &m.setRowSubBranchW)
	read("set-row-sub-branch-r", &m.setRowSubBranchR)
	read("set-opt-pad-start", &m.setOptPadStart)
	read("set-opt-hint-gap", &m.setOptHintGap)
	read("set-unit-in-pad-start", &m.setUnitInPadStart)
	read("set-step-text", &m.setStepText)
	read("set-kbd-h", &m.setKbdH)
	read("set-text-kbd", &m.setTextKbd)
	read("set-focus-ring", &m.setFocusRing)
	m.markFg = declared.ChromeValue("mark-fg")
	read("mark-r", &m.markRadius)
	read("act-w", &m.actW)
	// The activity icon and its gap are lengths in em of the text size of their holder, as the page declares them.
	readEm := func(name string, into *float32) {
		value := declared.ChromeValue(name)
		number, err := strconv.ParseFloat(strings.TrimSuffix(value, "em"), 64)
		if err != nil || !strings.HasSuffix(value, "em") {
			failed = fmt.Errorf("the chrome metric %s is not a length in em: %s", name, value)
		}
		*into = float32(number)
	}
	readEm("activity-icon-em", &m.activityIconEm)
	readEm("activity-gap-em", &m.activityGapEm)
	read("act-h", &m.actH)
	read("button-sm-h", &m.buttonSmH)
	read("act-icon", &m.actIcon)
	read("tabs-gap", &m.tabsGap)
	read("tabs-pad", &m.tabsPad)
	read("bar-tab-gap", &m.barTabGap)
	read("bar-tab-max-w", &m.barTabMaxW)
	read("tab-max-w", &m.tabMaxW)
	read("tab-peek-w", &m.tabPeekW)
	read("tab-min-w", &m.tabMinW)
	read("tab-grab-w", &m.tabGrabW)
	read("card-head-gap", &m.cardHeadGap)
	read("card-tab-at-base", &m.cardTabAtBase)
	m.cardTabFont = declared.ChromeValue("card-tab-font")
	if catalog, err := ReadSettingsCatalog(); err != nil {
		failed = err
	} else if stack, ok := catalog.FontStack(m.cardTabFont); !ok {
		failed = fmt.Errorf("the card tab font %s is not in the font catalog", m.cardTabFont)
	} else {
		m.cardTabFont = stack
	}
	read("card-head-pad", &m.cardHeadPad)
	read("card-tabs-gap", &m.cardTabsGap)
	read("card-button", &m.cardButton)
	read("card-icon", &m.cardIcon)
	read("card-acts-gap", &m.cardActsGap)
	read("focus-mark-len", &m.focusMarkLen)
	read("focus-mark-t", &m.focusMarkT)
	read("card-acts-pad", &m.cardActsPad)
	read("card-act-half-opacity", &m.cardActHalfOpacity)
	read("tab-gap", &m.tabGap)
	read("tab-pad-y", &m.tabPadY)
	read("tab-pad-x", &m.tabPadX)
	read("tab-x-pad", &m.tabXPad)
	read("tab-x-opacity", &m.tabXOpacity)
	read("card-group-frame-pad", &m.cardGroupFramePad)
	read("card-group-frame-radius", &m.cardGroupFrameRadius)
	read("toast-bottom", &m.toastBottom)
	read("toast-line-bottom", &m.toastLineBottom)
	read("toast-right", &m.toastRight)
	read("toast-width", &m.toastWidth)
	read("toast-gap", &m.toastGap)
	read("placeholder-gap", &m.placeholderGap)
	read("toast-pad-top", &m.toastPadTop)
	read("toast-pad-right", &m.toastPadRight)
	read("toast-pad-bottom", &m.toastPadBottom)
	read("toast-pad-x", &m.toastPadX)
	read("toast-line-h", &m.toastLineH)
	read("toast-deck-lift", &m.toastDeckLift)
	read("toast-deck-scale", &m.toastDeckScale)
	read("toast-bar", &m.toastBar)
	read("toast-shadow-y", &m.toastShadowY)
	read("toast-shadow-blur", &m.toastShadowBlur)
	read("toast-more-pad-x", &m.toastMorePadX)
	read("closed-hint-shadow-y", &m.closedHintShadowY)
	read("closed-hint-shadow-blur", &m.closedHintShadowBlur)
	read("notice-center-w", &m.noticeCenterW)
	read("notice-center-max-h", &m.noticeCenterMaxH)
	read("notice-glyph", &m.noticeGlyph)
	read("notice-badge-min", &m.noticeBadgeMin)
	read("order-badge-min", &m.orderBadgeMin)
	read("notice-badge-radius", &m.noticeBadgeRadius)
	read("notice-badge-offset", &m.noticeBadgeOffset)
	read("dbg-bar-gap", &m.dbgBarGap)
	read("notice-shadow-y", &m.noticeShadowY)
	read("notice-shadow-blur", &m.noticeShadowBlur)
	read("notice-shadow-alpha", &m.noticeShadowAlpha)
	read("notice-drawer-shadow-x", &m.noticeDrawerShadowX)
	read("notice-drawer-shadow-y", &m.noticeDrawerShadowY)
	read("notice-drawer-shadow-blur", &m.noticeDrawerShadowBlur)
	read("notice-drawer-shadow-alpha", &m.noticeDrawerShadowAlpha)
	read("notice-line-h", &m.noticeLineH)
	read("notice-line-gap", &m.noticeLineGap)
	read("notice-radius", &m.noticeRadius)
	read("notice-radius-sm", &m.noticeRadiusSm)
	read("notice-icon-box", &m.noticeIconBox)
	read("notice-seg-h", &m.noticeSegH)
	read("notice-dot-top", &m.noticeDotTop)
	read("notice-dot-left", &m.noticeDotLeft)
	read("notice-head-pad", &m.noticeHeadPad)
	read("notice-bar-pad", &m.noticeBarPad)
	read("notice-group-pad", &m.noticeGroupPad)
	read("notice-item-pad", &m.noticeItemPad)
	read("notice-foot-pad", &m.noticeFootPad)
	read("notice-empty-pad", &m.noticeEmptyPad)
	read("notice-filter-pad", &m.noticeFilterPad)
	read("notice-title-size", &m.noticeTitleSize)
	read("notice-src-size", &m.noticeSrcSize)
	read("notice-radius-xs", &m.noticeRadiusXs)
	read("set-head-title", &m.setHeadTitle)
	read("set-menu-item-pad-start", &m.setMenuItemPadStart)
	read("set-head-desc-gap", &m.setHeadDescGap)
	read("set-grp-t-gap", &m.setGrpTGap)
	read("set-grp-d-gap", &m.setGrpDGap)
	read("set-grp-indent", &m.setGrpIndent)
	read("set-desc-after-gap", &m.setDescAfterGap)
	read("set-box-r", &m.setBoxR)
	read("set-menu-w", &m.setMenuW)
	read("set-menu-gap", &m.setMenuGap)
	read("set-menu-pad-y", &m.setMenuPadY)
	read("set-menu-pad-x", &m.setMenuPadX)
	read("set-back-pad-y", &m.setBackPadY)
	read("set-back-space", &m.setBackSpace)
	read("set-pad-x", &m.setPadX)
	read("set-pane-pad-b", &m.setPanePadB)
	read("set-plugin-lab-gap", &m.setPluginLabGap)
	read("set-plugin-lab-min-h", &m.setPluginLabMinH)
	read("set-status-r", &m.setStatusR)
	read("set-plugin-meta-gap", &m.setPluginMetaGap)
	read("theme-swatch-min-w", &m.themeSwatchMinW)
	read("theme-grid-gap", &m.themeGridGap)
	read("theme-grid-margin", &m.themeGridMargin)
	read("set-foot-h", &m.setFootH)
	read("set-tool-search-w", &m.setToolSearchW)
	read("set-browse-card-mt", &m.setBrowseCardMt)
	read("set-browse-card-gap", &m.setBrowseCardGap)
	read("set-browse-card-pad-y", &m.setBrowseCardPadY)
	read("set-browse-card-pad-x", &m.setBrowseCardPadX)
	read("set-browse-card-r", &m.setBrowseCardR)
	read("set-browse-top-gap", &m.setBrowseTopGap)
	read("set-browse-sub-gap", &m.setBrowseSubGap)
	read("set-browse-search-min", &m.setBrowseSearchMin)
	read("set-browse-sort-w", &m.setBrowseSortW)
	read("set-browse-cats-gap", &m.setBrowseCatsGap)
	read("set-cat-h", &m.setCatH)
	read("set-cat-pad-x", &m.setCatPadX)
	read("set-cat-gap", &m.setCatGap)
	read("set-cat-count-size", &m.setCatCountSize)
	read("set-cat-r", &m.setCatR)
	read("set-status-r", &m.setStatusR)
	read("set-control-w", &m.setControlW)
	read("disabled-opacity", &m.disabledOpacity)
	read("button-disabled-opacity", &m.buttonDisabledOpacity)
	read("r-sm-ratio", &m.radiusMiddleRatio)
	read("text-small-at-base", &m.textSmallAtBase)
	read("card-tab-at-base", &m.previewHeadAtBase)
	read("text-base", &m.textBase)
	mix := func(name string, into *float32) {
		value, ok := declared.Share(name)
		if !ok {
			failed = fmt.Errorf("the chrome metric %s has no share", name)
		}
		*into = float32(value)
	}
	mix("rename-selection-mix", &m.renameSelectionMix)
	mix("mark-saturation", &m.markSaturation)
	mix("mark-lightness", &m.markLightness)
	mix("home-confirm-mix", &m.homeConfirmMix)
	// The chip colors are a theme color over transparent at an alpha step of the scale: the chip alpha-1, a hovered and a selected chip
	// alpha-2 and a chosen choice alpha-3 (docs/spec/host-parity.md#the-scale).
	alpha := func(name string, into *float32) { *into = float32(declared.ChromeNumber(name, "")) }
	alpha("alpha-1", &m.chipMix)
	alpha("alpha-2", &m.chipHoverMix)
	alpha("alpha-2", &m.chipSelMix)
	alpha("alpha-3", &m.chipOnMix)
	mix("project-tab-mix", &m.projectTabMix)
	mix("inset-mix", &m.insetMix)
	mix("notice-tone-mix", &m.noticeToneMix)
	mix("tab-x-hover-mix", &m.tabXHoverMix)
	mix("sp-grip-mix", &m.gripMix)
	read("sp-grip-thickness", &m.spGripThickness)
	read("sp-grip-length", &m.spGripLength)
	read("grip-dot", &m.gripDot)
	read("grip-dot-spacing", &m.gripDotSpacing)
	seconds, ok := declared.Seconds("grip-transition")
	if !ok {
		failed = errors.New("the chrome metric grip-transition has no time")
	}
	m.gripTransition = time.Duration(seconds * float64(time.Second))
	read("surface-status-gap", &m.surfaceStatusGap)
	read("surface-status-margin", &m.surfaceStatusMargin)
	read("spinner", &m.spinner)
	read("spinner-border", &m.spinnerBorder)
	turn, ok := declared.Seconds("spinner-turn")
	if !ok {
		failed = errors.New("the chrome metric spinner-turn has no time")
	}
	m.spinnerTurn = time.Duration(turn * float64(time.Second))
	fade, ok := declared.Metric("group-fill-fade")
	if !ok {
		failed = errors.New("the chrome metric group-fill-fade has no number")
	}
	m.groupFillFade = fade
	if failed != nil {
		return m, fmt.Errorf("workbench.json: %w", failed)
	}
	return m, nil
}

// projectRecord is a stored project with the members that the shell shows.
type projectRecord struct {
	layout.Project
	Title, Root, Color, Identity string
	Pinned                       bool
	LastOpened                   float64
	// Settings holds the overrides of the project, which a project that is not shown still has.
	Settings map[string]any
}

// member reads the member key of a stored project into value. A project without the member keeps the zero value.
func member[T any](members map[string]json.RawMessage, key string, value *T) error {
	raw, ok := members[key]
	if !ok {
		return nil
	}
	if err := json.Unmarshal(raw, value); err != nil {
		return fmt.Errorf("stored project member %s: %w", key, err)
	}
	return nil
}

func readProject(raw json.RawMessage) (projectRecord, error) {
	var record projectRecord
	if err := json.Unmarshal(raw, &record.Project); err != nil {
		return record, err
	}
	return record, record.readMembers()
}

// readMembers reads the members of the stored record that the shell names into their fields.
func (record *projectRecord) readMembers() error {
	return errors.Join(member(record.Rest, "title", &record.Title), member(record.Rest, "root", &record.Root),
		member(record.Rest, "color", &record.Color), member(record.Rest, "identity", &record.Identity),
		member(record.Rest, "pinned", &record.Pinned), member(record.Rest, "lastOpened", &record.LastOpened),
		member(record.Rest, "settings", &record.Settings))
}

// take writes the members of a patch that the store took into the stored record, which core.projects reports, and reads the fields
// again, so the record stays the one source of its members.
func (record *projectRecord) take(members map[string]any) error {
	if record.Rest == nil {
		record.Rest = map[string]json.RawMessage{}
	}
	for key, value := range members {
		raw, err := json.Marshal(value)
		if err != nil {
			return fmt.Errorf("project member %s: %w", key, err)
		}
		record.Rest[key] = raw
	}
	return record.readMembers()
}

// Shell is the workbench of one window.
type Shell struct {
	// partErrors holds each error text that a part reported through partError, which reports a text once, as a part draws each frame.
	partErrors map[string]bool
	// scaleSteps keeps the steps of the scale for the last text size and radius, which s.step reads (scale.go).
	scaleSteps scaleSteps
	// background holds the program states of the tabs that hold a background session (background_programs_shell.go).
	background backgroundPrograms
	// toastStackHovered states whether the pointer or the focus was on a toast of the last draw, which spreads the deck form.
	toastStackHovered bool
	// toastScroll keeps the offset of the toast stack that scrolls, which starts at the newest toast (toastStack).
	toastScroll ui.ScrollState
	// roles holds the last role status of each tab as the JSON value of the answer of the host, rolesReading the tabs whose first read
	// waits for the host, and rolesMu guards both (roles_status.go).
	rolesMu      sync.Mutex
	roles        map[string]any
	rolesReading map[string]bool
	// rolesStatus is the last status core.roles that the host answered, nil before the first answer (roles_status.go).
	rolesStatus any
	// transcript records the host calls of the workbench while diagnostics.transcript is on, and replyHold holds the exposure
	// replies of the surfaces that diagnostics.surface.hold names.
	transcript *Transcript
	replyHold  *SurfaceReplyHold
	// closedTabs holds each tab that the window closed since its workbench started, which no new tab takes and which core.layout.close
	// answers as closed, and asked each tab whose close question is open (docs/spec/cli.md#acting-on-a-layout).
	closedTabs map[string]bool
	asked      map[string]bool
	// overlaysOpen holds the tab overlays that a show opened on each tab, by tab id, in the order of their first show
	// (docs/spec/plugins.md#tab-overlays).
	overlaysOpen map[string][]string
	// cardReads holds the decoded data of the cards, and railRead the last rail outline.
	cardReads map[string]cardRead
	railRead  railRead
	// secretStates holds "set" or "unset" for each secret setting that a command of the workbench set, cleared or read (settings_secret.go).
	secretStates map[string]string
	// secretHostCall runs the secret host calls of the registered commands (settings_secret.go).
	secretHostCall secretCall
	// secretRefusal is the refusal `not implemented on <os>` of a platform without a keychain once a secret host call answered it, and
	// empty before; it disables every secret row (settings_secret.go).
	secretRefusal string
	options       ShellOptions
	// drawn tells that a frame of this start of the workbench drew the shell.
	drawn    bool
	metrics  metrics
	palette  Palette
	registry *Registry
	// spec holds the mounted spec surfaces of the window (spec_host.go), nil until the first mounts.
	spec *specHost
	// owned holds the owned sessions of the window (owned_sessions.go).
	owned *OwnedSessions
	// cardFrames are the frames of the cards that the last layout change reported to the owned sessions.
	cardFrames map[string]layout.Rect
	binder     *Binder
	keys       *Shortcuts
	// hintKeys holds the key text of the platform of each command whose key a hint of the project home or the status bar names, read
	// once from the shortcut table; a command whose key is empty has the text "" and its hint is left out (docs/spec/projects.md#project-home).
	hintKeys map[string]string
	// textFocused tells that a text input of the window has focus in the frame, so the rows whose condition names no text input do not hold.
	textFocused bool
	calls       *Calls
	requests    *Requests
	errors      *ShownErrors
	sidebars    *Sidebars
	// operated holds the side of each axis of each card that was operated last, for the time the plane stands.
	operated map[string]map[string]layout.Side
	grip     *heldGrip
	events   *Events
	grid     environmentGrid
	focus    string

	browsing bool
	projects []projectRecord
	active   string
	// windowProjects are the projects that the window opened: their hidden tabs stay surfaces of the window (docs/spec/plugins.md#memory-saver).
	windowProjects map[string]bool
	// otherOpen are the projects that the store last named as owned by a window.
	otherOpen map[string]bool
	// savedLayout is the patch of the spaces that this window last stored, as savedLayout of packages/workbench/projects.js: the same
	// spaces are no pending write.
	savedLayout string
	// savedGeometry is the geometry that this window last stored for each project.
	savedGeometry map[string]json.RawMessage
	plane         *layout.Grid
	// planes is the group tree of the shown space beside its grid, plane (docs/spec/groups.md#model).
	planes *layout.GroupTree
	// dissolved holds the group cards that this window dissolved since its workbench started (docs/spec/groups.md#idempotency).
	dissolved map[string]bool
	// groupRequests holds, per space, the answer of each request of core.group.create while the window is open
	// (docs/spec/groups.md#idempotency).
	groupRequests map[string]map[string]map[string]string
	focused       string
	// columnsChanged tells that the next frame matches the columns of the window sidebars to the settings.
	columnsChanged bool
	// fullscreen is the card that covers the plane, or "" while the cards stand in their arrangement.
	fullscreen string
	// badges holds the badge that the owner of a group put on the head of each member card; the window stores none
	// (docs/spec/groups.md#owned-groups).
	badges map[string]cardBadge
	// strips holds the scroll of the tab strip of each card.
	strips map[string]*stripPlace
	// heads holds the fit of the head that the last frame drew for each card.
	heads map[string]layout.HeadFit
	// tabsNamed is how many tabs the shown layout has named; a new tab takes the next number.
	tabsNamed int
	// renaming is the rename of a project or a space in progress.
	renaming *rename
	// doublePressed is the tab whose second press of a double click has not been released.
	doublePressed renameTarget
	// dragging is the drag of a tab in progress.
	dragging *tabDrag
	// tabBoxes is the rectangle in the window of each drawn tab in the last drawing, which the tab index of a tab strip reads.
	tabBoxes map[string]ui.Rect
	// planeBox is the rectangle of the plane in the window in the last drawing, on the device pixel grid (alignPlane).
	planeBox layout.Rect
	// controlsWidth is the width that the first row leaves to the window buttons, kept by keepControls.
	controlsWidth float32
	held          *heldDivider
	drag          *boundaryDrag
	home          homeState
	tabs          *shellTabs
	installed     []InstalledPlugin

	settings    *SettingsStore
	settingsTab settingsTab
	// dialog is the open dialog surface of the window, or nil (docs/spec/plugins.md#dialogs).
	dialog *dialogSurface
	// modals are the modals of the window, the shown one first and then the waiting ones, modalCount counts the modals that the
	// workbench opened, and modalsOpened holds the id of each of them (docs/spec/plugins.md#presentations).
	modals       []*modalEntry
	modalCount   int
	modalsOpened map[string]bool
	// adoptedSpaces holds the keys of the spaces whose stored layout the plane adopted, so a space shown again keeps its layers shown
	// (docs/spec/projects.md#owned-members).
	adoptedSpaces map[string]bool
	// looseLayers are the tab records of the layers without a home of the shown space in their order, each with the mark layer
	// {frame, shown}: the list of the space that holds the tabs that no card holds (docs/spec/plugins.md#layers).
	looseLayers []layout.Tab
	// layerOrder is the order of the layers of the window by the id of their tab, state of the window and not of the stored layout
	// (docs/spec/native-surfaces.md#surface-host-container).
	layerOrder map[string]layerTurn
	// layerTurns is the last number that a place, a first seat or a raise of a layer of the window took.
	layerTurns int
	// layerDrag is the drag of the chip of the head of a layer, or nil.
	layerDrag *layerDragging
	debugView debugViewState
	// Diagnostic listing input belongs to this shell lifetime, not the live log store.
	debugFixtureEntries []DebugEntry
	debugFixtureActive  bool
	menuLanguage        string
	// theme is the theme of the views that the shell sent last, the setTheme calls that the host has not answered and the refusal
	// of the latest answered one (docs/spec/native-surfaces.md#view-surfaces).
	theme   viewTheme
	plugins []LoadedPlugin
	// refused holds the ids of the installed plugins whose manifest the window refused.
	refused map[string]bool
	// requirers holds the category that each enabled plugin requires and no loaded plugin serves, by plugin id; such a plugin is not loaded
	// (docs/spec/plugins.md#plugin-categories).
	requirers map[string]string
	// settingsActor is the command of the settings change that runs.
	settingsActor string

	picker picker
	icons  iconCache
	// backgroundTold is the value that the host last received of the background of a dialog.
	backgroundTold bool
	// windowSidebars holds the widths of the fixed sidebars of the shown space, which outlive their columns.
	windowSidebars map[string]layout.WindowSidebar

	units map[string]*installedUnit
	// serving tells that the start decided the first screen of the window, from which the window holds the service of each loaded
	// plugin that declares one (docs/spec/plugins.md#services).
	serving bool
	// activity follows the statuses that declare activity on the surface of each tab of the window (docs/spec/activity.md).
	activity *ActivityFollow
	// projectRecord is the record of the project activities of the application that the host sent last, revision -1 before the first
	// (docs/spec/activity.md#activity-of-a-project), and publications are the publications of this window that wait for their answer.
	projectRecord ActivityRecord
	publications  []activityPublication
	processes     pluginProcesses
	contributions *Contributions
	// lastDrop is the status core.drop, and notices the state of the notification center.
	lastDrop *dropRecord
	notices  *systemNotices
	surfaces surfaceState

	pluginOperations *PluginOperations
	outdatedNotices  *OutdatedNotices
	appUpdates       *AppUpdates
	// setupOperations are the setup parts of the agents of the machine (docs/spec/settings.md#agents).
	setupOperations *SetupOperations
	accounts        *Accounts
	starter         pluginStarter

	text *TextSize
	// planeSpace is the id of the space that the plane was last made of.
	planeSpace string
	// exposedFocus is the keyboard focus of the window, which the first responder and the views report.
	exposedFocus *Focus
	// keyboard is what the workbench asked of the host about the keyboard.
	keyboard keyboardState
	// frameRequests counts the frames that the shell asked for, so a command reads whether its run asked for one. A part of the
	// shell may ask from another goroutine.
	frameRequests atomic.Int64
	// drawnRequests is the count of frameRequests when the last frame started, so a frame is due while the two differ.
	drawnRequests atomic.Int64
	// commands is the number of the last command that started, answering holds the name of each command that runs and has not
	// answered by its number, and answerWaits what waits for the answers of the commands up to a number (afterCommands).
	commands  int
	answering map[int]string
	// closeStep is the step that the close of the window waits for, empty while no close is pending, and closeMark the number of
	// the last command that the step commands waits for (core.window.close).
	closeStep    string
	closeMark    int
	answerWaits  []answerWait
	pointer      *PointerSequence
	verification *Verification
	// verifying tells that the step that gives a watcher the verification waits to run, and building that a frame builds.
	verifying, building bool
	// framed tells that the step after a frame, which gives the watchers the statuses of that frame, waits to run, and afterFramed
	// holds what runs after it (statusesAfterFrame).
	framed      bool
	afterFramed []func()
	// retaining counts the session retains that the host has not answered, and afterRetained holds what runs once it answered them
	// all (afterRetains).
	retaining     int
	afterRetained []func()
	// A View build shares one native window observation, including its error.
	// The fields are cleared at both boundaries and never serve outside View.
	frameWindowRead    bool
	frameWindow        WindowView
	frameWindowFailure error
	// diagnostics holds the policy and the trace switch that the host received last, and the requests of the switch that wait.
	diagnostics struct {
		policy, trace string
		switches      []traceSwitch
	}
	// drawnSize is the size of the window that the last frame drew, which tells a frame that the window was resized.
	drawnSize [2]float32
	// geometrySave cancels the pending save of the geometry after a resize.
	geometrySave func()
	// started is set once the host took the first state of the shell, and changed once plugins changed before that. applying is set
	// while a plugin change applies, applyDue when a change arrived during it, and applied holds what the running apply answers. They
	// belong to the main thread.
	started, changed, applying, applyDue bool
	applied                              []func(reloaded bool, err error)
	// settingsIssued counts the settings writes that the shell made and settingsWritten those that the host answered, in their
	// order; settingsWaits are the commands that wait for writes. They belong to the main thread.
	settingsIssued, settingsWritten int
	settingsWaits                   []*settingsWait
	// sliderDrag is the slider that the pointer drags and the value it shows; the setting takes the value once, at the release.
	sliderDrag *sliderDrag
}

// NewShell returns the shell of a window, with its commands in the registry.
func NewShell(options ShellOptions) (*Shell, error) {
	if options.Name == "" {
		return nil, errors.New("the shell options name no window")
	}
	if options.Random == nil {
		return nil, errors.New("the shell options give no random source")
	}
	read, err := readMetrics(options.Declared)
	if err != nil {
		return nil, err
	}
	palette, err := options.Declared.DefaultPalette()
	if err != nil {
		return nil, err
	}
	steps, err := TextSteps()
	if err != nil {
		return nil, err
	}
	var environment struct {
		pluginStarter
		Workspace struct {
			Focus string          `json:"focus"`
			Grid  environmentGrid `json:"grid"`
		} `json:"workspace"`
	}
	if err := json.Unmarshal(options.Environment, &environment); err != nil {
		return nil, fmt.Errorf("environment declaration: %w", err)
	}
	s := &Shell{closedTabs: map[string]bool{}, overlaysOpen: map[string][]string{}, dissolved: map[string]bool{}, groupRequests: map[string]map[string]map[string]string{}, asked: map[string]bool{}, windowProjects: map[string]bool{}, savedGeometry: map[string]json.RawMessage{}, cardReads: map[string]cardRead{}, options: options, metrics: read, palette: palette, registry: NewRegistry(options.Declared), calls: options.Calls,
		grid: environment.Workspace.Grid, focus: environment.Workspace.Focus, browsing: true, home: newHomeState(), strips: map[string]*stripPlace{}, icons: iconCache{}, heads: map[string]layout.HeadFit{}}
	// Every frame that the shell asks for passes this count: a command answers after the frame that its run asked for.
	invalidate := options.Invalidate
	s.options.Invalidate = func() {
		s.frameRequests.Add(1)
		invalidate()
	}
	s.text = NewTextSize(shellText{s}, steps)
	s.exposedFocus = NewFocus(options.Declared, func() { s.options.Invalidate() })
	s.owned = NewOwnedSessions(s.ownedPorts())
	s.verification = NewVerification()
	s.events = NewEvents(EventsOptions{Calls: s.calls, Post: options.Post, Report: options.Report, Now: time.Now,
		// timer port: the timer of the events, whose reason the gated report states at its call.
		After: func(delay time.Duration, task func()) { time.AfterFunc(delay, task) }})
	s.calls.Observe(s.events.Clock(), s.events.Call)
	s.exposedFocus.OnTransition(s.events.Info)
	s.registry.Record(s.events.Command)
	s.registry.RecordSurface(s.recordStatusRead)
	s.registry.Follow(s.followCommand)
	// An element request reads the last frame, so it waits for the frame that is due (docs/spec/exposure.md#registration). The
	// placement of that frame can end inside the view function, where the element tree refuses to be read, so the request runs
	// in the step after the frame.
	s.registry.SpecInert(s.specInertRefusal)
	s.registry.SpecGroup(s.specGroupOf)
	s.registry.AwaitDrawn(func(run func()) {
		if s.frameRequests.Load() == s.drawnRequests.Load() {
			run()
			return
		}
		s.afterPlacement(func(error) { s.options.Post(run) })
	})
	s.registry.Watch(s.watchLayout)
	s.errors = NewShownErrors(s.events.Error)
	s.debugView.errors = s.errors
	s.errors.SetInform(s.events.Info)
	s.errors.SetFocusSource(func() string { return s.focused })
	s.binder = NewBinder(s.registry, func(_ string, err error) { s.pressFailed(err) })
	s.pointer = NewPointerSequence(options.Elements, func() { s.options.Invalidate() }, s.fail)
	s.pointer.released = s.keyboardPressed
	s.binder.Attach(s.pointer, s.exposedFocus)
	s.binder.Route(s)
	s.starter = environment.pluginStarter
	s.pluginOperations = NewPluginOperations(s.calls, s.events.BeginOperation, func() []LoadedPlugin { return s.plugins }, func() map[string]bool { return s.refused }, func() map[string]string { return s.requirers }, s.settingsInputsChanged)
	s.outdatedNotices = NewOutdatedNotices(s.errors)
	s.appUpdates = NewAppUpdates(s.calls, s.events.BeginOperation, s.pluginOperations.State, s.settingsInputsChanged)
	s.setupOperations = NewSetupOperations(s.calls, s.options.Invalidate, s.fail)
	s.accounts = NewAccounts(s)
	s.registry.Elements(options.Elements)
	// An installation that cannot be read has no installed plugin, and the window shows why (docs/spec/installation.md#serving-installed-plugins).
	installed, refused, refusals, err := acceptInstalled(options.Installed)
	s.refused = refused
	if err != nil {
		s.fail(err)
	}
	for _, refusal := range refusals {
		s.showRefusal(refusal)
	}
	// A plugin that requires a category which no loaded plugin serves is not loaded, and the others start (docs/spec/plugins.md#plugin-categories).
	// A plugin whose settings page names a component that mygo does not draw yet is refused alone, with its error (docs/spec/settings.md#declarations).
	var undrawn []error
	if installed, undrawn, err = dropUndrawn(installed); err != nil {
		return nil, err
	}
	for _, refusal := range undrawn {
		s.fail(refusal)
	}
	var requirers map[string]string
	if installed, requirers, err = dropRequirers(installed); err != nil {
		return nil, err
	}
	s.requirers = requirers
	for _, id := range slices.Sorted(maps.Keys(requirers)) {
		s.fail(fmt.Errorf("plugin %s requires a %s plugin, and no loaded plugin is one", id, requirers[id]))
	}
	if s.installed, err = readInstalled(installed); err != nil {
		s.fail(err)
		installed = []byte(`{"plugins":[]}`)
	}
	if s.units, err = readSurfaceUnits(installed); err != nil {
		return nil, err
	}
	s.activity = NewActivityFollow(func(name, surface string, fn func(value any)) (func(), func()) {
		return s.registry.ObserveSurface(name, surface, fn)
	},
		s.activityStatuses, s.programStatus, s.activityProjects, s.activityChanged, s.activityError, s.programError, s.fail,
		s.publishActivity, s.statusLate)
	s.activity.UseBackground(func() map[string]string { return s.background.activities })
	s.projectRecord = ActivityRecord{Revision: -1, Projects: map[string]ActivityProjectState{}}
	s.contributions = NewContributions()
	if err := s.contributions.Install(s.installed); err != nil {
		return nil, err
	}
	s.surfaces = newSurfaceState()
	s.notices = newSystemNotices()
	s.registry.Status("core.drop", func() any { return s.lastDrop })
	s.registry.Status("core.plugin-categories", func() any { return categoryStatus(s.plugins) })
	s.registry.Status("core.notifications", func() any {
		return notificationStatus{Authorization: s.notices.authorization, Error: s.notices.failure, Posted: slices.Clone(s.notices.accepted)}
	})
	s.requests = NewRequests(s.registry, s.calls, options.Post, s.events.Error)
	s.linkSurfaces()
	s.registry.Status("core.toasts", func() any {
		return ToastState{Toasts: s.errors.ToastStatuses(), ListOpen: s.errors.toastListOpen}
	})
	s.sidebars, err = NewSidebars(SidebarsOptions{Shell: s, Declared: options.Declared, Registry: s.registry, Binder: s.binder,
		Look:        func() (float32, float32) { return s.palette.BorderWidth, s.textCaption() },
		Palette:     func() Palette { return s.palette },
		Environment: options.Environment, Installed: installed, Changed: s.settle, Seat: s.drawSectionSeat,
		Progress: s.sectionProgress, Plugin: s.missingPluginLine, Notices: s.errors})
	if err != nil {
		return nil, err
	}
	s.settingsTab = newSettingsTab()
	var definitions []SettingDefinition
	if s.plugins, definitions, err = readLoadedPlugins(installed, options.Environment); err != nil {
		return nil, err
	}
	if s.settings, err = NewSettingsStore(definitions, s.settingsSave); err != nil {
		return nil, err
	}
	if err = s.settings.SidebarDefaults(s.sidebars.Declared()); err != nil {
		return nil, err
	}
	for _, plugin := range s.plugins {
		s.settings.Loaded(plugin)
	}
	s.register()
	s.registerStatuses()
	if options.Tabs != nil {
		s.connectTabs(options.Tabs(s))
	}
	s.keys, err = NewShortcuts(options.Declared.Shortcuts, s.shortcutConditions(), func(command string, params map[string]any) error {
		var raw json.RawMessage
		if params != nil {
			encoded, err := json.Marshal(params)
			if err != nil {
				return err
			}
			raw = encoded
		}
		// A row may name a command that answers in a later step, such as core.home.open of Enter, so the row runs every command
		// through RunLater and its failure reaches the display path when the command answers.
		s.registry.RunLater(command, raw, func(_ any, err error) {
			if err != nil {
				s.fail(err)
			}
		})
		return nil
	}, func(_ string, err error) { s.fail(err) })
	if err != nil {
		return nil, err
	}
	s.hintKeys = map[string]string{}
	for _, name := range []string{"core.home.search.focus", "core.home.confirm", "core.settings.open"} {
		if s.hintKeys[name], err = ShortcutText(options.Declared.Shortcuts, name); err != nil {
			return nil, err
		}
	}
	if s.tabs != nil {
		// The remaining time of a notice is measured on the clock of the timers that end it.
		s.errors.UseTimerClock(s.tabs.ports.Now)
		s.errors.StartToastExpiry(func(ms int64, expire func()) func() {
			// timer port: the toast schedule of the shown errors, which states the reason of each toast timer at its call.
			return s.tabs.after(ms, expire)
		}, s.options.Invalidate)
	}
	return s, nil
}

// shortcutConditions holds the condition of each workbench row of the shortcut table, by the text of its when. A row whose place
// takes its key with its own handler never holds, as the field and the layer of the page take theirs, and that handler runs the
// command of the row: the rename field takes Enter with its submit and Escape with its input handler (drawRenameField), and the
// popover of the picker layer takes each key of the rows of core.picker.close and runs the command (drawPicker). The focused
// element and an overlay receive a key ahead of the shortcuts of the window, so a binding of those rows would be a second handler
// of the key. The popover and its items take no arrow key, so the arrow rows of the layer hold while it is open. This shell shows no
// native modal menu, because it draws the picker itself and keeps the keyboard, and it always runs with the chrome of a host.
func (s *Shell) shortcutConditions() map[string]func() bool {
	never := func() bool { return false }
	home := func() bool { return s.inHome() }
	rowSelected := func() bool { return home() && len(s.homeRows()) > 0 }
	// The side keys hold on the work screen while no text input has focus, which keeps the letters for its typing.
	work := func() bool { return !s.inHome() && !s.textFocused }
	return map[string]func() bool{
		"No host chrome (browser build)":                                                         never,
		"The project home is shown":                                                              home,
		"The project home is shown; the command gets step -1":                                    home,
		"The project home is shown; the command gets step 1":                                     home,
		"The settings tab is shown":                                                              func() bool { return s.settingsTabInFront() },
		"The project home search field holds a non-empty query; the command gets an empty query": func() bool { return home() && s.home.query != "" },
		"The tab rename field has focus":                                                         never,
		"The project home is shown and a row is selected":                                        rowSelected,
		"The project home is shown and a row is selected; the command gets answer ask":           rowSelected,
		"A picker layer is open":                                                                 never,
		"A picker layer is open; the command gets step -1":                                       func() bool { return s.picker.open },
		"A picker layer is open; the command gets step 1":                                        func() bool { return s.picker.open },
		"The work screen is shown and no text input has focus; the command gets side left":       work,
		"The work screen is shown and no text input has focus; the command gets side right":      work,
		"The work screen is shown and no text input has focus; the command gets side top":        work,
		"The work screen is shown and no text input has focus; the command gets side bottom":     work,
		"The notice center is open":                                                              func() bool { return s.errors.noticeOpen },
		"The toast list is open; the command gets open false":                                    func() bool { return s.errors.toastListOpen },
		"A native modal menu is open and has keyboard focus":                                     never,

		// This shell draws no settings picker, so no option of one is highlighted and the Space row never holds (F1568).
		"A settings picker is open and has a highlighted option: Space chooses it and runs the command of the option click, which is core.settings.change for a settings value": never,
	}
}

// Registry is the registry of the window, which the exposure of the window answers from.
func (s *Shell) Registry() *Registry { return s.registry }

// Start tells the host that the workbench of the window starts, reads the workspace and tells the host that the window takes events.
func (s *Shell) Start() {
	s.surfaces.holdDetaching(s.options.Detaching())
	s.events.Begin(func() {
		// The window shows the title bar of the frame that it holds: the last frame of the workbench before this one, or, in a new
		// window, the row of the common settings, which the host set before the start. The first screen places its own row when
		// it differs (docs/spec/native-surfaces.md#title-bar-height).
		var chrome windowChrome
		var chromeErr error
		s.calls.CallInOrder("workspace", "windowControls", nil, func(value any, err error) {
			if err == nil {
				chrome, err = decode[windowChrome](value)
			}
			chromeErr = err
		})
		s.calls.CallInOrder("workspace", "workspace", map[string]string{"kind": "snapshot"}, func(value any, err error) {
			if err == nil {
				err = chromeErr
			}
			if err != nil {
				s.StartFailed(err)
				return
			}
			if err := s.adopt(value, chrome); err != nil {
				s.StartFailed(err)
				return
			}
			s.openTabs(func() {
				s.showRequested(func() {
					s.serving = true
					s.options.FirstScreen()
					// The start reads keep one order in every run: the theme (surfaces) answers, then the notice entries are read, which the first draw
					// does not wait for, and the ready report follows their answers (docs/spec/notifications.md#notice-center) and the window on the
					// screen with the first screen (docs/spec/native-host.md#page-start).
					s.calls.AfterOrder(surfaceOrder, func() {
						s.loadNotices()
						s.calls.AfterOrder("notices", func() {
							s.options.OnScreen(func() {
								s.calls.Call("windowReady", nil, func(_ any, err error) {
									if err != nil {
										s.fail(err)
									}
									s.options.Invalidate()
									s.startNotices(func() {
										s.startPlugins(func(installed bool) {
											s.started = true
											// After the application restarts or the window fails, the sessions of surfaces in no layout end.
											s.adoptSessions(s.retainSessions)
											if s.changed || installed {
												s.applyPlugins(func(bool, error) {})
											}
										})
									})
								})
							})
						})
					})
				})
			})
		})
	})
}

// StartFailed ends a start that failed with err: the workbench shows err as its first screen and reports no ready window, as a main
// page that stops its start without reporting ready (docs/spec/native-host.md#page-start).
func (s *Shell) StartFailed(err error) {
	s.fail(err)
	s.options.FirstScreen()
}

// showRequested shows the project that the address of the window names and then runs done. A window whose project is gone, or
// whose project cannot be opened, starts at the project home.
func (s *Shell) showRequested(done func()) {
	if s.options.Project == "" {
		done()
		return
	}
	if s.project(s.options.Project) == nil {
		s.options.Located("", "")
		done()
		return
	}
	s.activateThen(s.options.Project, func(err error) {
		s.failed(err)
		if s.active == "" {
			s.options.Located("", "")
		}
		done()
	})
}

// windowChrome is the answer of windowControls: the area of the window buttons and the height of the title bar, 0 while the window
// shows no title bar, as in full screen.
type windowChrome struct {
	Controls layout.Rect `json:"controls"`
	Row      float32     `json:"row"`
}

// adopt takes the projects of a workspace snapshot, and chrome, the title bar of the window when the workbench starts.
func (s *Shell) adopt(value any, chrome windowChrome) error {
	snapshot, err := decode[struct {
		Projects      []json.RawMessage `json:"projects"`
		Open          []string          `json:"open"`
		ProjectsError *string           `json:"projectsError"`
		SettingsError *string           `json:"settingsError"`
		Common        map[string]any    `json:"common"`
		// The plugin keys of plugin-data.json, or the error of a refused file (docs/spec/plugins.md#plugin-data).
		PluginData      map[string]map[string]json.RawMessage `json:"pluginData"`
		PluginDataError *string                               `json:"pluginDataError"`
	}](value)
	if err != nil {
		return err
	}
	s.takePluginData(snapshot.PluginData, snapshot.PluginDataError)
	// A refused projects.json or settings.json is left out of the snapshot with its error, so the error is shown and the
	// workbench starts without the file (docs/spec/projects.md#settings), as storedFileErrors of packages/workbench/host-store.js.
	for _, refused := range []*string{snapshot.ProjectsError, snapshot.SettingsError} {
		if refused != nil {
			s.fail(errors.New(*refused))
		}
	}
	projects := make([]projectRecord, 0, len(snapshot.Projects))
	for _, raw := range snapshot.Projects {
		record, err := readProject(raw)
		if err != nil {
			return err
		}
		projects = append(projects, record)
	}
	s.projects = projects
	s.takeOpen(snapshot.Open)
	if err := s.beginSettings(snapshot.Common); err != nil {
		return err
	}
	s.surfaces.titlebar = chrome.Row
	s.keepControls(chrome.Controls)
	return nil
}

// decode reads the answer of a host call, which is the value of the handler or its JSON text.
func decode[T any](value any) (T, error) {
	var out T
	encoded, err := json.Marshal(value)
	if err != nil {
		return out, err
	}
	return out, json.Unmarshal(encoded, &out)
}

// fail shows err in the place of the screen and asks for a frame.
func (s *Shell) fail(err error) {
	s.errors.Show(workbenchErrorPlace, err.Error(), "")
	s.options.Invalidate()
}

// showRefusal shows the refusal of an installed plugin: the refusal of a plugin is a notice of its own whose origin is `installed plugin <id>`,
// and a refusal that names no plugin is an error of the workbench (docs/spec/installation.md#serving-installed-plugins).
func (s *Shell) showRefusal(refusal sok.InstalledRefusal) {
	if refusal.Plugin == "" {
		s.fail(errors.New(refusal.Text))
		return
	}
	s.errors.ShowFrom(workbenchErrorPlace, "installed plugin "+refusal.Plugin, refusal.Text, "")
	s.options.Invalidate()
}

// failed shows err as fail does, and nothing without an error: the end of an operation whose caller has no answer to carry it.
func (s *Shell) failed(err error) {
	if err != nil {
		s.fail(err)
	}
}

// project returns the stored project id.
func (s *Shell) project(id string) *projectRecord {
	for i := range s.projects {
		if s.projects[i].ID == id {
			return &s.projects[i]
		}
	}
	return nil
}

// takeOpen takes the projects that a workspace snapshot names as owned by a window.
func (s *Shell) takeOpen(ids []string) {
	s.otherOpen = make(map[string]bool, len(ids))
	for _, id := range ids {
		s.otherOpen[id] = true
	}
}

// isOpen tells whether a window holds the project id, this window or another, as projects.isOpen does.
func (s *Shell) isOpen(id string) bool { return s.windowProjects[id] || s.otherOpen[id] }

// opened returns the project that the window shows, or nil.
func (s *Shell) opened() *projectRecord { return s.project(s.active) }

// returnable is the project that the way back of the project home opens: the shown project, else the project that the `library` address
// parameter names while a window holds it open, as returnable of packages/workbench/projects.js.
func (s *Shell) returnable() *projectRecord {
	if project := s.opened(); project != nil {
		return project
	}
	if s.options.Library == "" || !s.isOpen(s.options.Library) {
		return nil
	}
	return s.project(s.options.Library)
}

// issueID returns a new id of the form of packages/workbench/ids.js from the bytes of source: three letters and six base32 characters.
func issueID(source io.Reader, prefix string, taken func(id string) bool) string {
	const alphabet = "abcdefghijklmnopqrstuvwxyz234567"
	for {
		random := make([]byte, 6)
		if _, err := io.ReadFull(source, random); err != nil {
			panic(err) // The random source of the system ends the program itself on a platform that fails, and a test source never ends.
		}
		id := []byte(prefix)
		for _, value := range random {
			id = append(id, alphabet[int(value)%len(alphabet)])
		}
		if !taken(string(id)) {
			return string(id)
		}
	}
}

func (s *Shell) newProjectID() string {
	return issueID(s.options.Random, "prj-", func(id string) bool { return s.project(id) != nil })
}

func (s *Shell) newSpaceID() string {
	return issueID(s.options.Random, "spc-", func(id string) bool {
		for _, project := range s.projects {
			for _, space := range project.Spaces {
				if space.ID == id {
					return true
				}
			}
		}
		return false
	})
}

func (s *Shell) newTabID() string {
	return issueID(s.options.Random, "tab-", func(id string) bool {
		for _, project := range s.projects {
			// silent: a space whose layout cannot be read has no tab id that a new id could repeat in the shown plane.
			ids, _ := layout.SpaceTabIDs(&project.Project)
			for _, known := range ids {
				if known == id {
					return true
				}
			}
		}
		return s.planeHasTab(id) || s.surfaces.detachHeld(id) || s.closedTabs[id]
	})
}

// baseName is the title of a new project of the folder root: its last element in the form of the root (folder_path.go).
func baseName(root string) string { return lastElement(root) }

// windowView observes the public window port once within a View build. Outside
// that build every caller observes current state; an error is never a fallback.
func (s *Shell) windowView() (WindowView, error) {
	if !s.building {
		return s.options.Window()
	}
	if !s.frameWindowRead {
		s.frameWindow, s.frameWindowFailure = s.options.Window()
		s.frameWindowRead = true
	}
	return s.frameWindow, s.frameWindowFailure
}

// geometrySaveDelay is the time after the last resize of the window before its geometry is saved, as the resize listener of
// packages/workbench/index.html waits.
const geometrySaveDelay = 200

// followSize follows a window that changed its size: the first frame sets the size, which is no resize. A resize stores the action
// marker of the window (docs/spec/performance-trace.md#producers), as the resize listener of packages/workbench/core-exposure.js does,
// and saves the geometry geometrySaveDelay after the last resize, as the resize listener of packages/workbench/index.html does.
func (s *Shell) followSize(width, height float32) {
	size := [2]float32{width, height}
	if size == s.drawnSize {
		return
	}
	resized := s.drawnSize != ([2]float32{})
	s.drawnSize = size
	if !resized {
		return
	}
	s.events.Trace("action", func() map[string]any { return map[string]any{"kind": "resize", "width": width, "height": height} })
	// The timer port of the window is the one of its tab parts; a window without them has no later step.
	if s.tabs == nil {
		return
	}
	if s.geometrySave != nil {
		s.geometrySave()
	}
	// timer after resize: the resizes of one drag coalesce, so the geometry is saved once after they stop.
	s.geometrySave = s.tabs.ports.After(geometrySaveDelay, func() {
		s.geometrySave = nil
		s.saveGeometry(func(err error) {
			if err != nil {
				s.fail(err)
			}
		})
	})
}

// View draws the workbench of the window.
func (s *Shell) View(c *ui.Context) {
	s.drawnRequests.Store(s.frameRequests.Load())
	s.frameWindowRead = false
	s.frameWindow = WindowView{}
	s.frameWindowFailure = nil
	s.building = true
	defer func() {
		// The pass answers the releases that asked for it also when it fails (keyboardDue).
		s.keyboardDue()
		s.building = false
		s.frameWindowRead = false
		s.frameWindow = WindowView{}
		s.frameWindowFailure = nil
	}()
	// The step after the frame gives the statuses of the frame, and an answer that the frame releases (a placement commit) waits for it.
	s.statusesAfterFrame()
	// The spec surfaces apply the messages of their services once before the frame draws them (docs/spec/spec-renderer.md).
	s.specFrame()
	s.exposedFocus.Frame(c)
	s.binder.Frame()
	// The drawn places of the notices report their holds during the frame; a place that the frame does not draw releases its hold.
	s.errors.BeginHolds()
	defer s.errors.EndHolds()
	s.sidebars.Begin()
	clear(s.surfaces.drawn)
	clear(s.picker.drawn)
	clear(s.heads)
	clear(s.surfaces.seated)
	s.surfaces.drawnPlane, s.surfaces.drawnHome = nil, false
	s.surfaces.row = s.chromeHeight()
	width, height := c.Size()
	s.followSize(width, height)
	theme := *c.Theme()
	theme.Background = s.palette.Bg
	theme.Text = s.palette.Fg
	theme.TextMuted = s.palette.Muted
	theme.Border = s.palette.Edge
	theme.Danger = s.palette.No
	theme.FontSize = theme.Rem(1) * float32(s.text.Frame())
	theme.Font = s.fontFamily()
	// The outline of button:focus-visible of the page: inside the edge, in the focus color.
	outline := s.options.Declared.ChromeNumber("focus-outline", "px")
	theme.Focus, theme.FocusRingWidth, theme.FocusRingOffset = s.palette.Focus, float32(outline), -float32(outline)
	c.SetTheme(&theme)
	contentHeight := max(0, height-s.chromeHeight()-s.statusBarHeight())
	s.settingsForFrame(c, width, contentHeight)
	dialogOpen := s.dialogOpen()
	s.textFocused = c.FocusTakesText()
	s.keys.Declare(c)
	// Korean breaks at the spaces, as body of packages/workbench/app.css says. It is inherited, except by an overlay, whose root takes it.
	root := s.drawWindowRoot(c, width, height)
	if dialogOpen {
		// Kept: the workbench behind the dialog changes nothing while the dialog scrolls or types, so its blurred layer is drawn
		// again only when it changes, and a frame of the dialog redraws the dialog alone.
		root.Blur(s.dialogBackdropBlur()).Cache()
	}
	root.Children(func() {
		s.drawChrome(c, width)
		switch {
		case s.settingsTabInFront():
			// The settings tab stands in the content rectangle and no surface of the window is drawn meanwhile, so each surface stays
			// hidden with its session, as a hidden tab keeps it (docs/spec/settings.md#opening-and-closing).
			s.drawSettingsTabPlace(c, width, contentHeight)
		case s.browsing || s.opened() == nil:
			s.drawHome(c, width, contentHeight)
		default:
			s.drawWorkArea(c, width, contentHeight)
		}
		s.drawClosedSettingsHint(c)
		s.drawStatusBar(c, width)
	})
	s.withdrawPlaceholderErrors()
	s.drawLayerSeats(c)
	s.drawViewsBehindDialog(c)
	s.drawDialogSurface(c, width, height)
	if !dialogOpen {
		overlayLayer(c, func() { s.drawErrorToasts(c, width) })
		overlayLayer(c, func() { s.drawNoticeCenter(c, width, height) })
	}
	s.drawPicker(c, width, height)
	s.drawSettingsTabHost(c, width, height)
	s.drawDebug(c, width)
	s.tellBackground()
	s.forgetUnseated()
	s.observeSections()
	s.holdHiddenTabs()
	s.holdServices()
	s.followKeyboard(true)
	s.placeSurfaces()
	s.followKeyboard(false)
	s.clearVisibleNotices()
	s.drawn = true
}
