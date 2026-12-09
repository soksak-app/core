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

// drawBell draws the bell of the title bar: its unread count in the error token while an unread warning or error exists, else in the accent
// (docs/spec/notifications.md#bell).
func (s *Shell) drawBell(c *ui.Context) {
	scale := float32(s.text.Frame())
	unread, problems := s.errors.UnreadNotices()
	// The count is the badge chromeBellCount of the spec, in the tone problem while an unread notice is a warning or an error; its place
	// over the corner of the bell stays here.
	badge := func() {
		if unread == 0 {
			return
		}
		tone := ""
		if problems {
			tone = "problem"
		}
		ui.Box(c).Absolute().Top(0).Right(0).Children(func() {
			s.chromeBellCount(c, tone, strconv.Itoa(unread))
		})
	}
	s.drawAct(c, s.binder.Press(c, "core.chrome.notices", "core.notices.toggle", "", nil), s.bellTitle(), "bell", s.errors.noticeOpen, scale, badge)
}

// drawSettingsChip draws the chip of the settings tab beside the project tabs while the window has a settings tab
// (docs/spec/settings.md#opening-and-closing). The chip runs core.settings.open, which brings the tab to the front, and its close
// control runs core.settings.close. The chip has the rail border while the tab is in front.
func (s *Shell) drawSettingsChip(c *ui.Context) {
	if !s.settingsTab.open {
		return
	}
	m := s.metrics
	front := s.settingsTabInFront()
	size := s.frameFont(s.textControl())
	// In front the chip and its close control stand in one group with the surface bg4 and the border line2 (the design group .tgroup.on).
	// The chip keeps the transparent border bw of .settings-chip__open in front and behind, so its size does not change.
	gap := s.frameLength(m.chromeGap)
	// The chip is a line of the base text with u-1 above and below it (heightOf of scale.js).
	chipH := s.frameLength(s.step("line-base") + 2*s.step("u-1"))
	chips := func() {
		open := s.binder.Press(c, "core.settings-tab.chip", "core.settings.open", "", nil)
		chip := open.Height(chipH).PaddingX(s.frameLength(s.step("u-6"))).AlignItems(ui.Center).Radius(s.radiusSmall()).Gap(s.frameLength(s.step("u-3"))).
			Border(s.palette.BorderWidth, ui.Transparent)
		chip.Label("설정").Children(func() {
			// The gear is the settings icon of the title bar gear, at its size and stroke.
			icon := s.frameLength(m.actIcon)
			ui.Icon(c, s.settingsGearIcon()).Size(icon, icon).TextColor(s.settingsChipColor(front))
			ui.Text(c, "설정").SingleLine().Font(settingsChipFont(s.settingsMono())).FontSize(size).TextColor(s.settingsChipColor(front))
		})
		// The close control is the design .tchip-x: a square of the icon box of size-control and twice u-2 (iconBoxOf of scale.js) with
		// the radius set-r-in, u-1 before the end of the group, and the icon settings-close in fg3; hovered, it fills with line2 and the icon takes fg.
		closing := s.binder.Press(c, "core.settings-tab.close", "core.settings.close", "", nil)
		side := s.frameLength(s.step("size-control") + 2*s.step("u-2"))
		closing.Size(side, side).Shrink(0).Justify(ui.Center).AlignItems(ui.Center).Radius(s.frameLength(m.titleChipXRadius)).
			Margin(0, s.frameLength(s.step("u-1")), 0, 0).Label("설정 탭 닫기").Tooltip("설정 탭 닫기")
		ink := s.palette.Fg3
		if closing.Hovered() {
			closing.Background(s.palette.Line2)
			ink = s.palette.Fg
		}
		closing.Children(func() {
			icon := s.frameLength(m.titleChipXIcon)
			ui.Icon(c, s.designIcon("settings-close")).Size(icon, icon).Shrink(0).TextColor(ink)
		})
	}
	if front {
		// A box paints its surface and border, which a row does not (the bell draws its count the same way). It is as high as the chip
		// and its border, as .settings-chip[data-on=true] is, so the chip stands at the height it has behind.
		ui.Box(c).Shrink(0).Margin(0, 0, 0, gap).Background(s.palette.Bg4).Border(s.palette.BorderWidth, s.palette.Line2).Radius(s.radiusSmall()).Children(func() {
			ui.Row(c).Shrink(0).AlignItems(ui.Center).Children(chips)
		})
		return
	}
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Margin(0, 0, 0, gap).Children(chips)
}

