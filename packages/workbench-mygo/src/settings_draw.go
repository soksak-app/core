package workbench

import (
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/egoist/mygo/ui"
)

// The drawing of the settings card from its model (settings_tab_view.go). The scrim and the card stand over the window, and only
// the close button closes the card (docs/spec/native-modals.md).

// settingsPane is what the card measures from its metrics.
type settingsPane struct {
	// The menu takes the lengths of the menu of the settings design (docs/spec/settings.md#menu).
	menuW, menuGap, menuPadY, menuPadX, menuItemH, menuItemPadStart float32
	menuIcon, searchIconX, searchPadStart, searchPadEnd             float32
	kbdH, kbdLine, kbdX, kbdR, kbdPadX                              float32
	// inputR, focusRing and hoverEdgeMix are the corner, the focus ring and the hover edge share of .set-input.
	inputR, focusRing, hoverEdgeMix float32
	// setR, setPadY, setPadX and setGap are the corner, the padding and the column gap of the set card .set-set.
	setR, setPadY, setPadX, setGap float32
	// setHeadGap and setLineGap are the gap of the head of a set card and the gap between the lines of its body.
	setHeadGap, setLineGap float32
	// toolSearchW and toolMargin are the width of the search and the margin under the toolbar of 설치됨.
	toolSearchW, toolMargin                                                              float32
	headH, headGap, headPadStart, headPadEnd                                             float32
	shadowY, shadowBlur, shadowAlpha                                                     float32
	controlW, rowH, gap, indent                                                          float32
	segGap, segPad, segButtonPadY, segButtonPadX                                         float32
	scopeGap, scopePadY, scopePadX, scopeMark, nameGap, captionGap, lineHeight, tracking float32
	// helpSize is the size of the footer of a sidebar group.
	helpSize                                                                         float32
	paneTop, paneX, paneBottom, rowGap, fieldPadY, buttonPadX, fieldPadX, arrowInset float32
	// fieldH is the height of an input and a select, and buttonSmH the height of a small button (docs/spec/settings.md#controls).
	fieldH, buttonSmH float32
	// buttonGap is the gap between the icon and the label of a button and of an option, and hintGap the room before the hint of an
	// option (docs/spec/settings.md#controls).
	buttonGap, hintGap float32
	// footH is the height of the foot of the tab and footPadX its side padding; toastH is the height of the undo toast and toastPadStart
	// and toastPadEnd its paddings (docs/spec/settings.md#saving-and-undo).
	footH, footPadX, toastH, toastPadStart, toastPadEnd float32
	// columnGap is the gap between the label and the control of a row. A section of a declared page is the group of the design
	// (.c-grp): its gap below, the gap and the indent of its label and its description, and the box of its rows with its radius, the
	// padding of a row and the gap between label and control (docs/spec/settings.md#pages).
	columnGap, grpGap, grpTitleGap, grpTextGap, grpIndent, boxR, boxRowPadY, boxRowPadX, boxColumnGap float32
	// The number box of a slider (.set-num-w, .set-num-box, .set-unit): its width, the paddings of its text and the end of its unit.
	numW, numPadStart, numPadEnd, unitX                                    float32
	swatchMinW, gridGap, gridMargin, swatchGap, swatchPad, boxH, boxBorder float32
	railW, pairLeft, pairInset, dotInset, dot                              float32
	focusOutline                                                           float32
	// The switch is the Toggle of the design (.set-toggle): its width, height and pill radius, and its knob and the inset of the knob.
	toggleW, toggleH, toggleR, knob, knobInset, slideGap, trackH, thumb float32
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
		menuItemH: metric("set-menu-item-h"), menuItemPadStart: metric("set-menu-item-pad-start"), menuIcon: metric("set-menu-icon"),
		toolSearchW: metric("set-tool-search-w"), toolMargin: metric("space-3"),
		setHeadGap: metric("set-set-head-gap"), setLineGap: metric("set-set-line-gap"),
		setR: metric("set-set-r"), setPadY: metric("set-set-pad-y"), setPadX: metric("set-set-pad-x"), setGap: metric("set-set-gap"),
		inputR: metric("set-r"), focusRing: metric("set-focus-ring"), hoverEdgeMix: share("set-hover-edge-mix"),
		kbdH: metric("set-kbd-h"), kbdLine: metric("set-kbd-line"), kbdX: metric("set-kbd-x"), kbdR: metric("set-r-in"), kbdPadX: metric("space-1"),
		searchIconX: metric("set-search-icon-x"), searchPadStart: metric("set-search-pad-start"), searchPadEnd: metric("set-search-pad-end"),
		headH: metric("set-card-head-h"), headGap: metric("set-card-head-gap"), headPadStart: metric("set-card-head-pad-start"), headPadEnd: metric("set-card-head-pad-end"),
		shadowY: metric("set-card-shadow-y"), shadowBlur: metric("set-card-shadow-blur"), shadowAlpha: metric("set-card-shadow-alpha"),
		controlW: metric("set-control-w"), rowH: metric("set-row-h"), gap: metric("set-group-gap"),
		indent: metric("space-3"),
		segGap: metric("seg-gap"), segPad: metric("seg-pad"), segButtonPadY: metric("seg-button-pad-y"), segButtonPadX: metric("seg-button-pad-x"),
		scopeGap: metric("space-4"), scopePadY: metric("space-2"), scopePadX: metric("space-1"), scopeMark: metric("scope-tab-mark"),
		paneTop: metric("set-pane-pad-top"), paneX: metric("set-pane-pad-x"), paneBottom: metric("set-pane-pad-bottom"), rowGap: metric("space-2"),
		fieldH: metric("field-h"), buttonSmH: metric("button-sm-h"), buttonGap: metric("set-btn-gap"), hintGap: metric("set-opt-hint-gap"),
		footH: metric("set-foot-h"), footPadX: metric("space-4"), toastH: metric("set-toast-h"), toastPadStart: metric("set-toast-pad-l"),
		toastPadEnd: metric("space-1"), columnGap: metric("space-2"), grpGap: metric("set-grp-gap"), grpTitleGap: metric("set-grp-t-gap"),
		grpTextGap: metric("set-grp-d-gap"), grpIndent: metric("set-grp-indent"), boxR: metric("set-box-r"), boxRowPadY: metric("set-row-pad-y"),
		boxRowPadX: metric("set-row-pad-x"), boxColumnGap: metric("set-row-gap"), numW: metric("set-num-w"), numPadStart: metric("set-num-box-pad-start"),
		numPadEnd: metric("set-num-box-pad-end"), unitX: metric("set-unit-x"), fieldPadY: metric("field-pad-y"), buttonPadX: metric("space-3"), fieldPadX: metric("space-2"), arrowInset: metric("select-arrow-inset"),
		swatchMinW: metric("theme-swatch-min-w"), gridGap: metric("theme-grid-gap"), gridMargin: metric("theme-grid-margin"), swatchGap: metric("theme-swatch-gap"),
		swatchPad: metric("theme-swatch-pad"), boxH: metric("theme-box-h"), boxBorder: metric("theme-box-border"), railW: metric("theme-rail-w"),
		pairLeft: metric("theme-pair-left"), pairInset: metric("theme-pair-inset"), dotInset: metric("theme-dot-inset"), dot: metric("theme-dot"),
		toggleW: metric("set-toggle-w"), toggleH: metric("set-toggle-h"), toggleR: metric("set-r-pill"), knob: metric("set-knob"), knobInset: metric("set-knob-inset"),
		focusOutline: metric("focus-outline"), slideGap: metric("slide-gap"), trackH: metric("slide-track-h"), thumb: metric("slide-thumb"),

		nameGap: metric("space-1"), captionGap: metric("set-caption-gap"), lineHeight: metric("line-height"), tracking: s.sectionTracking(),
		helpSize: metric("set-text-help"),
	}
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
	// Showing the plugin page reads the accounts of the plugin (docs/spec/plugins.md#accounts).
	shown := ""
	if w.open && w.page == "plugin" {
		shown = w.chosen
	}
	s.accounts.Show(shown)
	if !w.open {
		w.model = nil
		return
	}
	if _, err := s.settingsModelNow(); err != nil {
		s.closeSettings()
		s.setupOperations.Show(false)
		s.accounts.Show("")
		s.fail(err)
	}
}

