package workbench

import (
	"math"

	"github.com/egoist/mygo/ui"
)

// The drawing of the settings card from its model (settings_tab_view.go). The scrim and the card stand over the window, and only
// the close button closes the card (docs/spec/native-modals.md).

// settingsPane is what the card measures from its metrics.
type settingsPane struct {
	// The menu takes the lengths of the menu of the settings design (docs/spec/settings.md#menu).
	menuW, menuGap, menuPadY, menuPadX, menuItemH, menuItemPadStart float32
	menuIcon, searchIconX, searchPadStart, searchPadEnd             float32
	// backPadY, backGap and backSpace are the padding, the gap and the space below of the back link (.vs-link.bl-back).
	backPadY, backGap, backSpace       float32
	kbdH, kbdLine, kbdX, kbdR, kbdPadX float32
	// keysGapY and keysGapX are the gaps of the shortcut line of the workspace sidebar group, and keysTop its space under the box.
	keysGapY, keysGapX, keysTop float32
	// inputR, focusRing and hoverEdgeMix are the corner, the focus ring and the hover edge share of .set-input.
	inputR, focusRing, hoverEdgeMix float32
	// inputPadX is the padding of a text input at each side, set-input-pad (.set-input).
	inputPadX float32
	// themePairGap, themeSwatchR, themeBoxR and themeCardR are the gap of the two cards of a theme preview and the corners of the swatch, the
	// preview box and its cards (theme-pair-gap, theme-swatch-r, theme-box-r and theme-card-r).
	themePairGap, themeSwatchR, themeBoxR, themeCardR float32
	// chipH, chipGap and chipR are the height, the gap and the corner of a chip (.set-chip).
	chipH, chipGap, chipR float32
	// chipX is the side of the × of a removable chip, chipRmPad the padding after it, and rIn its corner (.set-chip__x, .set-chip--rm).
	chipX, chipRmPad, rIn float32
	// badgeH, badgePadX, badgeGap, badgeR and badgeMix are the height, the side padding, the gap, the corner and the fill share of a Badge
	// (.set-badge).
	badgeH, badgePadX, badgeGap, badgeR, badgeMix float32
	// btnGap is the gap between the icon and the label of a button, and optHintGap the gap before the hint of an option.
	btnGap, optHintGap                                    float32
	headH, headGap, headPadStart, headPadEnd              float32
	shadowY, shadowBlur, shadowAlpha                      float32
	controlW, rowH, setCardPadY, setCardPadX, gap, indent float32
	// setCardR and setCardGap are the radius of a set card and the gap between its columns (.set-set, docs/spec/settings.md#sidebar-sets).
	setCardR, setCardGap float32
	// setCardNameGap and setCardLineGap are the gap of the head of a set card and the gap between the lines of its body.
	setCardNameGap, setCardLineGap float32
	// toolSearchW and toolMargin are the width of the search and the margin under the toolbar of the page nav:installed.
	toolSearchW, toolMargin float32
	// segPad, segSide, segLabelGap, segR and segOnMix are the padding and the gap of a Segmented, the padding of a segment at each side of
	// its label, the gap before its label, its corner and the rail share of the ring of the chosen segment (.set-segmented).
	segPad, segSide, segLabelGap, segR, segOnMix                                         float32
	scopeGap, scopePadY, scopePadX, scopeMark, nameGap, captionGap, lineHeight, tracking float32
	// helpSize is the size of the footer of a card group, cardPadY and cardPadX the padding of its card.
	helpSize, cardPadY, cardPadX                                                                                           float32
	paneTop, paneX, paneBottom, headPadB, headDescGap, navDot, navR, headSideGap, rowGap, fieldPadY, buttonPadX, fieldPadX float32
	// btnSmPad is the padding of a small button at each side of its label (.set-btn--sm).
	btnSmPad float32
	// fieldH is the height of an input and a select, and buttonSmH the height of a small button (docs/spec/settings.md#controls).
	fieldH, buttonSmH float32
	// stepW is the width of a stepper button and numW the width of the number box of a stepper (docs/spec/settings.md#controls).
	stepW, numW float32
	// numPad is the padding at each side of the number of a stepper (.set-num).
	numPad float32
	// unitInPadL and unitInPadR are the padding before and after the unit inside a stepper (.set-unit-in).
	unitInPadL, unitInPadR                                                 float32
	swatchMinW, gridGap, gridMargin, swatchGap, swatchPad, boxH, boxBorder float32
	railW, pairLeft, pairInset, dotInset, dot                              float32
	// focusOutline is the width of the focus outline of a control, which the page draws inside the control (button:focus-visible of app.css).
	focusOutline float32
	// toggleW and toggleH are the size of a Toggle, and knob and knobInset its knob and the inset of the knob (.set-toggle).
	toggleW, toggleH, knob, knobInset float32
	// The Slider (.set-slider): the gap before the value box, the range, its thumb with the ring of the thumb, and the value box with its
	// paddings, the inset of its unit and the text sizes of the value and the unit.
	sliderGap, rangeMinW, rangeH, rangeR, thumb, thumbRing       float32
	numBoxW, numBoxPadStart, numBoxPadEnd, unitX, textSm, textXs float32
	// The Status (.set-status): the badge column, the vertical and the side padding of a row, and the corner of the list.
	statusBadgeW, statusPadY, statusPadX, statusR float32
	// orderSelectW is the width of the set select of a side list row (the fourth column of .set-side-row).
	orderSelectW float32
	// accountKindW is the width of the kind select of the new account (.set-account__kind), the token set-account-kind-w.
	accountKindW float32
	// browseSortW is the width of the select sort of Browse, the token set-browse-sort-w of the design.
	browseSortW float32
	// chipCountSize is the font size of the count of a category chip, the token set-cat-count-size.
	chipCountSize float32
	// chipOnBorderMix is the accent share of the border of an on category chip, the token set-cat-on-border-mix.
	chipOnBorderMix float32
	// rowPadY and rowPadX are the padding of a row of a section box and of the card of a side list, the design's .c-row and .c-row.wide, and
	// orderRowH the height of a row of the side list.
	rowPadY, rowPadX, orderRowH float32
	// orderPadStart and orderPadEnd are the padding of a row, and orderN the width of its number.
	orderPadStart, orderPadEnd, orderN float32
	// sideN, sideNameW, sideRowMinH and sidePadY, sidePadEnd, sidePadStart are the columns, the height and the padding of a row of a
	// side list, the design's .sl-r.
	sideN, sideNameW, sideRowMinH, sidePadY, sidePadEnd, sidePadStart float32
	// grpDescW is the widest that the description of a section is (.set-group__desc).
	grpDescW float32
	// footH is the height of the foot of the tab with its rule, and footPadX its side padding; toastH is the height of the undo toast,
	// toastPadL its start padding, toastPadR its end padding and toastR its radius (.set-foot and .set-toast, docs/spec/settings.md#saving-and-undo).
	footH, footPadX, toastH, toastPadL, toastPadR, toastR float32
	// columnGap is the gap between the label and the control of a row. A section of a declared page is the group of the design
	// (.c-grp): its gap below, the gap and the indent of its label and its description, and the box of its rows with its radius and the
	// gap between label and control; a row of the box has the padding rowPadY and rowPadX (docs/spec/settings.md#pages).
	columnGap, grpTitleGap, grpTextGap, grpIndent, boxR, boxColumnGap float32
}

