// The title bar components of the mygo workbench (F1290-11): the acts, the settings tab chip, the add button of a bar and the bell.
// The draw functions of chrome.go compose them, and each draws its object with the builder chain of the function that it replaced, so
// the look does not change.
package workbench

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// bellCount draws the count of the unread notices, the badge of the bell chromeBell: chromeBellCount in the tone problem while an unread
// notice is a warning or an error, else in its default tone, the accent (docs/spec/notifications.md#bell). It is nil while every notice
// is read, and the bell then holds no badge.
func (s *Shell) bellCount(c *ui.Context) func() {
	unread, problems := s.errors.UnreadNotices()
	if unread == 0 {
		return nil
	}
	tone := ""
	if problems {
		tone = "problem"
	}
	return func() { s.chromeBellCount(c, tone, strconv.Itoa(unread)) }
}

// drawSettingsChip draws the chip of the settings tab beside the project tabs while the window has a settings tab
// (docs/spec/settings.md#opening-and-closing): the group chromeSettingsChip of the open button, which runs core.settings.open and brings
// the tab to the front, and the close control, which runs core.settings.close. The group and the open button take the state active
// while the tab is in front (docs/spec/components/menu.json).
func (s *Shell) drawSettingsChip(c *ui.Context) {
	if !s.settingsState.open {
		return
	}
	front := s.settingsTabInFront()
	s.chromeSettingsChip(c, func() {
		s.chromeSettingsChipOpen(c, "core.settings-tab.chip", "core.settings.open", "설정", "settings", nil, front)
		s.chromeSettingsChipClose(c, "core.settings-tab.close", "core.settings.close", "설정 탭 닫기", "settings-close", nil)
	}, front)
}

// drawImageIcon draws the declared icon name, an image of its own colors, at height DIPs, keeping the proportions of its declared box,
// with the chrome color color for its current color (F1987-6.24). An icon of no box of two lengths is reported and not drawn.
func (s *Shell) drawImageIcon(c *ui.Context, name, color string, height float32) {
	icon, ok := s.options.Declared.Icons[name]
	if !ok {
		s.fail(fmt.Errorf("the image icon %s is not declared", name))
		return
	}
	var left, top, wide, high float32
	if _, err := fmt.Sscanf(icon.Box, "%g %g %g %g", &left, &top, &wide, &high); err != nil || high <= 0 {
		s.fail(fmt.Errorf("the box %q of the icon %s is no box of a width and a positive height: %v", icon.Box, name, err))
		return
	}
	ui.Image(c, s.parsedIcon(s.iconDocument(name, "", strings.ReplaceAll(icon.SVG, "currentColor", color)))).Size(height*wide/high, height)
}

// modeValue is the chrome value of the mode color name in the palette mode: name-dark or name-light (F1987-6.24).
func (s *Shell) modeValue(name string) string {
	return s.options.Declared.ChromeValue(name + "-" + s.settings.Scheme())
}

// drawChrome draws the chrome bar of the window, a band of the card color with its edge under it: the logo, the tabs of the projects and the
// switches. The project home has no layout, so its bar leaves out the project list and the balance.
func (s *Shell) drawChrome(c *ui.Context) {
	browsing := s.browsing || s.opened() == nil
	// The bar is chromeBar of docs/spec/components/menu.json; the frame scope takes the text size input over it.
	s.chromeBar(c, "core.chrome.bar", s.chromeHeight(), s.controlsWidth, func() {
		// The logo is chromeBrand of docs/spec/components/menu.json.
		s.chromeBrand(c, "core.chrome.projects", "core.projects.browse", "soksak", "brand-logo", nil)
	}, func() {
		// The project tabs take the room of the bar that is left, tabs-gap apart.
		ui.Row(c).Grow(1).MinWidth(0).Clip().AlignItems(ui.Center).Gap(s.frameLength(s.metrics.tabsGap)).Children(func() {
			if !browsing && s.projectTabsPlace() == "top" {
				for _, project := range s.projects {
					s.drawProjectTab(c, project, false, 0)
				}
				s.chromeBarAdd(c, "core.project-tab.add", "core.projects.browse", "+", nil, "project")
			}
		})
		s.drawSettingsChip(c)
		// The tools take the push of the project home, the screen of body[data-screen=home] of the page, while the window browses and the
		// settings tab is not in front (screenOfWindow of settings-chip.js).
		s.chromeTools(c, func() { s.drawChromeActs(c, browsing) }, browsing && !s.settingsTabInFront())
	}).ObserveInput(s.placeInput(FrameScope()))
}