// settingsModelNow returns the model of the current state. It builds the model only when the key of the state changed.
func (s *Shell) settingsModelNow() (*settingsModel, error) {
	w := &s.settingsTab
	key := s.settingsKeyOf(w.locale)
	if w.model != nil && w.key == key {
		return w.model, nil
	}
	model, err := s.settingsBuild()
	if err != nil {
		return nil, err
	}
	w.model, w.key = model, key
	return model, nil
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
		accountPlugin: w.accountPlugin, accountName: w.accountName, accountKind: w.accountKind,
		accountEdit: w.accountEdit, accountEditName: w.accountEditName,
	}
}

// drawSettingsTab draws the settings tab into rect of the frame while the tab is in front (settingsTabInFront). The menu stands at the
// left of the rect and the page at its right; the tab has no scrim, no card and no drag (docs/spec/settings.md#opening-and-closing).
func (s *Shell) drawSettingsTab(c *ui.Context, rect ui.Rect) {
	model := s.settingsTab.model
	if !s.settingsTabInFront() || model == nil {
		return
	}
	pane := s.readSettingsPane()
	tab := s.exposedBox(c, "core.settings-tab", "", "")
	// The tab draws its text in the UI font of the declaration, as the settings design draws it in its sans font (docs/spec/settings.md#pages).
	tab.Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).Background(s.palette.Card).Font(s.settingsFont()).Clip().Row().Children(func() {
		s.drawSettingsMenu(c, model, pane)
		// The head takes the height of its content, the foot its own height, and the body the room between them.
		ui.Column(c).FillWidth().Height(rect.H).Children(func() {
			width := rect.W - pane.menuW
			s.drawSettingsHead(c, model, width, pane)
			s.drawSettingsBody(c, model, width, pane)
			s.drawSettingsFoot(c, width, s.settingsFootHeight(pane), pane)
		})
	})
}

// exposedBox is a box with an element name that takes no input.
func (s *Shell) exposedBox(c *ui.Context, name, command, item string) ui.Element {
	return ui.Box(c.Key(Exposed{Name: name, Command: command, Item: item}))
}

// settingsFootHeight is the height of the foot of the tab with its rule, set-foot-h of the settings design, which the foot keeps when the
// undo toast comes and goes (docs/spec/settings.md#saving-and-undo).
func (s *Shell) settingsFootHeight(pane settingsPane) float32 {
	return pane.footH
}

// drawSettingsFoot draws the foot of the tab, the .set-foot of the web tab under its rule: the saving line at its start, and the undo
// toast at its end while one is shown (docs/spec/settings.md#saving-and-undo).
func (s *Shell) drawSettingsFoot(c *ui.Context, width, height float32, pane settingsPane) {
	ui.Column(c).Size(width, height).Shrink(0).Children(func() {
		ui.Box(c).Height(s.palette.BorderWidth).FillWidth().Shrink(0).Background(s.palette.Rule)
		// .c-foot of the design: the ok icon in the ok tone and the saving line in the muted help text, and the toast at the end.
		ui.Row(c).FillWidth().Grow(1).Padding(0, pane.footPadX, 0, pane.footPadX).AlignItems(ui.Center).Gap(pane.rowGap).Children(func() {
			ui.Icon(c, s.designIcon("badge-ok")).Size(pane.menuIcon, pane.menuIcon).Shrink(0).TextColor(s.badgeColor("ok"))
			ui.Text(c, "바꾼 값은 바로 저장된다").NoWrap().Shrink(0).FontSize(s.settingsText("set-text-help")).TextColor(s.palette.Muted)
			ui.Box(c).Grow(1)
			if s.settingsTab.undo != nil {
				s.drawSettingsToast(c, pane)
			}
		})
	})
}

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

// settingsText is the size of the settings text metric name at the size setting, as the text of the design grows with the page.
func (s *Shell) settingsText(name string) float32 {
	return float32(s.settings.Value("size").(float64)) * float32(s.options.Declared.ChromeNumber(name, "px")) / s.metrics.textBase
}

// drawSettingsToast draws the undo toast: its text and the Undo button, which runs core.settings-tab.undo (docs/spec/settings.md#saving-and-undo).
func (s *Shell) drawSettingsToast(c *ui.Context, pane settingsPane) {
	text := s.settingsTab.undo.text
	// The row is a status with the text as its label, so the element tree keeps it (an unnamed container is not kept).
	// .c-toast of the design: one box of set-toast-h on the card with the edge, the text and the ghost sm button 되돌리기.
	row := ui.Row(s.binder.Name(c, "core.settings-tab.toast", "")).Role(ui.RoleStatus).Label(text).Shrink(1).MinWidth(0).Height(pane.toastH).
		Padding(0, pane.toastPadEnd, 0, pane.toastPadStart).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.radiusSmall()).Background(s.palette.Card)
	row.AlignItems(ui.Center).Gap(pane.rowGap).Children(func() {
		ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.textControl()).TextColor(s.palette.Fg)
		s.drawButton(c, &SettingsControl{Name: "core.settings-tab.undo", Label: "되돌리기", Command: settingCommand("core.settings-tab.undo", nil),
			kind: controlButton, small: true, variant: "ghost"}, pane)
	})
}

// settingsTabInFront tells whether the settings tab is in front. The chrome of the window draws the tab only while this is true.
func (s *Shell) settingsTabInFront() bool { return s.settingsTab.open }

// drawSettingsHead draws the title of the page, its description and the scope control with the folder caption of the project scope.
func (s *Shell) drawSettingsHead(c *ui.Context, model *settingsModel, width float32, pane settingsPane) {
	w := &s.settingsTab
	// The head has the height of its content, so the pane below it covers none of its lines (docs/spec/settings.md#pages).
	head := ui.Column(c).Width(width).Shrink(0).Padding(pane.paneTop, pane.paneX, 0, pane.paneX)
	head.Children(func() {
		if plugin := model.pluginHead; plugin != nil {
			// The page of a plugin draws its name and its description once, here (docs/spec/settings.md#plugin-page).
			ui.Row(c).Children(func() { s.drawControl(c, plugin.back, pane) })
			ui.Text(c, plugin.name).FontSize(s.textControl()).TextColor(s.palette.Fg)
			for index, line := range plugin.about {
				ui.Text(s.binder.Name(c, "core.settings-tab.plugins.about", fmt.Sprint(index)), line).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
			}
		} else {
			ui.Text(c, settingsPageTitle(w)).FontSize(s.textControl()).TextColor(s.palette.Fg)
			if description := settingsPageDescription(w.page); description != "" {
				ui.Text(c, description).FontSize(s.textSmall()).TextColor(s.palette.Muted)
			}
		}
		if model.headBadge != nil {
			ui.Row(c).FillWidth().Margin(0, 0, pane.scopeGap, 0).Children(func() {
				s.drawControl(c, model.headBadge, pane)
			})
		}
		if len(model.scopes) > 0 {
			ui.Row(c).FillWidth().Gap(pane.scopeGap).Margin(0, 0, pane.scopeGap, 0).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Edge).Role(ui.RoleGroup).Label("설정 범위").Children(func() {
				for _, control := range model.scopes {
					s.drawSettingsScope(c, control, pane)
				}
			})
		}
		if model.folder != "" {
			ui.Text(s.binder.Name(c, "core.settings-tab.folder", ""), model.folder).LineHeight(s.metrics.lineHeight).TextColor(s.palette.Muted).FontSize(s.textSmall()).Margin(0, 0, pane.captionGap, 0)
		}
	})
}

// drawSettingsMenu draws the menu at the left of the tab as the menu of the settings design: the search field on top, the group 설정 with
// the core pages, the group 플러그인 with the list pages, and the group of the plugins with settings (docs/spec/settings.md#menu).
func (s *Shell) drawSettingsMenu(c *ui.Context, model *settingsModel, pane settingsPane) {
	ui.Column(c).Width(pane.menuW).Shrink(0).FillHeight().Justify(ui.Start).Gap(pane.menuGap).Padding(pane.menuPadY, pane.menuPadX).
		BorderWidth(0, s.palette.BorderWidth, 0, 0).BorderColor(s.palette.Rule).Children(func() {
		s.drawSearchControl(c, model.find)
		group := ""
		for _, control := range model.nav {
			if control.menuGroup != group {
				group = control.menuGroup
				s.drawMenuLabel(c, group, pane)
			}
			s.drawSettingsNavItem(c, control, pane)
		}
	})
}