// rowMinHeight is the least height of a row's content. set-row-h is the height of the whole row including its padding, as the web
// .set-row sets it with border-box sizing, so the content minimum is set-row-h less the padding above and below.
func (p settingsPane) rowMinHeight() float32 {
	return p.rowH - 2*p.rowPadY
}

func (s *Shell) readSettingsPane() settingsPane {
	metric := func(name string) float32 {
		return float32(s.options.Declared.ChromeNumber(name, "px"))
	}
	// A share is a declared percentage; the declaration that the window loaded holds each metric that the pane reads.
	share := func(name string) float32 {
		value, ok := s.options.Declared.Share(name)
		if !ok {
			panic("the chrome metric " + name + " has no share")
		}
		return float32(value)
	}
	return settingsPane{
		menuW: metric("set-menu-w"), menuGap: metric("set-menu-gap"), menuPadY: metric("set-menu-pad-y"), menuPadX: metric("set-menu-pad-x"),
		menuItemH: metric("set-menu-item-h"), menuItemPadStart: metric("set-menu-item-pad-start"), menuIcon: metric("set-menu-icon"), backPadY: metric("set-back-pad-y"), backGap: metric("set-back-gap"), backSpace: metric("set-back-space"),
		inputR: metric("set-r"), inputPadX: metric("set-input-pad"), themePairGap: metric("theme-pair-gap"), themeSwatchR: metric("theme-swatch-r"), themeBoxR: metric("theme-box-r"), themeCardR: metric("theme-card-r"), chipH: metric("set-chip-h"), chipGap: metric("set-chip-gap"), chipR: metric("set-r-chip"), chipX: metric("set-chip-x"), chipRmPad: metric("set-chip-rm-pad"), rIn: metric("set-r-in"), badgeH: metric("set-badge-h"), badgePadX: metric("set-badge-pad"), badgeGap: metric("space-1"), badgeR: metric("set-r-pill"), badgeMix: share("set-badge-mix"), focusRing: metric("set-focus-ring"), hoverEdgeMix: share("set-hover-edge-mix"),
		kbdH: metric("set-kbd-h"), kbdLine: metric("set-kbd-line"), kbdX: metric("set-kbd-x"), kbdR: metric("set-r-in"), kbdPadX: metric("space-1"),
		keysGapY: metric("set-keys-gap-y"), keysGapX: metric("set-keys-gap-x"), keysTop: metric("space-2"),
		btnGap: metric("set-btn-gap"), optHintGap: metric("set-opt-hint-gap"),
		searchIconX: metric("set-search-icon-x"), searchPadStart: metric("set-search-pad-start"), searchPadEnd: metric("set-search-pad-end"),
		headH: metric("set-card-head-h"), headGap: metric("set-card-head-gap"), headPadStart: metric("set-card-head-pad-start"), headPadEnd: metric("set-card-head-pad-end"),
		shadowY: metric("set-card-shadow-y"), shadowBlur: metric("set-card-shadow-blur"), shadowAlpha: metric("set-card-shadow-alpha"),
		setCardNameGap: metric("set-card-name-gap"), setCardLineGap: metric("set-card-line-gap"),
		toolSearchW: metric("set-tool-search-w"), toolMargin: metric("space-3"),
		controlW: metric("set-control-w"), rowH: metric("set-row-h"), setCardPadY: metric("set-card-pad-y"), setCardPadX: metric("set-card-pad-x"), setCardR: metric("set-card-r"), setCardGap: metric("set-card-gap"), gap: metric("set-grp-gap"),
		indent: metric("space-3"),
		segPad: metric("set-seg-pad"), segSide: metric("set-seg-b-pad"), segLabelGap: metric("set-seg-b-gap"), segR: metric("set-r-in"), segOnMix: share("set-seg-on-mix"),
		scopeGap: metric("space-4"), scopePadY: metric("space-2"), scopePadX: metric("space-1"), scopeMark: metric("scope-tab-mark"),
		paneTop: metric("space-4"), paneX: metric("set-pad-x"), paneBottom: metric("set-pane-pad-b"), headPadB: metric("set-head-pad-b"), headDescGap: metric("set-head-desc-gap"), navDot: metric("set-dot"), navR: metric("set-r"), headSideGap: metric("space-4"), rowGap: metric("space-2"),
		btnSmPad: metric("set-btn-sm-pad"), fieldH: metric("field-h"), stepW: metric("set-step-w"), unitInPadL: metric("set-unit-in-pad-start"), unitInPadR: metric("space-2"), numW: metric("set-num"), numPad: metric("set-num-pad"), buttonSmH: metric("button-sm-h"), fieldPadY: metric("field-pad-y"), buttonPadX: metric("space-3"), fieldPadX: metric("space-2"),
		swatchMinW: metric("theme-swatch-min-w"), gridGap: metric("theme-grid-gap"), gridMargin: metric("theme-grid-margin"), swatchGap: metric("theme-swatch-gap"),
		swatchPad: metric("theme-swatch-pad"), boxH: metric("theme-box-h"), boxBorder: metric("theme-box-border"), railW: metric("theme-rail-w"),
		pairLeft: metric("theme-pair-left"), pairInset: metric("theme-pair-inset"), dotInset: metric("theme-dot-inset"), dot: metric("theme-dot"),
		toggleW: metric("set-toggle-w"), toggleH: metric("set-toggle-h"), knobInset: metric("set-knob-inset"), knob: metric("set-knob"),
		statusBadgeW: metric("set-status-badge-w"), statusPadY: metric("set-status-pad-y"), statusPadX: metric("set-input-pad"), statusR: metric("set-status-r"),
		sliderGap: metric("set-slider-gap"), rangeMinW: metric("set-range-min-w"), rangeH: metric("set-range-h"), rangeR: metric("set-range-r"),
		thumb: metric("set-range-thumb"), thumbRing: metric("set-range-thumb-ring"), numBoxW: metric("set-num-w"), numBoxPadStart: metric("set-num-box-pad-start"),
		numBoxPadEnd: metric("set-num-box-pad-end"), unitX: metric("set-unit-x"), textSm: metric("set-text-sm"), textXs: metric("set-text-xs"),
		focusOutline: metric("focus-outline"), orderSelectW: metric("set-order-select-w"), accountKindW: metric("set-account-kind-w"), browseSortW: metric("set-browse-sort-w"),
		chipCountSize: metric("set-cat-count-size"), chipOnBorderMix: share("set-cat-on-border-mix"),
		rowPadY: metric("set-row-pad-y"), rowPadX: metric("set-row-pad-x"), orderRowH: metric("set-order-row-h"),
		orderPadStart: metric("set-order-pad-start"), orderPadEnd: metric("set-order-pad-end"), orderN: metric("set-order-n"),
		sideN: metric("set-side-n"), sideNameW: metric("set-side-name-w"), sideRowMinH: metric("set-side-row-min-h"), sidePadY: metric("set-side-pad-y"),
		sidePadEnd: metric("set-side-pad-end"), sidePadStart: metric("set-side-pad-start"), grpDescW: metric("set-grp-d-w"),
		footH: metric("set-foot-h"), footPadX: metric("space-4"), toastH: metric("set-toast-h"), toastPadL: metric("set-toast-pad-l"), toastPadR: metric("space-1"), toastR: metric("set-r"),
		columnGap: metric("space-2"), grpTitleGap: metric("set-grp-t-gap"), grpTextGap: metric("set-grp-d-gap"),
		grpIndent: metric("set-grp-indent"), boxR: metric("set-box-r"),
		boxColumnGap: metric("set-row-gap"),
		nameGap:      metric("space-1"), captionGap: metric("set-caption-gap"), lineHeight: metric("line-height"), tracking: s.sectionTracking(),
		helpSize: metric("set-text-help"), cardPadY: metric("space-2"), cardPadX: metric("space-3"),
	}
}