// drawChromeActs draws the window tools of the title bar for the screen in front (docs/spec/external-sidebars.md#window-tools): on the
// work screen the four side switches, a separator and the settings button; on the project home only the settings button. The settings
// tab shows none.
func (s *Shell) drawChromeActs(c *ui.Context, browsing bool) {
	// The settings tab in front shows no tool, and its settings entry is the chip beside the project tabs. The bell is drawn on every screen.
	if !s.settingsTabInFront() {
		s.drawChromeTools(c, browsing)
	}
	// The bell is the last element of the title bar, after the tools of the screen (docs/spec/notifications.md#bell), chromeBell of
	// docs/spec/components/menu.json, pressed while the notice center is open.
	s.chromeBell(c, "core.chrome.notices", "core.notices.toggle", s.bellTitle(), "bell", nil, s.errors.noticeOpen, s.bellCount(c))
}

// drawChromeTools draws the tools of the work screen or the project home: the side switches and their separator on the work screen, then the
// settings button.
func (s *Shell) drawChromeTools(c *ui.Context, browsing bool) {
	if !browsing {
		// The switch of each side shows or hides its window sidebar, in the order left, right, top, bottom. It shows the applied value of
		// its side and writes the negated value to the scope that the applied value comes from.
		for _, side := range layout.WindowSides {
			on, _ := s.settings.Value(side).(bool) // silent: the settings store checks the type of the value.
			s.chromeSwitch(c, "core.chrome."+side, "core.settings.change", sideNames[side]+" 사이드바 보이기", "panel-"+side,
				settingChange{Key: side, Value: !on, Scope: s.settings.Source(side)}, on)
		}
		// The separator is chromeToolSeparator of docs/spec/components/menu.json, the design .tb-sep.
		s.chromeToolSeparator(c)
	}
	s.chromeAct(c, "core.chrome.settings", "core.settings.open", "설정", "settings", nil)
}

// generated:begin chromeBrand by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeBrand draws the logo of the workbench at the start of the title bar: the declared icon icon, an image of its own colors, at the
// text size brand-logo-at-base in the mode color brand-text, and label is its name and its tooltip. It presses the command command with
// params under the element name name.
func (s *Shell) chromeBrand(c *ui.Context, name, command, label, icon string, params any) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Shrink(0).Center()
	button.Children(func() {
		s.drawImageIcon(c, icon, s.modeValue("brand-text"), s.frameLength(s.textAt(s.metrics.brandLogoAtBase)))
	})
	return button
}

// generated:end chromeBrand

