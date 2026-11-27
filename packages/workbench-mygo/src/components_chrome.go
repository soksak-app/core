// The title bar components of the mygo workbench (F1290-11): the acts, the settings tab chip, the add button of a bar and the bell.
// The draw functions of chrome.go compose them, and each draws its object with the builder chain of the function that it replaced, so
// the look does not change.
package workbench

import (
	"fmt"
	"strconv"

	"github.com/egoist/mygo/ui"
)

// drawBell draws the bell of the title bar: its unread count in the error token while an unread warning or error exists, else in the accent
// (docs/spec/notifications.md#bell).
func (s *Shell) drawBell(c *ui.Context) {
	scale := float32(s.text.Frame())
	unread, problems := s.errors.UnreadNotices()
	badge := func() {
		if unread == 0 {
			return
		}
		m := s.metrics
		tone := s.palette.Focus
		if problems {
			tone = s.palette.No
		}
		h := scale * m.noticeGlyph
		ui.Box(c).Absolute().Top(0).Right(0).MinWidth(h).Height(h).PaddingX(scale * m.toastMorePadX).Radius(h / 2).Background(tone).Center().Children(func() {
			ui.Text(c, strconv.Itoa(unread)).SingleLine().TextColor(s.palette.Card)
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
	// In front the chip and its close control stand in one group with the surface bg4 and the border line2 (the design group .tgroup.on),
	// and the chip has no border of its own. Behind the tab the chip keeps the edge border.
	gap := s.frameLength(m.chromeGap)
	chips := func() {
		open := s.binder.Press(c, "core.settings-tab.chip", "core.settings.open", "", nil)
		chip := open.Height(s.frameLength(m.spaceTabH)).PaddingX(s.frameLength(m.chromeGap)).AlignItems(ui.Center).Radius(s.radiusSmall()).
			Gap(s.frameLength(m.chromeGap))
		if !front {
			chip = chip.Border(s.palette.BorderWidth, s.palette.Edge)
		}
		chip.Label("설정").Children(func() {
			// The gear is the settings icon of the title bar gear, at its size and stroke.
			icon := s.frameLength(m.actIcon)
			paint := fmt.Sprintf(`fill="none" stroke="currentColor" stroke-width="%g"`, m.actStroke)
			ui.Icon(c, s.declaredIcon("0 0 24 24", paint, s.options.Declared.Icons["settings"])).Size(icon, icon).TextColor(s.palette.Fg)
			ui.Text(c, "설정").SingleLine().FontSize(size).TextColor(s.palette.Fg)
		})
		closing := s.binder.Press(c, "core.settings-tab.close", "core.settings.close", "", nil)
		closing.Height(s.frameLength(m.spaceTabH)).PaddingX(s.frameLength(m.barXPad)).AlignItems(ui.Center).Label("설정 탭 닫기").Tooltip("설정 탭 닫기")
		closing.Children(func() {
			ui.Text(c, "×").SingleLine().FontSize(size).TextColor(s.palette.Muted)
		})
	}
	if front {
		// A box paints its surface and border, which a row does not (the bell draws its count the same way).
		ui.Box(c).Shrink(0).Height(s.frameLength(m.spaceTabH)).Margin(0, 0, 0, gap).Background(s.palette.Bg4).Border(s.palette.BorderWidth, s.palette.Line2).Radius(s.radiusSmall()).Children(func() {
			ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(gap).Children(chips)
		})
		return
	}
	ui.Row(c).Shrink(0).AlignItems(ui.Center).Gap(gap).Margin(0, 0, 0, gap).Children(chips)
}

// drawBarAdd draws the button that adds a tab of a bar, which has no chip until the pointer stands on it.
func (s *Shell) drawBarAdd(c *ui.Context, button ui.Element) {
	m := s.metrics
	button.Height(s.frameLength(m.spaceTabH)).PaddingX(s.frameLength(m.barAddPad)).Radius(s.radiusSmall()).AlignItems(ui.Center).Label("+").Children(func() {
		ui.Text(c, "+").SingleLine().FontSize(s.frameFont(m.barAddText)).TextColor(s.palette.Muted)
	})
	if button.Hovered() {
		button.Background(faded(s.palette.Fg, m.chipHoverMix))
	}
}

// chromeTextAct draws a switch of the chrome bar that shows a text, the .act--text of packages/workbench/app.css.
func (s *Shell) chromeTextAct(c *ui.Context, name, command, title string) {
	m := s.metrics
	button := s.binder.Press(c, name, command, "", nil)
	button.Height(s.frameLength(m.actH)).Shrink(0).PaddingX(s.frameLength(m.chromeGap)).AlignItems(ui.Center).Radius(s.radiusSmall()).Label(title)
	color := s.palette.Muted
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, m.insetMix))
	}
	button.Children(func() {
		ui.Text(c, title).SingleLine().FontSize(s.frameFont(s.textControl())).TextColor(color)
	})
}

// drawAct draws an icon switch, the .act of packages/workbench/app.css, with its lengths at scale.
func (s *Shell) drawAct(c *ui.Context, button ui.Element, title, icon string, on bool, scale float32, badges ...func()) {
	m := s.metrics
	button.Size(scale*m.actW, scale*m.actH).Shrink(0).Center().Radius(s.radiusSmall()).Label(title).Tooltip(title)
	color := s.palette.Muted
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, m.insetMix))
	}
	if on {
		color = s.palette.Focus
	}
	paint := fmt.Sprintf(`fill="none" stroke="currentColor" stroke-width="%g"`, m.actStroke)
	button.Children(func() {
		size := scale * m.actIcon
		ui.Icon(c, s.declaredIcon("0 0 24 24", paint, s.options.Declared.Icons[icon])).Size(size, size).TextColor(color)
		for _, badge := range badges {
			badge()
		}
	})
}