// drawMenuLabel draws the label of a group of the menu, the .set-menu__label of packages/workbench/settings.css.
func (s *Shell) drawMenuLabel(c *ui.Context, label string, pane settingsPane) {
	m := s.metrics
	ui.Text(c, label).Bold().FontSize(s.textSmall()).TextColor(s.palette.Muted).
		Padding(m.space3, pane.menuItemPadStart, m.space1, pane.menuItemPadStart)
}

// designIcon is the declared settings icon of name on the 16 viewBox with the stroke of the settings design, the designIcon of
// packages/workbench/icons.js.
func (s *Shell) designIcon(name string) *ui.SVG {
	return s.declaredIcon("0 0 16 16", `fill="none" stroke="currentColor" stroke-width="1.6"`, s.options.Declared.Icons[name])
}

// drawSettingsNavItem draws an item of the menu, the .set-button--nav of packages/workbench/settings.css: its icon, its name, and its
// badge, count or dot at the end; the shown page is bold on the selection color.
func (s *Shell) drawSettingsNavItem(c *ui.Context, control *SettingsControl, pane settingsPane) {
	m := s.metrics
	on := control.On != nil && *control.On
	button := s.binder.Press(c, control.Name, control.Command.Name, control.item(), control.Command.Params)
	button.FillWidth().Height(pane.menuItemH).Shrink(0).Padding(0, m.space2, 0, pane.menuItemPadStart).Gap(m.space2).Radius(s.radiusSmall()).
		Row().Justify(ui.Start).AlignItems(ui.Center).Label(control.Label)
	color := s.palette.Muted
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, m.insetMix))
	}
	if on {
		color = s.palette.Fg
		button.Background(faded(s.palette.Rail, m.chipOnMix))
	}
	button.Children(func() {
		ui.Icon(c, s.designIcon(control.menuIcon)).Size(pane.menuIcon, pane.menuIcon).Shrink(0).TextColor(color)
		label := ui.Text(c, control.Label).FontSize(s.textControl()).TextColor(color).NoWrap()
		if on {
			label.Bold()
		}
		ui.Box(c).Grow(1)
		if control.dot {
			// The dot of an enabled plugin uses the accent color, as .set-dot of packages/workbench/settings.css does; it stands at the end.
			ui.Box(c).Size(m.space2, m.space2).Radius(m.space2 / 2).Background(s.palette.Rail)
		}
		if control.Badge != "" {
			// A count is plain text, and a badge has the color of its tone (docs/spec/settings.md#menu).
			badge := s.palette.Muted
			if control.tone != "" {
				badge = s.badgeColor(control.tone)
			}
			ui.Text(c, control.Badge).NoWrap().FontSize(s.textCaption()).TextColor(badge)
		}
	})
}

func (s *Shell) drawSettingsBody(c *ui.Context, model *settingsModel, width float32, pane settingsPane) {
	w := &s.settingsTab
	key := fmt.Sprint(w.page, w.scope, w.chosen, w.editing)
	if key != w.scrollKey {
		w.scrollKey, w.scroll.X, w.scroll.Y = key, 0, 0
	}
	scroll := ui.Scroll(c.Key(Exposed{Name: "core.settings-tab.pane"}))
	// The pane takes all the room above the foot, so the foot stands at the bottom of the tab however short the page is.
	scroll.TrackScroll(&w.scroll).Width(width).Grow(1).Basis(0).MinHeight(0).Children(func() {
		// The pane fills the room the scroll container gives it, beside its classic bar when the content overflows, as the pane of
		// packages/workbench/app.css does.
		ui.Column(c).FillWidth().Padding(pane.paneTop, pane.paneX, pane.paneBottom, pane.paneX).Children(func() {
			for _, group := range model.groups {
				reveal := group.name == w.revealGroup
				if reveal {
					w.revealGroup = ""
				}
				s.drawSettingsGroup(c, group, pane, reveal)
			}
		})
	})
}

// drawSettingsScope draws a scope of the window, the button of .set-scope-tabs of packages/workbench/app.css: the shown scope is
// underlined in the rail color.
func (s *Shell) drawSettingsScope(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	button := s.binder.Press(c, control.Name, control.Command.Name, control.item(), control.Command.Params)
	button.Padding(pane.scopePadY, pane.scopePadX).Margin(0, 0, -s.palette.BorderWidth, 0).BorderWidth(0, 0, pane.scopeMark, 0).Label(control.Label)
	color := s.palette.Muted
	if button.Hovered() {
		color = s.palette.Fg
	}
	mark := ui.Transparent
	if on {
		color, mark = s.palette.Fg, s.palette.Rail
	}
	button.BorderColor(mark).Children(func() {
		ui.Text(c, control.Label).FontSize(s.textControl()).TextColor(color)
	})
}

// drawSettingsGroup draws a section of a page as the group of the design (.c-grp, .c-grp-t, .c-grp-d): its label in the text color and
// its description above the box (.c-card) that holds its rows, with one edge line between two rows. Every section of every page has
// this drawing (docs/spec/settings.md#pages).
func (s *Shell) drawSettingsGroup(c *ui.Context, group settingsGroup, pane settingsPane, reveal bool) {
	column := ui.Column(c).FillWidth().Margin(0, 0, pane.grpGap, 0).Role(ui.RoleGroup).Label(group.name)
	if reveal {
		column = column.ScrollIntoView()
	}
	inner := pane
	inner.columnGap = pane.boxColumnGap
	column.Children(func() {
		if group.name != "" {
			ui.Text(c, group.name).FontSize(s.settingsText("set-text-sm")).FontWeight(650).TextColor(s.palette.Fg).Margin(0, 0, pane.grpTitleGap, pane.grpIndent)
		}
		if group.text != "" {
			ui.Text(c, group.text).Wrap().FontSize(s.settingsText("set-text-help")).TextColor(s.palette.Muted).Margin(0, 0, pane.grpTextGap, pane.grpIndent)
		}
		// The box is the card of the rows, a group named after the section, so the rows of a section stay one exposed card.
		box := ui.Column(c).FillWidth().Border(s.palette.BorderWidth, s.palette.Edge).Radius(pane.boxR).Background(s.palette.Card).Clip()
		if group.name != "" {
			box.Role(ui.RoleGroup).Label(group.name + " 카드")
		}
		box.Children(func() {
			for index, row := range group.rows {
				if index > 0 {
					ui.Box(c).FillWidth().Height(s.palette.BorderWidth).Shrink(0).Background(s.palette.Edge)
				}
				ui.Column(c).FillWidth().Padding(pane.boxRowPadY, pane.boxRowPadX, pane.boxRowPadY, pane.boxRowPadX).Children(func() {
					s.drawSettingsRow(c, row, inner)
				})
			}
		})
		// The footer of a sidebar group stays under the box (docs/spec/settings.md#order-rows).
		if group.footer != "" {
			ui.Text(c, group.footer).Wrap().LineHeight(pane.lineHeight).TextColor(s.palette.Muted).FontSize(pane.helpSize).Margin(pane.captionGap, 0, 0, 0)
		}
	})
}