// generated:begin chromeAct by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeAct draws an icon button of the title bar, the settings button: the declared icon icon at the named stroke act in the color fg2,
// and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) chromeAct(c *ui.Context, name, command, label, icon string, params any) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.frameLength(s.step("r-2")))
	button.Size(s.frameLength(s.metrics.actW), s.frameLength(s.metrics.actH)).Shrink(0).Center().Radius(s.frameLength(s.step("r-2")))
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in bg4 (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(s.palette.Bg4)
	}
	button.Children(func() {
		size := s.frameLength(s.metrics.actIcon)
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end chromeAct

// generated:begin chromeSwitch by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeSwitch draws a side switch of the title bar, pressed while its window sidebar shows: the declared icon icon at the named stroke act
// in the color fg2, and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) chromeSwitch(c *ui.Context, name, command, label, icon string, params any, pressed bool) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer).Checked(pressed)
	s.partFocus(button, button.FocusVisible(), s.frameLength(s.step("r-2")))
	button.Size(s.frameLength(s.metrics.actW), s.frameLength(s.metrics.actH)).Shrink(0).Center().Radius(s.frameLength(s.step("r-2")))
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in bg4 (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(s.palette.Bg4)
	}
	button.Children(func() {
		size := s.frameLength(s.metrics.actIcon)
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end chromeSwitch

// drawWindowRoot draws the root of the window: the document documentRoot that holds the chrome, the cards and the status bar, as the
// watched element of the binder.
func (s *Shell) drawWindowRoot(c *ui.Context, width, height float32) ui.Element {
	return s.binder.Watched(s.documentRoot(c, width, height))
}

// generated:begin documentRoot by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// documentRoot draws the document of a workbench window, the root that holds every other part: the column of width by height in bg with the
// text in fg, which keeps every word whole and clips what leaves it.
func (s *Shell) documentRoot(c *ui.Context, width, height float32) ui.Element {
	return ui.Column(c).Size(width, height).Background(s.palette.Bg).TextColor(s.palette.Fg).KeepAll().Clip()
}

// documentRootTheme sets on theme the colors of the document of a workbench window, the root that holds every other part, bg and fg, the
// font stack of the font setting, and the focus ring of a control that the keyboard focuses: focus-outline wide in focus, inside the edge
// of the control.
func (s *Shell) documentRootTheme(theme *ui.Theme) {
	theme.Background, theme.Text, theme.Font = s.palette.Bg, s.palette.Fg, s.fontFamily()
	outline := float32(s.options.Declared.ChromeNumber("focus-outline", "px"))
	theme.Focus, theme.FocusRingWidth, theme.FocusRingOffset = s.palette.Focus, outline, -outline
}

// generated:end documentRoot

// actColor is the colour of the icon or text of a switch of the title bar: fg2 at rest, and fg when hovered. The on state does not
// change the colour: in the design cascade .c-btn.ghost (docs/design/settings-projects-plugins.html line 180) comes after .tb-tg[aria-pressed=true]
// (line 87) with the same specificity, so the pressed switch keeps fg2, and only the hover rule (line 181) draws fg.
func (s *Shell) actColor(on, hovered bool) ui.Color {
	if hovered {
		return s.palette.Fg
	}
	return s.palette.Fg2
}

// generated:begin chromeTools by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeTools draws the group of tools at the end of the title bar: a row of no element name, and children draws its items.
func (s *Shell) chromeTools(c *ui.Context, children func(), inbodyscreenhome bool) {
	row := ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.frameLength(s.step("u-1")))
	if inbodyscreenhome {
		row.Margin(0, 0, 0, ui.Auto)
	}
	row.Children(children)
}

// generated:end chromeTools

// generated:begin chromeToolSeparator by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeToolSeparator draws the thin line of the design .tb-sep between the side switches and the settings button of the title bar.
func (s *Shell) chromeToolSeparator(c *ui.Context) {
	ui.Box(c).Size(s.frameLength(1), s.frameLength(s.step("u-8"))).Margin(0, s.frameLength(s.step("u-2")), 0, s.frameLength(s.step("u-2"))).Shrink(0).Background(s.palette.Line2)
}

// generated:end chromeToolSeparator

// generated:begin chromeBell by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeBell draws the bell at the end of the title bar, pressed while the notice center is open, which toggles the notice center and holds
// the count of the unread notices over its corner: the declared icon icon at the named stroke act in the color fg2, and label is its name
// and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) chromeBell(c *ui.Context, name, command, label, icon string, params any, pressed bool, count func()) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer).Checked(pressed)
	s.partFocus(button, button.FocusVisible(), s.frameLength(s.step("r-2")))
	button.MarginStart(s.frameLength(s.step("u-1")))
	button.Size(s.frameLength(s.metrics.actW), s.frameLength(s.metrics.actH)).Shrink(0).Center().Radius(s.frameLength(s.step("r-2")))
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in bg4 (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(s.palette.Bg4)
	}
	button.Children(func() {
		size := s.frameLength(s.metrics.actIcon)
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
		if count != nil {
			offset := s.frameLength(s.metrics.noticeBadgeOffset)
			ui.Box(c).Absolute().Top(offset).Right(offset).Children(count)
		}
	})
	return button
}

// generated:end chromeBell

// generated:begin chromeBellCount by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeBellCount draws the count of the unread notices over the corner of the bell, in focus, or in the error color while a warning or an
// error is unread, showing text in the color bg, in the tone of tone. It is no element.
func (s *Shell) chromeBellCount(c *ui.Context, tone, text string) {
	fill := s.palette.Focus
	switch tone {
	case "problem":
		fill = s.palette.No
	}
	height := s.frameLength(s.metrics.noticeBadgeMin)
	pad := [4]float32{0, s.frameLength(s.metrics.toastMorePadX), 0, s.frameLength(s.metrics.toastMorePadX)}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.frameLength(s.metrics.noticeBadgeRadius)).Background(fill).Height(height).MinWidth(s.frameLength(s.metrics.noticeBadgeMin)).Center().Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.frameLength(s.textCaption())).FixedLineHeight(height).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.textCaption()) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Bg)
	})
}