// drawBarAdd draws the button that adds a tab of a bar, which has no chip until the pointer stands on it. It is a .bar-tab of the bar: the
// chip height project-chip-h beside project tabs, and the space tab height space-tab-h beside space tabs (.tabs--space .bar-tab).
func (s *Shell) drawBarAdd(c *ui.Context, button ui.Element, project bool) {
	m := s.metrics
	high := m.spaceTabH
	if project {
		high = m.projectChipH
	}
	button.Height(s.frameLength(high)).PaddingX(s.frameLength(s.step("u-4"))).Radius(s.radiusSmall()).AlignItems(ui.Center).Label("+").Children(func() {
		ui.Text(c, "+").SingleLine().FontSize(s.frameFont(s.step("size-title"))).TextColor(s.palette.Muted)
	})
	if button.Hovered() {
		button.Background(faded(s.palette.Fg, m.chipHoverMix))
	}
}

// drawAct draws an icon switch, the .act of packages/workbench/app.css, with its lengths at scale.
func (s *Shell) drawAct(c *ui.Context, button ui.Element, title, icon string, on bool, scale float32, badges ...func()) {
	m := s.metrics
	button.Size(scale*m.actW, scale*m.actH).Shrink(0).Center().Radius(s.radiusSmall()).Label(title).Tooltip(title)
	color := s.actColor(on, button.Hovered())
	if button.Hovered() {
		button.Background(faded(s.palette.Fg, m.insetMix))
	}
	button.Children(func() {
		size := scale * m.actIcon
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
		for _, badge := range badges {
			badge()
		}
	})
}

// drawLogoAt draws the brand logo at height DIPs, keeping the proportions of the box of the declared icon brand-logo, in the brand text
// colour of the mode; the project home draws it so, and the title bar draws it as the button chromeBrand of the spec
// (docs/spec/projects.md#project-home).
func (s *Shell) drawLogoAt(c *ui.Context, height float32) {
	s.drawImageIcon(c, "brand-logo", s.modeValue("brand-text"), height)
}

// drawImageIcon draws the declared icon name, an image of its own colors, at height DIPs, keeping the proportions of its declared box,
// with the chrome color color for its current color (F1987-6.12). An icon of no box of two lengths is reported and not drawn.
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

// modeValue is the chrome value of the mode color name in the palette mode: name-dark or name-light (F1987-6.12).
func (s *Shell) modeValue(name string) string {
	return s.options.Declared.ChromeValue(name + "-" + s.settings.Scheme())
}

// drawChrome draws the chrome bar of the window, a band of the card color with its edge under it: the logo, the tabs of the projects and the
// switches. The project home has no layout, so its bar leaves out the project list and the balance.
func (s *Shell) drawChrome(c *ui.Context, width float32) {
	browsing := s.browsing || s.opened() == nil
	ui.Row(s.binder.Name(c, "core.chrome.bar", "")).Size(width, s.chromeHeight()).Padding(0, s.step("u-4"), 0, s.metrics.spacePad+s.controlsWidth).AlignItems(ui.Center).Gap(s.step("u-6")).
		Background(s.palette.Card).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Edge).DragWindow().
		ObserveInput(s.placeInput(FrameScope())).Role(ui.RoleGroup).Label("core.chrome.bar").Children(func() {
		// The logo is chromeBrand of docs/spec/components/menu.json; its margin is the place of the bar.
		ui.Row(c).Shrink(0).MarginEnd(s.frameLength(s.step("u-1"))).Children(func() {
			s.chromeBrand(c, "core.chrome.projects", "core.projects.browse", "soksak", "brand-logo", nil)
		})
		ui.Row(c).Grow(1).MinWidth(0).Clip().AlignItems(ui.Center).Gap(s.frameLength(s.metrics.tabsGap)).Children(func() {
			if !browsing && s.projectTabsPlace() == "top" {
				for _, project := range s.projects {
					s.drawBarTab(c, s.projectTab(c, project))
				}
				s.drawBarAdd(c, s.binder.Press(c, "core.project-tab.add", "core.projects.browse", "", nil), true)
			}
		})
		s.drawSettingsChip(c)
		s.chromeTools(c, func() { s.drawChromeActs(c, browsing) })
	})
}