func (s *Shell) drawSettingsRow(c *ui.Context, row settingsRow, pane settingsPane) {
	if row.side {
		s.drawSideRow(c, row, pane)
		return
	}
	if row.card {
		s.drawSetCard(c, row, pane)
		return
	}
	if row.tool {
		s.drawToolbar(c, row, pane)
		return
	}
	if len(row.controls) > 0 && row.controls[0].kind == controlSwatch {
		// .th-grid: as many columns of the least width as the pane holds, which share the free width.
		ui.Grid(c).ColumnTracks(ui.Fr(1).Min(pane.swatchMinW).AutoFill()).FillWidth().Gap(pane.gridGap).Margin(0, 0, pane.gridMargin, 0).Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
		return
	}
	if len(row.controls) > 0 && row.controls[0].kind == controlCaption {
		// A row with a caption is a column: the caption line, then its buttons in a wrapping line (docs/spec/settings.md#plugins).
		ui.Column(c).FillWidth().Gap(pane.nameGap).Children(func() {
			s.drawControl(c, row.controls[0], pane)
			if len(row.controls) > 1 {
				ui.Row(c).FillWidth().Wrap().Gap(pane.nameGap).AlignItems(ui.Center).Children(func() {
					for _, control := range row.controls[1:] {
						s.drawControl(c, control, pane)
					}
				})
			}
		})
		return
	}
	if row.list {
		ui.Row(c).FillWidth().Wrap().Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
		return
	}
	// A row that wraps stacks its lines at its start, so a control stands in the middle of its row only in a row that does not.
	marked := slices.ContainsFunc(row.controls, func(control *SettingsControl) bool {
		return strings.HasPrefix(control.item(), "reset:") || control.kind == controlMark
	})
	// A row of the Installed page is the element core.settings-tab.plugin-row with the plugin id as its item.
	// The group role and the label keep the row in the element tree; an unlabelled container is not kept.
	// Each call of ui.Row adds an element, so the row is made once: an unused first row would stand empty above the plugin row.
	var line ui.Element
	if row.plugin != "" {
		line = ui.Row(s.binder.Name(c, "core.settings-tab.plugin-row", row.plugin)).Role(ui.RoleGroup).Label(row.name)
	} else {
		line = ui.Row(c)
	}
	line.FillWidth().MinHeight(pane.rowH).Gap(pane.columnGap).AlignItems(ui.Center)
	if marked {
		line.Wrap()
	}
	if row.indent {
		// A dependent row is indented at its start; its control area keeps the end of the row.
		line.Padding(0, 0, 0, pane.indent)
	}
	line.Children(func() {
		s.drawLabelArea(c, row.name, row.description, pane)
		// The control area is 260 points at the end of the row, so the controls of every row start at the same x and end at its end. A
		// disabled row takes no press in its control area. The reset marks of the project scope wrap inside it, so each mark stays inside
		// the window.
		area := ui.Row(c).Width(pane.controlW).Shrink(0).Gap(pane.rowGap).AlignItems(ui.Center).Justify(ui.End).Disabled(row.disabled)
		if marked {
			area.Wrap()
		}
		area.Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

// drawSetCard draws a sidebar set as the card of the design's .set-row (settings-36 page 3): a box with a border of 1 point, the radius of a
// small card and the padding of 10 points at the top and the bottom and 12 at the start and the end. The name, the badges and the section
// chips fill its first column, and the buttons stand in a second column at the end of the same row. The edge of the edited set takes the
// focus color.
func (s *Shell) drawSetCard(c *ui.Context, row settingsRow, pane settingsPane) {
	// .set-set: the rule border, the rail border while the set is edited, set-set-r round, on the background.
	edge := s.palette.Rule
	if row.current {
		edge = s.palette.Rail
	}
	card := ui.Row(s.binder.Name(c, "core.settings-tab.set-card", row.key)).Role(ui.RoleGroup).Label(row.name).FillWidth().Gap(pane.setGap).AlignItems(ui.Center).
		Padding(pane.setPadY, pane.setPadX).BorderWidth(s.palette.BorderWidth).BorderColor(edge).Radius(pane.setR).Background(s.palette.Bg)
	card.Children(func() {
		// .set-set__body: the lines stand set-set-line-gap apart; the head holds its controls set-set-head-gap apart, and each other line
		// wraps its controls with the gap space-1 of the chips. .set-set__actions: the actions with the gap space-1.
		ui.Column(c).Grow(1).Basis(0).MinWidth(0).Gap(pane.setLineGap).Children(func() {
			for index, line := range row.lines {
				gap := pane.nameGap
				if index == 0 {
					gap = pane.setHeadGap
				}
				ui.Row(c).FillWidth().Wrap().Gap(gap).AlignItems(ui.Center).Children(func() {
					for _, control := range line {
						s.drawControl(c, control, pane)
					}
				})
			}
		})
		ui.Row(c).Shrink(0).Gap(pane.nameGap).AlignItems(ui.Center).Children(func() {
			for _, control := range row.controls {
				s.drawControl(c, control, pane)
			}
		})
	})
}

// drawSideRow draws a row of the sidebar list (docs/spec/settings.md#pages) as the web grid of .set-side: the number, the name
// that fills the row, the badges of the side, then the set select sized to its widest option, the switch and the order buttons, with a
// gap of space-2 between the columns. The list has no 260-point control column.
func (s *Shell) drawSideRow(c *ui.Context, row settingsRow, pane settingsPane) {
	ui.Row(c).FillWidth().MinHeight(pane.rowH).Gap(pane.rowGap).AlignItems(ui.Center).Children(func() {
		ui.Text(c, row.number).FontSize(s.textControl()).TextColor(s.palette.Muted)
		ui.Row(c).Grow(1).Basis(0).MinWidth(0).Gap(pane.nameGap).AlignItems(ui.Center).Children(func() {
			ui.Text(c, row.name).FontSize(s.textControl()).TextColor(s.palette.Fg)
			if row.note != "" {
				ui.Text(c, row.note).NoWrap().FontSize(s.textCaption()).TextColor(s.palette.Muted)
			}
			for _, control := range row.controls {
				if control.kind == controlBadge || control.kind == controlMark {
					s.drawControl(c, control, pane)
				}
			}
		})
		for _, control := range row.controls {
			if control.kind == controlBadge || control.kind == controlMark {
				continue
			}
			wrap := ui.Row(c).Disabled(control.Disabled).Shrink(0)
			wrap.Children(func() {
				if control.kind == controlSelect {
					s.drawSelect(c, control, pane, s.sideSelectWidth(c, control, pane))
					return
				}
				s.drawControl(c, control, pane)
			})
		}
	})
}

// sideSelectWidth is the width of the set select of a side: the width of its widest option with the padding and the arrow, as a native
// select sizes to its longest option (docs/spec/settings.md#pages).
func (s *Shell) sideSelectWidth(c *ui.Context, control *SettingsControl, pane settingsPane) float32 {
	var widest float32
	for _, id := range control.Options {
		widest = max(widest, spanWidth(c, ui.Span{Text: control.labels[id], Size: s.textControl(), Font: s.settingsFont()}))
	}
	arrow := spanWidth(c, ui.Span{Text: "▾", Size: s.textCaption(), Font: s.settingsFont()})
	return widest + pane.fieldPadX + pane.arrowInset + arrow + 2*s.palette.BorderWidth
}

// drawLabelArea draws the label area of a row, which takes the width that the control area leaves: the name, and under it the
// description of the row (docs/spec/settings.md#rows). A row without a label keeps the area empty.
func (s *Shell) drawLabelArea(c *ui.Context, name, description string, pane settingsPane) {
	if name == "" && description == "" {
		ui.Box(c).Grow(1).Basis(0)
		return
	}
	ui.Column(c).Grow(1).Basis(0).Gap(pane.nameGap).Children(func() {
		if name != "" {
			// .set-row__name: one line that ends with an ellipsis, so a long label does not grow the row.
			// The row label of the design (.c-lab): set-text at weight 550 in the text color.
			ui.Text(c, name).SingleLine().Ellipsis("…").MinWidth(0).FontSize(s.settingsText("set-text")).FontWeight(550).TextColor(s.palette.Fg)
		}
		if description != "" {
			ui.Text(c, description).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
		}
	})
}

func (s *Shell) drawControl(c *ui.Context, control *SettingsControl, pane settingsPane) {
	switch control.kind {
	case controlButton:
		s.drawButton(c, control, pane)
	case controlMissing:
		drawMissingNote(c, s.binder, control.Name, control.item(), control.item()+":missing", *control.missing, s.missingLook(), false)
	case controlSwatch:
		s.drawSwatch(c, control, pane)
	case controlSwitch:
		s.drawSwitch(c, control, pane)
	case controlSelect:
		s.drawSelect(c, control, pane, 0)
	case controlSegment:
		s.drawSegment(c, control, pane)
	case controlSlider:
		s.drawSlider(c, control, pane)
	case controlStepper:
		s.drawStepper(c, control, pane)
	case controlText:
		s.drawTextControl(c, control)
	case controlCaption:
		// A caption without an element name is a plain box: the spec names no element for it (docs/spec/settings.md#controls).
		// Each Box call adds an element, so the caption makes its box once.
		var box ui.Element
		if control.Name != "" {
			box = s.exposedBox(c, control.Name, "", control.item())
		} else {
			box = ui.Box(c)
		}
		// The caption grows from the size of its text and shrinks to the room of its row, where its text wraps; a zero basis would be
		// its height in a column.
		if control.strong {
			// The name of a set card (.set-set__title in .set-set__head): the text color at weight 600, which wraps anywhere.
			box.Shrink(1).MinWidth(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
				ui.Text(c, control.Label).Wrap().FontSize(s.textControl()).FontWeight(600).TextColor(s.palette.Fg)
			})
			return
		}
		box.Grow(1).MinWidth(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			ui.Text(c, control.Label).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
		})
	case controlFolder:
		// .set-folder: the path in the text color, which wraps anywhere, and the button 찾아보기 after it, in the control column.
		ui.Row(c).Shrink(1).MinWidth(0).AlignItems(ui.Center).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			ui.Text(c, control.Label).Wrap().Shrink(1).FontSize(s.textControl()).TextColor(s.palette.Fg)
			s.drawControl(c, control.browse, pane)
		})
	case controlSetup:
		s.drawSetupRow(c, control, pane)
	case controlAccount:
		s.drawAccountRow(c, control, pane)
	case controlChip:
		// The chip of a section: its name in a box of the card edge (docs/spec/settings.md#pages). A section of a plugin that is
		// not loaded has a dashed edge in the muted tone and its name struck through, with the tooltip that names the plugin.
		chip := s.exposedBox(c, control.Name, "", control.item()).Shrink(0).Padding(0, pane.fieldPadX).BorderWidth(s.palette.BorderWidth).BorderColor(s.palette.Edge).
			Radius(s.radiusSmall()).Role(ui.RoleGroup).Label(control.Label)
		if control.missingTip != "" {
			chip.BorderColor(s.palette.Muted).BorderStyle(ui.BorderDashed).Tooltip(control.missingTip)
		}
		chip.Row().AlignItems(ui.Center).Gap(pane.nameGap).Children(func() {
			name := ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(s.palette.Fg)
			if control.missingTip != "" {
				name.Strikethrough().TextColor(s.palette.Muted)
			}
			// The × of a removable chip runs its command with the value of the chip (docs/spec/settings.md#controls).
			if remove := control.remove; remove != nil {
				x := s.binder.Press(c, remove.Name, remove.Command.Name, remove.item(), remove.Command.Params).Label(remove.Label).Tooltip(remove.Label)
				x.Children(func() {
					ui.Icon(c, s.designIcon("settings-close")).Size(s.textCaption(), s.textCaption()).TextColor(s.palette.Muted)
				})
			}
		})
	case controlBadge:
		// A badge of a row: ok and acc take the rail token, warn the focus token, err the no token and neutral the muted token (docs/spec/settings.md#controls).
		color := s.badgeColor(control.tone)
		s.exposedBox(c, control.Name, "", control.item()).Shrink(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			if control.Icon == "" {
				ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(color)
				return
			}
			// The badge icon is 16 of the 11 points of the caption, and the gap 4 of them, as the badges of the design (docs/spec/settings.md#controls).
			paint := `fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"`
			ui.Row(c).AlignItems(ui.Center).Gap(s.textCaption() * 4 / 11).Children(func() {
				ui.Icon(c, s.declaredIcon("0 0 16 16", paint, s.options.Declared.Icons[control.Icon])).Size(s.textCaption()*16/11, s.textCaption()*16/11).Shrink(0).TextColor(color)
				ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(color)
			})
		})
	case controlMark:
		// The mark that the project value applies, the .set-applied of packages/workbench/app.css (docs/spec/settings.md#scope-of-a-control).
		s.exposedBox(c, control.Name, "", control.item()).Shrink(0).Role(ui.RoleGroup).Label(control.Label).Children(func() {
			ui.Text(c, control.Label).NoWrap().FontSize(s.textCaption()).TextColor(s.palette.Focus)
		})
	}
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