// generated:end chromeBellCount
// generated:begin chromeSettingsChip by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeSettingsChip draws the group of the settings tab chip beside the project tabs, framed while the settings tab is in front: a row of
// no element name, and children draws its items.
func (s *Shell) chromeSettingsChip(c *ui.Context, children func(), active bool) {
	row := ui.Row(c).Shrink(0).Padding(0, s.frameLength(s.step("u-1")), 0, 0).AlignItems(ui.Center).Radius(s.frameLength(s.step("r-2")))
	if active {
		row.Background(s.palette.Bg4).Border(s.palette.BorderWidth, s.palette.Line2)
	}
	row.Children(children)
}

// generated:end chromeSettingsChip
// generated:begin chromeSettingsChipOpen by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeSettingsChipOpen draws the open button of the settings tab chip, the gear and its label, in fg while the tab is in front, showing
// label in the color fg2. It presses the command command with params under the element name name.
func (s *Shell) chromeSettingsChipOpen(c *ui.Context, name, command, label, icon string, params any, active bool) ui.Element {
	color, edge := s.palette.Fg2, ui.Color{}
	if active {
		color = s.palette.Fg
	}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).AlignItems(ui.Center).Gap(s.frameLength(s.step("u-3"))).Padding(0, s.frameLength(s.step("u-6")), 0, s.frameLength(s.step("u-6"))).Radius(s.frameLength(s.step("r-2")))
	s.partFocus(button, button.FocusVisible(), s.frameLength(s.step("r-2")))
	button.Height(s.frameLength(s.step("line-base") + 2*s.step("u-1")))
	button.Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(s.frameLength(s.metrics.actIcon), s.frameLength(s.metrics.actIcon)).TextColor(color)
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.frameLength(s.step("size-control"))).FixedLineHeight(s.frameLength(s.step("line-control"))).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.step("size-control")) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
}

// generated:end chromeSettingsChipOpen
// generated:begin chromeSettingsChipClose by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeSettingsChipClose draws the close button of the settings tab chip: the declared icon icon at the named stroke design in the color
// fg3, and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) chromeSettingsChipClose(c *ui.Context, name, command, label, icon string, params any) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.frameLength(s.metrics.setRIn))
	button.Size(s.frameLength(whole(s.step("size-control")+2*s.step("u-2"))), s.frameLength(whole(s.step("size-control")+2*s.step("u-2")))).Shrink(0).Center().Radius(s.frameLength(s.metrics.setRIn))
	color := s.palette.Fg3
	// The hover draws the icon in the token fg and the background in line2 (docs/design/settings-projects-plugins.html, .tchip-x:hover).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(s.palette.Line2)
	}
	button.Children(func() {
		size := s.frameLength(s.metrics.setMenuIcon)
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end chromeSettingsChipClose
// generated:begin chromeBarAdd by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeBarAdd draws the add button + at the end of a tab strip or of the column of the projects, showing text in the color muted. It
// presses the command command with params under the element name name.
func (s *Shell) chromeBarAdd(c *ui.Context, name, command, text string, params any, place string) ui.Element {
	place = s.choiceOr("chromeBarAdd", "place", place, "project", "project", "space", "column")
	background := ui.Color{}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.frameLength(s.step("size-title"))).AlignItems(ui.Center).Justify(ui.Center).Radius(s.frameLength(s.metrics.barTabRadius))
	s.partFocus(button, button.FocusVisible(), s.frameLength(s.metrics.barTabRadius))
	if place == "project" {
		button.Height(s.frameLength(s.metrics.projectChipH))
	}
	if place == "space" {
		button.Height(s.frameLength(s.metrics.spaceTabH))
	}
	if place == "column" {
		button.Height(s.frameLength(s.metrics.projectTabAddH)).FillWidth()
	}
	// The hover draws the background in bg4 (docs/design/settings-projects-plugins.html, .c-btn.ghost:hover:not(:disabled)).
	hovered := button.Hovered()
	if hovered {
		background = s.palette.Bg4
	}
	button.Background(background)
	button.Children(func() {
		ui.Text(c, text).Padding(0, s.frameLength(s.step("u-4")), 0, s.frameLength(s.step("u-4"))).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.frameLength(s.step("size-title"))).FixedLineHeight(s.frameLength(s.step("line-title"))).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.step("size-title")) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
	})
	return button
}