// shownAccountPlugins returns the plugins whose accounts the settings tab shows: each loaded plugin that declares accounts on the agent
// page, and the plugin of a plugin page when it declares accounts.
func (s *Shell) shownAccountPlugins() []string {
	w := &s.settingsTab
	if !w.open {
		return nil
	}
	switch {
	case w.page == "agents":
		return s.declaringPlugins()
	case w.page == "plugin" && s.accounts.Declares(w.chosen):
		return []string{w.chosen}
	}
	return nil
}

// declaringPlugins returns the ids of the loaded plugins that declare accounts, in the order of the loaded plugins.
func (s *Shell) declaringPlugins() []string {
	var ids []string
	for _, plugin := range s.plugins {
		if s.accounts.Declares(plugin.ID) {
			ids = append(ids, plugin.ID)
		}
	}
	return ids
}

// settingsForFrame updates the model of the tab before the window chooses its foreground focus scope. The model is built again only when
// its key changed (docs/spec/settings.md#performance).
func (s *Shell) settingsForFrame(c *ui.Context, width, height float32) {
	w := &s.settingsTab
	w.width, w.height = float64(width), float64(height)
	w.locale = c.Locale()
	s.tellLanguage(w.locale)
	// Showing the agent page reads the setup parts (docs/spec/settings.md#agents); the page stands in the common scope while no
	// project is selected.
	s.setupOperations.Show(w.open && w.page == "agents" && (w.scope == "common" || s.settings.Project() == ""))
	// Showing the agent page or a plugin page reads the accounts of the shown plugins (docs/spec/plugins.md#accounts).
	s.accounts.Show(s.shownAccountPlugins())
	if !w.open {
		w.model = nil
		return
	}
	if _, err := s.settingsModelNow(); err != nil {
		s.closeSettings()
		s.setupOperations.Show(false)
		s.accounts.Show(nil)
		s.fail(err)
	}
}