// drawButton draws a button, the .ui-button of packages/workbench/app.css. A button that is on has the fill of a chosen chip.
func (s *Shell) drawButton(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	// A disabled button takes no press and stands at the disabled opacity of the settings (.set-btn:disabled); one without a command is
	// an element that binds no command.
	var button ui.Element
	if control.Command == nil {
		button = s.exposedBox(c, control.Name, "", control.item()).Row().Role(ui.RoleButton)
	} else {
		button = s.binder.Press(c, control.Name, control.Command.Name, control.item(), control.Command.Params)
	}
	if control.Disabled {
		button.Disabled(true).Opacity(float32(s.options.Declared.ChromeNumber("set-disabled-opacity", ""))).Cursor(ui.CursorNotAllowed)
	}
	look := s.buttonLook(control.variant, control.Primary, control.small, pane)
	if on {
		look.Fill = faded(s.palette.Fg, s.metrics.chipSelMix)
	}
	ink := paintButton(button, look)
	button.Label(control.Label)
	if control.title != "" {
		// The title of the button shows as its tip, as the title attribute of the button does (docs/spec/settings.md#pages).
		button.Tooltip(control.title)
	}
	if control.iconOnly {
		// The square icon button (.set-btn--icon): as wide as it is high, with its label as its tip (docs/spec/settings.md#controls).
		side := pane.fieldH
		if control.small {
			side = pane.buttonSmH
		}
		button.Size(side, side).Shrink(0).Padding(0).Justify(ui.Center).Tooltip(control.Label).Children(func() {
			ui.Icon(c, s.designIcon(control.Icon)).Size(pane.menuIcon, pane.menuIcon).Shrink(0).TextColor(ink)
		})
		return
	}
	button.Gap(pane.buttonGap).Children(func() {
		// A declared icon stands before the label, at the icon size of the settings menu (docs/spec/settings.md#controls).
		if control.Icon != "" {
			ui.Icon(c, s.designIcon(control.Icon)).Size(pane.menuIcon, pane.menuIcon).Shrink(0).TextColor(ink)
		}
		ui.Text(c, control.Label).FontSize(s.textControl()).TextColor(ink)
	})
}

// drawSwatch draws a theme with its own values, the .th of packages/workbench/app.css: its background, rail, focus, and two cards with the
// passage and the radius of the theme.
func (s *Shell) drawSwatch(c *ui.Context, control *SettingsControl, pane settingsPane) {
	theme := control.theme
	colors := theme.Dark
	if s.value("mode") == "light" {
		colors = theme.Light
	}
	shape := func(name string) float64 {
		value, err := strconv.ParseFloat(strings.TrimSuffix(theme.Shape[name], "px"), 64)
		if err != nil {
			panic(fmt.Sprintf("the shape value %s of the theme %s is %q, not a number of px", name, theme.Name, theme.Shape[name]))
		}
		return value
	}
	// The box is small, so the gap is quartered, and a theme without a gap keeps the line that its cards share.
	gap := shape("gap")
	slit, between := float32(max(2, math.Round(gap/4))), ui.Hex(colors["bg"])
	if gap == 0 {
		slit, between = 1, ui.Hex(colors["rule"])
	}
	radius := float32(min(shape("r")/2, 5))
	on := control.On != nil && *control.On
	button := s.binder.Press(c, control.Name, control.Command.Name, control.item(), control.Command.Params)
	name, frame := s.palette.Muted, ui.Transparent
	if button.Hovered() {
		name = s.palette.Fg
	}
	if on {
		name, frame = s.palette.Fg, s.palette.Focus
	}
	card := func(children func()) {
		ui.Box(c).Grow(1).FillHeight().Background(ui.Hex(colors["card"])).Border(pane.boxBorder, ui.Hex(colors["edge"])).Radius(radius).Children(children)
	}
	button.Column().Gap(pane.swatchGap).Padding(pane.swatchPad).Border(s.palette.BorderWidth, frame).Radius(s.radiusSmall()).Label(control.Label).Children(func() {
		ui.Box(c).FillWidth().Height(pane.boxH).Background(ui.Hex(colors["bg"])).Border(pane.boxBorder, ui.Hex(colors["edge"])).Radius(s.radiusSmall()).Clip().Children(func() {
			ui.Box(c).Absolute().Left(0).Top(0).Bottom(0).Width(pane.railW).Background(ui.Hex(colors["rail"]))
			ui.Row(c).Absolute().Left(pane.pairLeft).Top(pane.pairInset).Right(pane.pairInset).Bottom(pane.pairInset).Gap(slit).Background(between).Children(func() {
				card(func() {
					ui.Box(c).Absolute().Right(pane.dotInset).Bottom(pane.dotInset).Size(pane.dot, pane.dot).Radius(pane.dot / 2).Background(ui.Hex(colors["focus"]))
				})
				card(func() {})
			})
		})
		// .set-theme__n: the name in the mono font at set-text-xs, at weight 600 while the theme is the chosen one.
		label := ui.Text(c, control.Label).Font(s.settingsMono()).FontSize(s.settingsText("set-text-xs")).TextColor(name).AlignSelf(ui.Center)
		if name == s.palette.Fg {
			label.FontWeight(600)
		}
	})
}