// generated:end chromeBarAdd
// generated:begin chromeBar by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeBar draws the title bar of the window, a band of the card color with its edge under it: the brand, then the project tabs, the
// settings tab chip and the tools, which moves the window and keeps the room of the window controls at its start as the element name, which
// is also its label: a row, and each nested part draws its items. It returns the row, which its caller places.
func (s *Shell) chromeBar(c *ui.Context, name string, height, controls float32, brand, children func()) ui.Element {
	return ui.Row(s.binder.Name(c, name, "")).Height(height).Shrink(0).Padding(0, s.step("u-4"), 0, s.step("u-6")+controls).FillWidth().DragWindow().AlignItems(ui.Center).Gap(s.step("u-6")).Background(s.palette.Card).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Edge).Role(ui.RoleGroup).Label(name).Children(func() {
		ui.Row(c).Margin(0, s.step("u-1"), 0, 0).Shrink(0).Children(func() {
			brand()
		})
		children()
	})
}

// generated:end chromeBar

// generated:begin pickerLayer by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// pickerLayer draws the popover card of a picker layer, its question over its items, at most picker-max-h high at the frame factor as the
// element name labelled by label: a row, and items draws its items.
func (s *Shell) pickerLayer(c *ui.Context, name, label string, items func(), grouped, inplanegutter bool) {
	row := ui.Column(s.binder.Name(c, name, "")).MaxHeight(s.frameLength(float32(s.options.Declared.ChromeNumber("picker-max-h", "px")))).Padding(s.frameLength(s.step("u-2")), s.frameLength(s.step("u-2")), s.frameLength(s.step("u-2")), s.frameLength(s.step("u-2"))).MinWidth(s.frameLength(s.step("w-picker-min"))).MaxWidth(s.frameLength(s.step("w-picker"))).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.radiusRatio("r-sm-ratio")).Shadow(0, s.frameLength(s.step("u-6")), s.frameLength(s.step("u-16")), 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("picker-shadow-alpha", "")))).LineHeight(float32(s.options.Declared.ChromeNumber("line-height", ""))).Role(ui.RoleGroup).Label(label)
	if grouped {
		row.MaxWidth(s.frameLength(s.step("w-picker-grouped"))).MaxHeight(min(s.frameLength(float32(s.options.Declared.ChromeNumber("picker-grouped-max-h", "px"))), s.windowLess(c, s.frameLength(s.step("u-12")))))
	}
	row.Children(items)
}

// generated:end pickerLayer

// generated:begin dialogBackdrop by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// dialogBackdrop draws the backdrop of an open dialog over the whole window, the title bar included, under the error toasts, which takes
// every pointer under the dialog and blurs the window by scrim-blur: a row of no element name, and items draws its items. It returns the
// row, which its caller places.
func (s *Shell) dialogBackdrop(c *ui.Context, items func()) ui.Element {
	return s.binder.Watched(ui.Row(c)).Absolute().Left(0).Top(0).Right(0).Bottom(0).AlignItems(ui.Stretch).KeepAll().Modal().Children(items)
}

// dialogBackdropBlur is the blur of what lies under the backdrop of an open dialog over the whole window, the title bar included, under the
// error toasts, which takes every pointer under the dialog and blurs the window by scrim-blur, which the root of the window takes.
func (s *Shell) dialogBackdropBlur() float32 {
	return float32(s.options.Declared.ChromeNumber("scrim-blur", "px"))
}

// generated:end dialogBackdrop
// generated:begin dialogSeat by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// dialogSeatLayer is the layer of the seat of a plugin dialog or a modal surface, the content of the window below the title bar over every
// other surface, dialog-seat-z, which orders its surface host among the hosts of the window.
const dialogSeatLayer = 30

// dialogSeat is the seat of a plugin dialog or a modal surface, the content of the window below the title bar over every other surface: the
// box of the content of a window of width by height below the title bar, at which mygo places the native view of the seat over every other
// element.
func (s *Shell) dialogSeat(width, height float32) layout.Rect {
	top := s.chromeHeight()
	return layout.Rect{X: 0, Y: float64(top), W: float64(width), H: float64(max(0, height-top))}
}

// generated:end dialogSeat
// generated:begin layerSeat by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// layerSeatLayer is the layer of the seat of a layer of the plane, at the frame of the layer over the cards and under a dialog,
// layer-seat-z, which orders its surface host among the hosts of the window.
const layerSeatLayer = 20