// declaringPlugins returns the ids of the loaded plugins that declare accounts, in the order of the loaded plugins.
func (s *Shell) declaringPlugins() []string {
	var ids []string
	for _, plugin := range s.plugins {
		if s.accounts.Declares(plugin.ID) {
			ids = append(ids, plugin.ID)
		}
	}
	return ids
}

// settingsModelNow returns the model of the current state. It builds the model only when the key of the state changed.
func (s *Shell) settingsModelNow() (*settingsModel, error) {
	w := &s.settingsTab
	key := s.settingsKeyOf(w.locale)
	if w.model == nil || w.key != key {
		model, err := s.settingsBuild()
		if err != nil {
			return nil, err
		}
		w.model, w.key = model, key
	}
	// The tab follows the statuses of the shown page only while it is open (docs/spec/settings.md#declarations).
	if w.open {
		s.observeSources(w.model.sources)
	}
	return w.model, nil
}

// settingsKeyOf returns the key of the model of the current state. The plugins are fixed for the life of the window, so len(s.plugins)
// is a sufficient key.
func (s *Shell) settingsKeyOf(locale string) settingsKey {
	w := &s.settingsTab
	// The operation of a plugin is part of the key, so a running action and its end redraw the plugin rows (docs/spec/settings.md#plugins).
	var operation PluginOperation
	if current := s.pluginOperations.Status().Operation; current != nil {
		operation = *current
	}
	return settingsKey{
		inputs: w.inputs, setup: s.setupOperations.Generation(), plugins: len(s.plugins), operation: operation,
		locale: locale, project: s.settings.Project(),
		page: w.page, scope: w.scope, query: w.query, find: w.find, filter: w.filter, chosen: w.chosen, editing: w.editing, browse: w.browse, confirm: w.confirm,
		accountDrafts: w.accountDraftsVersion,
	}
}