// drawChromeActs draws the window tools of the title bar for the screen in front (docs/spec/external-sidebars.md#window-tools): on the
// work screen the four side switches, a separator and the settings button; on the project home only the settings button. The settings
// tab shows none.
func (s *Shell) drawChromeActs(c *ui.Context, browsing bool) {
	// The settings tab in front shows no tool, and its settings entry is the chip beside the project tabs. The bell is drawn on every screen.
	if s.settingsTabInFront() {
		s.drawBell(c)
		return
	}
	if !browsing {
		// The switch of each side shows or hides its window sidebar, in the order left, right, top, bottom. It shows the applied value of
		// its side and writes the negated value to the scope that the applied value comes from.
		for _, side := range layout.WindowSides {
			on, _ := s.settings.Value(side).(bool) // silent: the settings store checks the type of the value.
			s.chromeSwitch(c, "core.chrome."+side, "core.settings.change", sideNames[side]+" 사이드바 보이기", "panel-"+side,
				settingChange{Key: side, Value: !on, Scope: s.settings.Source(side)}, on)
		}
		// The separator is the design .tb-sep: 1 point wide, u-8 high, line2, with u-2 on both sides.
		ui.Box(c).Size(s.frameLength(1), s.frameLength(s.step("u-8"))).Margin(0, s.frameLength(s.step("u-2")), 0, s.frameLength(s.step("u-2"))).Shrink(0).Background(s.palette.Line2)
	}
	s.chromeAct(c, "core.chrome.settings", "core.settings.open", "설정", "settings", nil)
	// The bell is the last element of the title bar, after the tools of the screen (docs/spec/notifications.md#bell).
	s.drawBell(c)
}

// generated:begin chromeBrand by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeBrand draws the logo of the workbench at the start of the title bar: the declared icon icon, an image of its own colors, at the
// text size brand-logo-at-base in the mode color brand-text, and label is its name and its tooltip. It presses the command command with
// params under the element name name.
func (s *Shell) chromeBrand(c *ui.Context, name, command, label, icon string, params any) {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Shrink(0).Center()
	button.Children(func() {
		s.drawImageIcon(c, icon, s.modeValue("brand-text"), s.frameLength(s.textAt(s.metrics.brandLogoAtBase)))
	})
}

// generated:end chromeBrand

// generated:begin chromeAct by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeAct draws an icon button of the title bar, the settings button: the declared icon icon at the named stroke act in the color fg2,
// and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) chromeAct(c *ui.Context, name, command, label, icon string, params any) {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label)
	s.partFocus(button, button.FocusVisible(), s.radiusSmall())
	button.Size(s.frameLength(s.metrics.actW), s.frameLength(s.metrics.actH)).Shrink(0).Center().Radius(s.radiusSmall())
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.frameLength(s.metrics.actIcon)
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
}

// generated:end chromeAct

// generated:begin chromeSwitch by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeSwitch draws a side switch of the title bar, pressed while its window sidebar shows: the declared icon icon at the named stroke act
// in the color fg2, and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) chromeSwitch(c *ui.Context, name, command, label, icon string, params any, pressed bool) {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label).Checked(pressed)
	s.partFocus(button, button.FocusVisible(), s.radiusSmall())
	button.Size(s.frameLength(s.metrics.actW), s.frameLength(s.metrics.actH)).Shrink(0).Center().Radius(s.radiusSmall())
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html,
	// .c-btn.ghost:hover:not(:disabled)).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.frameLength(s.metrics.actIcon)
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
}

// generated:end chromeSwitch

// drawWindowRoot draws the root of the window: the column that holds the chrome, the cards and the status bar, with the background
// and text colour of the palette, and the watched element of the binder.
func (s *Shell) drawWindowRoot(c *ui.Context, width, height float32) ui.Element {
	return s.binder.Watched(ui.Column(c).Size(width, height).Background(s.palette.Bg).TextColor(s.palette.Fg).KeepAll().Clip())
}

// settingsChipColor is the colour of the icon and the text of the settings chip: fg while its tab is in front, fg2 behind it
// (docs/design/settings-projects-plugins.html, .tgroup.on .tchip and .tchip; docs/spec/settings.md#opening-and-closing).
func (s *Shell) settingsChipColor(front bool) ui.Color {
	if front {
		return s.palette.Fg
	}
	return s.palette.Fg2
}

// actColor is the colour of the icon or text of a switch of the title bar: fg2 at rest, and fg when hovered. The on state does not
// change the colour: in the design cascade .c-btn.ghost (docs/design/settings-projects-plugins.html line 180) comes after .tb-tg[aria-pressed=true]
// (line 87) with the same specificity, so the pressed switch keeps fg2, and only the hover rule (line 181) draws fg.
func (s *Shell) actColor(on, hovered bool) ui.Color {
	if hovered {
		return s.palette.Fg
	}
	return s.palette.Fg2
}

// settingsChipFont is the font of the settings chip label: the mono face of the design (.tchip font), which the caller passes as the declared
// ui-mono-font value.
func settingsChipFont(mono string) string {
	return mono
}

// generated:begin chromeTools by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block

// chromeTools draws the group of tools at the end of the title bar: a row of no element name, and children draws its items.
func (s *Shell) chromeTools(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(s.frameLength(s.step("u-1"))).Children(children)
}

// generated:end chromeTools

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
		ui.Text(c, text).SingleLine().FontSize(s.frameFont(s.textCaption())).FixedLineHeight(height).TextColor(s.palette.Bg)
	})
}

// generated:end chromeBellCount