// generated:end layerSeat

// generated:begin appBackground by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// appBackground paints the background of the window in bg, over the whole body behind every part, which the compositor cuts the native
// surfaces out of in rect with p.
func (s *Shell) appBackground(p *ui.Painter, rect ui.Rect) {
	fill := s.palette.Bg
	p.Fill(rect, fill, 0)
}

// generated:end appBackground

// generated:begin pickerHead by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// pickerHead draws the question line at the top of a picker layer, in the caption size spaced by the tracking of a section, showing text in
// the color muted. It is no element.
func (s *Shell) pickerHead(c *ui.Context, text string) {
	ui.Text(c, text).Padding(s.frameLength(s.step("u-2")), s.frameLength(s.step("u-4")), s.frameLength(s.step("u-3")), s.frameLength(s.step("u-4"))).Font(s.fontToken("font")).FontSize(s.frameLength(s.textCaption())).FixedLineHeight(lineBox(s.frameLength(s.textCaption()), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.textCaption()) * float32(s.options.Declared.ChromeNumber("section-tracking", "em"))).TextColor(s.palette.Muted)
}

// generated:end pickerHead
// generated:begin pickerGroup by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// pickerGroup draws the heading of a group of the picker, the map of its plane and its name at the depth of the group: a row of no element
// name, and each nested part draws its items.
func (s *Shell) pickerGroup(c *ui.Context, group, plane, bounds, label string, children func(), depth int) {
	ui.Row(c).Padding(s.frameLength(s.step("u-3")), s.frameLength(s.step("u-4")), s.frameLength(s.step("u-2")), s.frameLength(s.step("u-4"))+float32(depth)*s.frameLength(s.step("u-6"))).FillWidth().AlignItems(ui.Center).Gap(s.frameLength(s.step("u-4"))).Children(func() {
		ui.Box(s.binder.Name(c, "core.picker.group-icon", group)).Size(s.frameLength(s.step("u-12")), s.frameLength(s.step("size-lead"))).Role(ui.RoleGroup).Label("core.picker.group-icon").Center().Children(func() {
			if svg := s.svgIcon(plane, bounds, "picker-group"); svg != nil {
				ui.Icon(c, svg).Size(s.frameLength(s.step("u-12")), s.frameLength(s.step("size-lead"))).TextColor(s.palette.Muted)
			}
		})
		ui.Text(s.binder.Name(c, "core.picker.group-name", group), label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.frameLength(s.step("size-small"))).FixedLineHeight(s.frameLength(s.step("line-small"))).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.step("size-small")) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
		children()
	})
}

// generated:end pickerGroup