// drawSwitch draws an on and off value, the .set-switch of packages/workbench/app.css.
func (s *Shell) drawSwitch(c *ui.Context, control *SettingsControl, pane settingsPane) {
	on := control.On != nil && *control.On
	run := s.binder.Control(c, control.Name, control.Command.Name, control.item())
	body := s.binder.Bound(ui.SwitchBase(c, &on), control.Name).Size(pane.toggleW, pane.toggleH).Label(control.Label)
	if body.Changed() {
		params := make(map[string]any, len(control.Command.Params)+1)
		for key, param := range control.Command.Params {
			params[key] = param
		}
		params[control.param] = on
		run(params)
	}
	// Off: the edge track and the knob in the text color at the start. On: the rail track and the knob in the text color on the accent
	// at the end. The switch is a button of the page, whose focus outline stands inside its edge.
	track, knob, left := s.palette.Edge, s.palette.Fg, pane.knobInset
	if on {
		track, knob, left = s.palette.Rail, s.palette.AccFg, pane.toggleW-pane.knob-pane.knobInset
	}
	body.FocusRingOffset(-pane.focusOutline)
	body.Radius(pane.toggleR).Background(track).Children(func() {
		ui.Box(c).Absolute().Left(left).Top(pane.knobInset).Size(pane.knob, pane.knob).Radius(pane.knob / 2).Background(knob)
	})
}

func (s *Shell) drawSelect(c *ui.Context, control *SettingsControl, pane settingsPane, width float32) {
	// A select of a plugin setting has no value while nothing is chosen, and then it shows no option.
	value := ""
	if control.Value != nil {
		value = *control.Value
	}
	s.binder.Control(c, control.Name, control.Command.Name, control.item())
	selector := ui.SelectBase(c, &value)
	s.binder.Bound(selector.Trigger, control.Name)
	edge := s.palette.Edge
	if selector.Trigger.Hovered() {
		edge = s.palette.Rail
	}
	if selector.Trigger.Focused() {
		edge = s.palette.Focus
	}
	// .select-field select:focus-visible: the focus color on the border, without an outline. The select has the width of its column
	// and no minimum (min-width:0), so the label of a long choice is cut at its end and does not widen it.
	trigger := selector.Trigger.FocusRing(false).Clip().Row().Height(pane.fieldH).Padding(pane.fieldPadY, pane.arrowInset, pane.fieldPadY, pane.fieldPadX).Radius(s.radiusSmall()).Border(s.palette.BorderWidth, edge).Background(s.palette.Bg).AlignItems(ui.Center).Label(control.Label)
	// A side select has the width of its widest option; the select of a setting fills its column and cuts a long label at its end.
	if width > 0 {
		trigger.Width(width).Shrink(0)
	} else {
		trigger.Grow(1).Shrink(1).MinWidth(0)
	}
	trigger.Children(func() {
		ui.Text(c, control.labels[value]).FontSize(s.textControl()).TextColor(s.palette.Fg).NoWrap().Grow(1).Shrink(1).MinWidth(0)
		ui.Text(c, "▾").FontSize(s.textCaption()).TextColor(s.palette.Muted)
	})
	selector.Popup(func(panel ui.Element) {
		panel.Padding(pane.nameGap).Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.radiusSmall())
		option := func(id string) {
			item := selector.Item(id).Padding(pane.fieldPadY, pane.fieldPadX).AlignItems(ui.Center)
			if item.Highlighted() {
				item.Background(s.palette.Rule)
			}
			item.Children(func() {
				ui.Text(c, control.labels[id]).FontSize(s.textControl()).Grow(1)
				// The hint stands at the end of the option, after the room of the hint gap, in the muted small text (.set-opt__hint).
				if hint, ok := control.hints[id]; ok {
					ui.Text(c, hint).Font(s.settingsMono()).FontSize(s.settingsText("set-text-xs")).TextColor(s.palette.Muted).NoWrap().Margin(0, 0, 0, pane.hintGap)
				}
			})
		}
		if control.Groups == nil {
			for _, id := range control.Options {
				option(id)
			}
			return
		}
		for _, group := range control.Groups {
			ui.Text(c, group.Label).FontSize(s.textSmall()).TextColor(s.palette.Muted)
			for _, id := range group.Values {
				option(id)
			}
		}
	})
	if selector.Trigger.Changed() {
		s.runControl(control, value)
	}
}

// sliderDrag is a slider of the settings that the pointer drags: the item of its control and the value that the drag reached.
type sliderDrag struct {
	item  string
	value float64
}

// drawSlider draws a bounded number, the .set-slide of packages/workbench/app.css. A drag shows each value beside the slider and runs
// the command once, with the value at the release, as the page reports a range only on change; a key runs it for each step.
func (s *Shell) drawSlider(c *ui.Context, control *SettingsControl, pane settingsPane) {
	value, err := strconv.ParseFloat(*control.Value, 64)
	if err != nil {
		s.fail(fmt.Errorf("the setting %s is not a number: %s", control.item(), *control.Value))
		return
	}
	drag := s.sliderDrag
	if drag != nil && drag.item != control.item() {
		drag = nil
	}
	if drag != nil {
		value = drag.value
	}
	ui.Row(c).Grow(1).Gap(pane.slideGap).AlignItems(ui.Center).Children(func() {
		s.binder.Control(c, control.Name, control.Command.Name, control.item())
		// The slider of the page is as tall as its track, and takes the pointer over the thumb that stands out of it.
		reach := (pane.thumb - pane.trackH) / 2
		slider := s.binder.Bound(ui.SliderBase(c, &value, control.lo, control.hi), control.Name).Label(control.item()).Grow(1).Height(pane.trackH).
			HitOutset(reach).PaddingX(pane.thumb / 2)
		switch {
		case slider.Pressed():
			if slider.Changed() || drag == nil {
				s.sliderDrag = &sliderDrag{item: control.item(), value: math.Round(value)}
			}
		case drag != nil:
			s.sliderDrag = nil
			if !slider.PressCanceled() && valueText(drag.value) != *control.Value {
				s.runControl(control, drag.value)
			}
		case slider.Changed():
			s.runControl(control, math.Round(value))
		}
		shown := *control.Value
		if drag := s.sliderDrag; drag != nil && drag.item == control.item() {
			shown = valueText(drag.value)
		}
		share := float32((value - control.lo) / (control.hi - control.lo))
		track, thumb, thumbColor, trackH := faded(s.palette.Fg, s.metrics.insetMix), pane.thumb, s.palette.Focus, pane.trackH
		slider.Draw(func(p *ui.Painter, r ui.Rect) {
			p.Fill(ui.Rect{X: r.X, Y: r.Y + (r.H-trackH)/2, W: r.W, H: trackH}, track, trackH/2)
			p.Fill(ui.Rect{X: r.X + (r.W-thumb)*share, Y: r.Y + (r.H-thumb)/2, W: thumb, H: thumb}, thumbColor, thumb/2)
		})
		// The browser rings the slider of the page around its track and the thumb that stands out of it.
		plain, ringed := s.settingsPlain(), slider.FocusVisible()
		ring := plain.ringColor(c)
		slider.FocusRing(false).DrawOver(func(p *ui.Painter, r ui.Rect) {
			if ringed {
				plain.ring(p, ui.Rect{X: r.X, Y: r.Y - reach, W: r.W, H: thumb}, thumb/2, ring)
			}
		})
		s.drawNumberBox(c, control, shown, pane)
	})
}