// settingsFootHeight is the height of the foot of the tab with its rule, set-foot-h of the settings design, which the foot keeps when the
// undo toast comes and goes (docs/spec/settings.md#saving-and-undo).
func (s *Shell) settingsFootHeight(pane settingsPane) float32 {
	return pane.footH
}

// settingsFootRow keys the foot row of the settings tab, which is not an element of the exposure.
type settingsFootRow struct{}

// settingsFont is the UI font of the declaration, in which the settings tab draws its text and its fields (docs/spec/settings.md#pages).
func (s *Shell) settingsFont() string { return s.options.Declared.ChromeValue("ui-font") }

// settingsMono is the UI mono font of the declaration, in which the settings tab draws values: theme names, option hints, numbers and
// addresses (docs/spec/settings.md#controls).
func (s *Shell) settingsMono() string { return s.options.Declared.ChromeValue("ui-mono-font") }

// settingsPlain are the plain controls of the settings tab, which draw their text in the UI font as the fields of the web tab inherit it.
func (s *Shell) settingsPlain() PlainControls {
	plain := s.plainControls()
	plain.Font = s.settingsFont()
	return plain
}

// settingsFont is the UI font of the declaration, in which the settings tab draws its text and its fields (docs/spec/settings.md#pages).
func (s *Shell) settingsFont() string { return s.options.Declared.ChromeValue("ui-font") }

// settingsPlain are the plain controls of the settings tab, which draw their text in the UI font as the fields of the web tab inherit it.
func (s *Shell) settingsPlain() PlainControls {
	plain := s.plainControls()
	plain.Font = s.settingsFont()
	return plain
}

// settingsText is the size of the settings text metric name at the size setting, as the text of the design grows with the page.
func (s *Shell) settingsText(name string) float32 {
	return float32(s.settings.Value("size").(float64)) * float32(s.options.Declared.ChromeNumber(name, "px")) / s.metrics.textBase
}

// settingsTabInFront tells whether the settings tab is in front. The chrome of the window draws the tab only while this is true.
func (s *Shell) settingsTabInFront() bool { return s.settingsTab.open && s.settingsTab.front }

// designIcon is the declared settings icon of name on the 16 viewBox with the stroke of the settings design, the designIcon of
// packages/workbench/icons.js.
func (s *Shell) designIcon(name string) *ui.SVG {
	return s.declaredIcon("0 0 16 16", `fill="none" stroke="currentColor" stroke-width="1.6"`, s.options.Declared.Icons[name])
}