// generated:begin pickerItem by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// pickerItem draws an item of the picker: its icon, its name and its mark at the end of the row, at the depth of its group, showing label
// in the color fg. It presses the command command with params under the element name name.
func (s *Shell) pickerItem(c *ui.Context, name, command, key, label, icon, bounds, mark string, params any, active, grouped bool, depth int, focus func(ui.Element) bool) ui.Element {
	background := ui.Color{}
	slot := s.frameLength(s.step("size-lead"))
	if grouped {
		slot = s.frameLength(s.step("u-12"))
	}
	var button ui.Element
	ui.Box(c).FillWidth().Children(func() {
		row := ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(s.frameLength(s.step("u-4"))).Padding(s.frameLength(s.step("u-3")), s.frameLength(s.step("u-4")), s.frameLength(s.step("u-3")), s.frameLength(s.step("u-4"))+float32(depth)*s.frameLength(s.step("u-6"))).Radius(s.frameLength(s.step("r-2")))
		button = s.binder.Press(c, name, command, key, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer)
		button.Absolute().Left(0).Top(0).Right(0).Bottom(0).FocusRing(false)
		highlighted := focus(button)
		// The hover draws the background in bg4 (docs/design/settings-projects-plugins.html, .br-row:hover and .vs-ext:hover).
		if button.Hovered() {
			background = s.palette.Bg4
		}
		if highlighted || button.FocusVisible() {
			background = s.palette.Bg4
		}
		if active {
			background = s.palette.AccSoft
		}
		row.Background(background)
		row.Children(func() {
			ui.Box(s.binder.Name(c, "core.picker.item-icon", key)).Size(slot, s.frameLength(s.step("size-lead"))).Role(ui.RoleGroup).Label(label).Center().Children(func() {
				if svg := s.svgIcon(icon, bounds, "icon"); svg != nil {
					ui.Icon(c, svg).Size(s.frameLength(s.step("size-lead")), s.frameLength(s.step("size-lead"))).TextColor(s.palette.Fg)
				}
			})
			ui.Text(s.binder.Name(c, "core.picker.item-name", key), label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.frameLength(s.textControl())).FixedLineHeight(lineBox(s.frameLength(s.textControl()), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.textControl()) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
			ui.Text(c, mark).Padding(0, 0, 0, s.frameLength(s.step("u-4"))).Margin(0, 0, 0, ui.Auto).SingleLine().Font(s.fontToken("font")).FontSize(s.frameLength(s.textCaption())).FixedLineHeight(lineBox(s.frameLength(s.textCaption()), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.textCaption()) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
		})
	})
	return button
}

// generated:end pickerItem
// generated:begin workArea by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// workArea draws the work area below the title bar: the settings tab and the work screen, beside the columns of the project tabs: a row of
// no element name, and children draws its items.
func (s *Shell) workArea(c *ui.Context, children func(), inbodyscreenhome bool) {
	row := ui.Row(c).Grow(1).Shrink(1).MinHeight(0).AlignItems(ui.Stretch)
	if inbodyscreenhome {
		row.Hidden(true)
	}
	row.Children(children)
}

// generated:end workArea

// generated:begin workScreen by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// workScreen draws the work screen: the space tabs, the stage of the plane and the row of the project tabs, stacked, over which the closed
// settings hint is placed: a row of no element name, and children draws its items.
func (s *Shell) workScreen(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end workScreen

// generated:begin surfaceModuleHost by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// surfaceModuleHost is the host of the view of a surface in its slot: mygo draws no element of it; it places the native view of the surface
// at its slot and sends the view the text factor of the card, which the page writes as the zoom of the host.

// generated:end surfaceModuleHost

// generated:begin projectTabs by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// projectTabs draws the row of the project tabs in the title bar, as high as the chrome row less its block padding, which clips the tabs it
// has no room for: a row of no element name, and children draws its items.
func (s *Shell) projectTabs(c *ui.Context, children func(), inbodyscreenhome bool) {
	row := ui.Row(c).Height(s.frameLength(s.metrics.chromeRowH)).PaddingY(s.frameLength(s.metrics.tabsPad)).AlignItems(ui.Stretch).Grow(1).Shrink(1).MinWidth(0).AlignSelf(ui.Center).AlignItems(ui.Stretch).Gap(s.frameLength(s.metrics.tabsGap)).Clip()
	if inbodyscreenhome {
		row.Hidden(true)
	}
	row.Children(children)
}

// generated:end projectTabs



// generated:begin topLayerCopy by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// topLayerCopy draws a copy of a part of the main page in the layer document of the top layer, at the box of the part, in its classes and
// with its markup: a row of no element name, and children draws its items.
func (s *Shell) topLayerCopy(c *ui.Context, left, top, width, height float32, markup, classes string, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Absolute().Left(left).Top(top).Width(width).Height(height).Children(children)
}

// generated:end topLayerCopy

// generated:begin topLayerSheet by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// topLayerSheet draws the style sheet of the layer document of the top layer, which holds the rules of the main page: a row of no element
// name, and children draws its items.
func (s *Shell) topLayerSheet(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Children(children)
}

// generated:end topLayerSheet
// generated:begin tooltipFrame by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// tooltipFrame draws the frame of the tooltip of an element, the floating surface of the design (.set-pop) around the text of the tooltip:
// one line for each line of the text in fg at the small text size, inside the padding u-2 above and below and u-4 at the sides: a row of no
// element name, and each nested part draws its items.
func (s *Shell) tooltipFrame(c *ui.Context, text string, children func()) {
	ui.Row(c).Padding(s.step("u-2"), s.step("u-4"), s.step("u-2"), s.step("u-4")).AlignItems(ui.Stretch).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setPopR).Shadow(0, s.metrics.setPopShadowY, s.metrics.setPopShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-pop-shadow-opacity", "")))).Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(s.lineUp(s.textSmall(), s.metrics.lineHeightTight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
		children()
	})
}

// generated:end tooltipFrame

// generated:begin pickerList by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// pickerList draws the list of the items of the picker under its question, which scrolls while the question stays: a row of no element
// name, and children draws its items.
func (s *Shell) pickerList(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Children(children)
}

// generated:end pickerList