// drawNumberBox draws the value of a slider as an editable number box of the input height with the unit inside it (.set-num-w,
// .set-num-box, .set-unit). A typed text runs the command of the slider at Return or when the box loses the focus; the settings store
// refuses a text that is not a number or a number out of the bounds with its error (docs/spec/settings.md#controls).
func (s *Shell) drawNumberBox(c *ui.Context, control *SettingsControl, shown string, pane settingsPane) {
	w := &s.settingsTab
	name, key := "core.settings-tab.number-value", control.item()
	draft := "number:" + key
	value, drafted := w.drafts[draft]
	if !drafted {
		value = shown
	}
	plain := s.settingsPlain()
	ui.Box(c).Width(pane.numW).Height(pane.fieldH).Shrink(0).Children(func() {
		s.binder.Control(c, name, control.Command.Name, key)
		field := plain.field(c, s.binder.Bound(ui.TextInputBase(c, &value), name)).Label(key+" 값").Width(pane.numW).Basis(pane.numW).Height(pane.fieldH).
			Padding(plain.PadY, pane.numPadEnd, plain.PadY, pane.numPadStart).Font(s.settingsMono()).FontSize(s.settingsText("set-text-sm")).TextAlign(ui.End)
		if field.Changed() {
			w.drafts[draft] = value
			drafted = true
		}
		if drafted && (field.Submitted() || !field.Focused()) {
			delete(w.drafts, draft)
			if number, err := strconv.ParseFloat(strings.TrimSpace(value), 64); err == nil {
				s.runControl(control, number)
			} else {
				s.runControl(control, value)
			}
		}
		ui.Row(c).Absolute().Top(0).Bottom(0).Right(pane.unitX).AlignItems(ui.Center).IgnoreInput(true).Children(func() {
			ui.Text(c, control.unit).NoWrap().FontSize(s.settingsText("set-text-xs")).TextColor(s.palette.Muted)
		})
	})
}

// drawSegment draws a segment of two or three listed values: one button per value in the declared order, the current value pressed. Each
// button runs the setting command with its value.
func (s *Shell) drawSegment(c *ui.Context, control *SettingsControl, pane settingsPane) {
	s.binder.Control(c, control.Name, control.Command.Name, control.item())
	s.segmentBox(c, pane).Children(func() {
		for _, value := range control.Options {
			params := make(map[string]any, len(control.Command.Params)+1)
			for key, param := range control.Command.Params {
				params[key] = param
			}
			if control.param != "" {
				params[control.param] = value
			}
			s.segmentChoice(c, s.binder.Press(c, control.Name, control.Command.Name, control.item()+":"+value, params), control.labels[value], value == *control.Value, pane)
		}
	})
}

// segmentBox is the box of the Segmented of the design (.c-seg), which holds its choices side by side.
func (s *Shell) segmentBox(c *ui.Context, pane settingsPane) ui.Element {
	return ui.Row(c).Shrink(0).Gap(pane.segGap).Padding(pane.segPad).AlignItems(ui.Center).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.radiusSmall()).Background(s.palette.Bg)
}

// segmentChoice draws one choice of a Segmented on its pressed element: the muted label, and the text color with the selected fill while
// it is the chosen one.
func (s *Shell) segmentChoice(c *ui.Context, button ui.Element, label string, on bool, pane settingsPane) {
	color := s.palette.Muted
	if on {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.chipSelMix))
	} else if button.Hovered() {
		color = s.palette.Fg
	}
	button.Padding(pane.segButtonPadY, pane.segButtonPadX).Radius(s.radiusSmall()).AlignItems(ui.Center).Label(label).Children(func() {
		ui.Text(c, label).NoWrap().FontSize(s.textSmall()).TextColor(color)
	})
}

// buttonLook is the look of a Button of the component set in a variant (.set-btn): secondary has the edge on the card, primary the rail,
// ghost no edge and the muted text on the page that the pointer turns to the text color, and danger the no color mixed into the edge; a
// hover lays the inset over the fill, and over danger the faded no color. A small button is button-sm-h high.
func (s *Shell) buttonLook(variant string, primary, small bool, pane settingsPane) ButtonLook {
	look := ButtonLook{Edge: s.palette.Edge, Fill: s.palette.Card, Ink: s.palette.Fg, Hover: faded(s.palette.Fg, s.chromePercent("inset-mix")),
		Border: s.palette.BorderWidth, Radius: s.radiusSmall(), PadY: pane.fieldPadY, PadX: pane.buttonPadX, Gap: pane.buttonGap, Text: s.textControl()}
	switch {
	case primary:
		look.Edge, look.Fill, look.Hover = s.palette.Rail, s.palette.Rail, ui.Color{}
	case variant == "ghost":
		look.Edge, look.Fill, look.Ink, look.HoverInk = ui.Color{}, ui.Color{}, s.palette.Muted, s.palette.Fg
	case variant == "danger":
		look.Edge, look.Ink = mixed(s.palette.No, s.palette.Edge, s.chromePercent("set-danger-edge-mix")), s.palette.No
		look.Hover = faded(s.palette.No, s.chromePercent("set-danger-hover-mix"))
	}
	if small {
		look.Height = pane.buttonSmH
	}
	return look
}

// missingLook is the look of the missing note of the design at the settings of the window: the warning color of the theme, the
// miss-* lengths, the margin space-2 and the warn icon, and the small secondary Button (docs/spec/plugins.md#missing-plugins).
func (s *Shell) missingLook() MissingLook {
	metric := func(name string) float32 {
		return float32(s.options.Declared.ChromeNumber(name, "px"))
	}
	return MissingLook{Warn: s.palette.Warn, Text: metric("miss-text"), Line: float32(s.options.Declared.ChromeNumber("miss-line", "")), Gap: metric("miss-gap"),
		Icon: metric("miss-icon"), Pad: metric("space-2"), Glyph: s.designIcon("warn"), Button: s.buttonLook("secondary", false, true, s.readSettingsPane())}
}

// drawToolbar draws a toolbar row, the head of 설치됨 in the settings design: one wrapping line with the gap space-2 and the margin
// space-3 under it. A search is set-tool-search-w wide, the pressed buttons that follow one another are the choices of one Segmented,
// and the room that is left stands before the other buttons, so they end at the end of the line.
func (s *Shell) drawToolbar(c *ui.Context, row settingsRow, pane settingsPane) {
	ui.Row(c).FillWidth().Wrap().Gap(pane.columnGap).AlignItems(ui.Center).Margin(0, 0, pane.toolMargin, 0).Children(func() {
		controls := row.controls
		filled := false
		for len(controls) > 0 {
			control := controls[0]
			switch {
			case control.searchable:
				ui.Box(c).Width(pane.toolSearchW).Shrink(0).Children(func() { s.drawControl(c, control, pane) })
				controls = controls[1:]
			case control.On != nil:
				end := 1
				for end < len(controls) && controls[end].On != nil {
					end++
				}
				run := controls[:end]
				s.segmentBox(c, pane).Children(func() {
					for _, choice := range run {
						button := s.binder.Press(c, choice.Name, choice.Command.Name, choice.item(), choice.Command.Params)
						s.segmentChoice(c, button, choice.Label, *choice.On, pane)
					}
				})
				controls = controls[end:]
			default:
				if !filled {
					ui.Box(c).Grow(1).Basis(0)
					filled = true
				}
				s.drawControl(c, control, pane)
				controls = controls[1:]
			}
		}
	})
}

// drawStepper draws a stepper, the segment − value unit +: each button runs the setting command with the value one step lower or
// higher, held within the bounds of the setting (docs/spec/settings.md#controls).
func (s *Shell) drawStepper(c *ui.Context, control *SettingsControl, pane settingsPane) {
	value, err := strconv.ParseFloat(*control.Value, 64)
	if err != nil {
		s.fail(fmt.Errorf("the setting %s is not a number: %s", control.item(), *control.Value))
		return
	}
	s.binder.Control(c, control.Name, control.Command.Name, control.item())
	// The box of the stepper is one input of the field height, exposed as core.settings-tab.stepper (docs/spec/settings.md#controls).
	s.exposedBox(c, "core.settings-tab.stepper", "", control.item()).Row().Shrink(0).Role(ui.RoleGroup).Label(control.Label).Height(pane.fieldH).Gap(pane.segGap).Padding(pane.segPad).AlignItems(ui.Center).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.radiusSmall()).Background(s.palette.Bg).Children(func() {
		s.drawStepButton(c, control, "−", "down", math.Max(control.lo, value-1), pane)
		// The value in the mono font (.set-num) and its unit in the small muted text (.set-unit-in).
		ui.Text(c, *control.Value).NoWrap().Font(s.settingsMono()).FontSize(s.settingsText("set-text-sm")).TextColor(s.palette.Fg)
		if control.unit != "" {
			ui.Text(c, control.unit).NoWrap().FontSize(s.settingsText("set-text-xs")).TextColor(s.palette.Muted)
		}
		s.drawStepButton(c, control, "+", "up", math.Min(control.hi, value+1), pane)
	})
}