// keepReveal ends the reveal of a group when a person scrolled the pane since the last draw. The reveal writes its offset in the
// frame that it moves the pane, and the ui records that offset in the ScrollState (Revealed, RevealX, RevealY); a reveal that moved
// nothing leaves the offset of the last draw. A change of the offset that neither left is the scroll of a person, which is what the
// reveal must not undo. Until then the group is kept in view in every frame, so a resize that moves it out of view brings it back.
func (w *settingsTab) keepReveal() {
	if w.revealGroup == "" {
		return
	}
	cur := [2]float32{w.scroll.X, w.scroll.Y}
	left := w.revealLeft
	if w.scroll.Revealed {
		left = [2]float32{w.scroll.RevealX, w.scroll.RevealY}
	}
	if w.revealDrawn && cur != left {
		w.revealGroup = ""
		return
	}
	w.revealDrawn, w.revealLeft = true, cur
}

// item is the key of a control among those of its name.
func (c *SettingsControl) item() string {
	if c.Key == nil {
		return ""
	}
	return *c.Key
}

// run runs the command of the control, with value in its parameter when the control takes one.
func (s *Shell) runControl(control *SettingsControl, value any) {
	params := make(map[string]any, len(control.Command.Params)+1)
	for key, param := range control.Command.Params {
		params[key] = param
	}
	if control.param != "" {
		params[control.param] = value
	}
	s.binder.run(control.Command.Name, params)
}

// sliderDrag is a slider of the settings that the pointer drags: the item of its control and the value that the drag reached.
type sliderDrag struct {
	item  string
	value float64
}

// stepperTargets is the value that the minus and the plus of a stepper set: the value one step lower or higher, held within the bounds.
func stepperTargets(value, step, lo, hi float64) (down, up float64) {
	return math.Max(lo, value-step), math.Min(hi, value+step)
}

// badgeColor returns the theme token of a badge tone. A tone outside ok, warn, acc and neutral stops the drawing, because
// err is not a tone (docs/spec/settings.md#controls) and an unknown tone is a defect of the builder.
func (s *Shell) badgeColor(tone string) ui.Color {
	switch tone {
	case "ok":
		return s.palette.Ok
	case "acc":
		return s.palette.Rail
	case "warn":
		return s.palette.Focus
	case "neutral":
		return s.palette.Muted
	}
	panic(fmt.Sprintf("badge tone %q is not one of ok, warn, acc, neutral", tone))
}

// over is the color of top laid over base, as a background color over another; a transparent base shows top alone.
func over(base, top ui.Color) ui.Color {
	if base.A == 0 {
		return top
	}
	opaque := top
	opaque.A = base.A
	return mixed(opaque, base, float32(top.A)/255)
}

// snapStep returns value at the nearest multiple of step; a step of zero or less takes the nearest integer. The sliders of the
// settings tab use it on release, so the stored value is a multiple of the step of its row (docs/spec/settings.md#controls).
func snapStep(value, step float64) float64 {
	if step <= 0 {
		return math.Round(value)
	}
	return math.Round(value/step) * step
}

// over is the color of top laid over base, as a background color over another; a transparent base shows top alone.
func over(base, top ui.Color) ui.Color {
	if base.A == 0 {
		return top
	}
	opaque := top
	opaque.A = base.A
	return mixed(opaque, base, float32(top.A)/255)
}

// over is the color of top laid over base, as a background color over another; a transparent base shows top alone.
func over(base, top ui.Color) ui.Color {
	if base.A == 0 {
		return top
	}
	opaque := top
	opaque.A = base.A
	return mixed(opaque, base, float32(top.A)/255)
}

// over is the color of top laid over base, as a background color over another; a transparent base shows top alone.
func over(base, top ui.Color) ui.Color {
	if base.A == 0 {
		return top
	}
	opaque := top
	opaque.A = base.A
	return mixed(opaque, base, float32(top.A)/255)
}

// over is the color of top laid over base, as a background color over another; a transparent base shows top alone.
func over(base, top ui.Color) ui.Color {
	if base.A == 0 {
		return top
	}
	opaque := top
	opaque.A = base.A
	return mixed(opaque, base, float32(top.A)/255)
}