// drawStepButton draws one button of a stepper; its item is the setting key and the direction, and it runs the setting command with next.
func (s *Shell) drawStepButton(c *ui.Context, control *SettingsControl, mark, direction string, next float64, pane settingsPane) {
	params := make(map[string]any, len(control.Command.Params)+1)
	for key, param := range control.Command.Params {
		params[key] = param
	}
	if control.param != "" {
		params[control.param] = next
	}
	button := s.binder.Press(c, control.Name, control.Command.Name, control.item()+":"+direction, params)
	color := s.palette.Muted
	if button.Hovered() {
		color = s.palette.Fg
	}
	button.Padding(pane.segButtonPadY, pane.segButtonPadX).Radius(s.radiusSmall()).AlignItems(ui.Center).Label(mark).Children(func() {
		ui.Text(c, mark).NoWrap().FontSize(s.textSmall()).TextColor(color)
	})
}

// drawTextControl draws a one-line field. A setting takes its text when the field submits or loses the focus, as the change
// of an input does, and the search takes each change.
func (s *Shell) drawTextControl(c *ui.Context, control *SettingsControl) {
	w := &s.settingsTab
	key := control.item()
	if control.searchable {
		s.drawSearchControl(c, control)
		return
	}
	value, drafted := w.drafts[key]
	if !drafted {
		value = *control.Value
	}
	// The field and its empty line form one column; the line shows while the text is empty (docs/spec/settings.md#sidebar-sets).
	ui.Box(c).Grow(1).Basis(0).Children(func() {
		s.binder.Control(c, control.Name, control.Command.Name, key)
		field := s.settingsPlain().field(c, s.binder.Bound(ui.TextInputBase(c, &value), control.Name)).Label(key).Placeholder(control.Label).Grow(1).Height(s.readSettingsPane().fieldH)
		if control.mono {
			// An address field draws its text in the mono font at set-text-sm (.set-input--mono).
			field.Font(s.settingsMono()).FontSize(s.settingsText("set-text-sm"))
		}
		if field.Changed() {
			w.drafts[key] = value
			drafted = true
		}
		if control.emptyLine != "" && strings.TrimSpace(value) == "" {
			ui.Text(c, control.emptyLine).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
		}
		if drafted && (field.Submitted() || !field.Focused()) {
			delete(w.drafts, key)
			s.runControl(control, value)
		}
	})
}

// drawSearchControl draws the Search of the settings design, the .set-search-c of packages/workbench/settings.css: the field of
// .set-input, set-r round with the edge border on the background, the search icon at set-search-icon-x, the text between
// set-search-pad-start and set-search-pad-end, and the shortcut hint at the end. The design draws no clear control, so the field has
// none and the end of the field stays free for the hint. Escape empties the field, as it empties a search field of the browser.
func (s *Shell) drawSearchControl(c *ui.Context, control *SettingsControl) {
	pane, value := s.readSettingsPane(), *control.Value
	ui.Box(c).FillWidth().Height(pane.fieldH).Shrink(0).Children(func() {
		s.binder.Control(c, control.Name, control.Command.Name, control.item())
		field := s.binder.Bound(ui.TextInputBase(c, &value), control.Name).Label(control.item()).Placeholder(control.Label)
		// .set-input:hover mixes the text color into the edge, and .set-input:focus has the rail border and the ring of chip-on.
		edge, focused := s.palette.Edge, field.Focused()
		if focused {
			edge = s.palette.Rail
		} else if field.Hovered() {
			edge = mixed(s.palette.Fg, s.palette.Edge, pane.hoverEdgeMix)
		}
		radius, ring := pane.inputR, faded(s.palette.Rail, s.metrics.chipOnMix)
		field.FocusRing(false).FillWidth().Height(pane.fieldH).Padding(0, pane.searchPadEnd, 0, pane.searchPadStart).Radius(radius).
			Border(s.palette.BorderWidth, edge).Background(s.palette.Bg).TextColor(s.palette.Fg).PlaceholderColor(s.palette.Muted).
			Font(s.settingsFont()).FontSize(s.settingsText("set-text")).DrawOver(func(painter *ui.Painter, box ui.Rect) {
			if focused {
				w := pane.focusRing
				painter.Stroke(ui.Rect{X: box.X - w, Y: box.Y - w, W: box.W + 2*w, H: box.H + 2*w}, ring, radius+w, w)
			}
		})
		if field.Changed() {
			if control.draft != "" {
				s.settingsTab.drafts[control.draft] = value
				s.settingsInputsChanged()
			}
			s.runControl(control, value)
		}
		if value != "" && field.Shortcut(0, ui.KeyEscape) {
			s.runControl(control, "")
		}
		top := (pane.fieldH - pane.menuIcon) / 2
		ui.Icon(c, s.designIcon("search")).Absolute().Left(pane.searchIconX).Top(top).Size(pane.menuIcon, pane.menuIcon).TextColor(s.palette.Muted)
		if control.kbd != "" {
			// .set-kbd: the key text in the mono font at set-text-kbd, in an edged box set-kbd-h high and set-kbd-x from the end.
			ui.Text(c, control.kbd).Absolute().Right(pane.kbdX).Top((pane.fieldH-pane.kbdH)/2).Height(pane.kbdH).Padding(0, pane.kbdPadX).
				Border(s.palette.BorderWidth, s.palette.Edge).Radius(pane.kbdR).TextColor(s.palette.Muted).Font(s.settingsMono()).
				FontSize(s.settingsText("set-text-kbd")).FixedLineHeight(pane.kbdLine).NoWrap()
		}
	})
}

// drawSetupRow draws the name, state, file and optional action of a setup part. The error of a part shows in the error toast.
func (s *Shell) drawSetupRow(c *ui.Context, control *SettingsControl, pane settingsPane) {
	row := control.setup
	s.exposedBox(c, control.Name, "", control.item()).FillWidth().Row().MinHeight(pane.rowH).Gap(pane.rowGap).AlignItems(ui.Center).Role(ui.RoleGroup).Label(control.Label).Children(func() {
		s.drawLabelArea(c, row.name, "", pane)
		// The state, the file and the action are in the control area, which starts at the same x as the controls of every row.
		ui.Row(c).Width(pane.controlW).Shrink(0).Gap(pane.rowGap).AlignItems(ui.Center).Children(func() {
			ui.Column(c).Grow(1).Basis(0).Gap(pane.captionGap).Children(func() {
				// A failed part keeps a state label; the error text shows in the error toast.
				if row.failed {
					ui.Text(c, "오류").Wrap().FontSize(s.textControl()).TextColor(s.palette.Muted)
				} else {
					ui.Text(c, row.state).Wrap().FontSize(s.textControl()).TextColor(s.palette.Fg)
				}
				ui.Text(c, row.file).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
			})
			if row.action != nil {
				s.drawButton(c, row.action, pane)
			}
		})
	})
}

// drawAccountRow draws a row of the group Accounts: the line of the account, its usage lines, and its controls in one line.
func (s *Shell) drawAccountRow(c *ui.Context, control *SettingsControl, pane settingsPane) {
	row := control.account
	s.exposedBox(c, control.Name, "", control.item()).FillWidth().Column().Gap(pane.rowGap).Role(ui.RoleGroup).Label(control.Label).Children(func() {
		ui.Text(c, row.line).Wrap().FontSize(s.textControl()).TextColor(s.palette.Fg)
		for _, line := range row.usage {
			ui.Text(c, line).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Muted)
		}
		ui.Row(c).FillWidth().Wrap().Gap(pane.nameGap).AlignItems(ui.Center).Children(func() {
			for _, item := range row.controls {
				s.drawControl(c, item, pane)
			}
		})
	})
}

// badgeColor returns the theme token of a badge tone; an unknown tone is rejected by the caller that builds the badge.
func (s *Shell) badgeColor(tone string) ui.Color {
	switch tone {
	case "ok", "acc":
		return s.palette.Rail
	case "warn":
		return s.palette.Focus
	case "err":
		return s.palette.No
	}
	return s.palette.Muted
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
