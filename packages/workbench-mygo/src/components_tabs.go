// The bar tab component of the mygo workbench (F1290-11): the chip of a tab with its name, its activity mark and its close button.
// chrome.go and the bars call it, and it draws its object with the builder chain of the function it replaced.
package workbench

import "github.com/egoist/mygo/ui"

func (s *Shell) drawBarTab(c *ui.Context, tab barTab) {
	if s.renaming != nil && s.renaming.renameTarget == tab.rename {
		s.drawRenameField(c, s.frameLength(s.metrics.barTabRootW), s.frameFont(s.textControl()))
		return
	}
	m := s.metrics
	size := s.frameFont(s.textControl())
	pad := s.frameLength(m.spaceTabPad)
	line := lineBox(size, m.lineHeight)
	high := s.frameLength(m.spaceTabH)
	if tab.project {
		high, pad = s.frameLength(m.projectChipH), s.frameLength(m.projectChipPad)
	}
	holder := ui.Box(c.Key(tab.key)).Shrink(0)
	color, fill := s.barTabColors(tab, holder.Hovered())
	holder.Children(func() {
		// The whole chip is the button, so a press above its name shows its project or space. A control does not hold a control, so the
		// close button stands over the room that the chip keeps for it.
		chip := tab.pick().Height(high).AlignItems(ui.Center).Radius(tab.radius[0], tab.radius[1], tab.radius[2], tab.radius[3]).
			Label(tab.title).Tooltip(tab.title).Background(fill)
		s.renameOnDoubleClick(chip, tab.rename)
		if tab.drag != nil {
			chip.Drag(tab.drag)
		}
		if tab.drop != nil {
			tab.drop(chip)
		}
		room := pad
		if tab.close != nil {
			mark := spanWidth(c, ui.Span{Text: tabCloseMark, Size: size, Font: s.fontFamily()})
			room = s.frameLength(m.barGap) + mark + 2*s.frameLength(m.barXPad) + pad
		}
		// The icon of the activity of the project or the space stands before the name, over the room that the chip keeps for it
		// (docs/spec/activity.md#drawing).
		icon, gap := s.activityMark(size)
		start := pad
		if tab.activity != "" {
			start += icon + gap
		}
		chip.Children(func() {
			ui.Row(c).Padding(0, room, 0, start).Children(func() {
				ui.Text(c, tab.title).SingleLine().Ellipsis("…").FontSize(s.frameFont(s.barTabText())).Font(m.barTabFont).MaxWidth(s.frameLength(m.barTabMaxW)).TextColor(color)
			})
		})
		if tab.activity != "" {
			ui.Box(c).Absolute().Left(pad).Top((high - icon) / 2).Children(func() { s.drawActivity(c, tab.activityName, tab.id, tab.activity, icon) })
		}
		if tab.close == nil {
			return
		}
		closing := tab.close()
		closing.Absolute().Top((high - line) / 2).Right(pad).Height(line).PaddingX(s.frameLength(m.barXPad)).AlignItems(ui.Center).Label("닫기").Tooltip("닫기")
		if !closing.Hovered() {
			closing.Opacity(m.barXOpacity)
		}
		closing.Children(func() {
			ui.Text(c, tabCloseMark).SingleLine().FontSize(size).TextColor(color)
		})
	})
}

// drawDropZone draws the box where a drop lands, over the cards of the stage: the area of the drop in the focus colour, with the
// radius of the card and the border of the drop (the .drop rules of packages/workbench/app.css).
func (s *Shell) drawDropZone(c *ui.Context, left, top, width, height, border float32) {
	ui.Box(s.binder.Name(c, "core.drop", "")).Role(ui.RoleGroup).Label("놓을 자리").Absolute().Left(left).Top(top).Size(width, height).Radius(s.palette.CardRadius()).
		Background(faded(s.palette.Focus, s.metrics.dropMix)).Border(border, s.palette.Focus)
}

// barTabColors returns the text color and the fill of a tab.
func (s *Shell) barTabColors(tab barTab, hovered bool) (ui.Color, ui.Color) {
	m := s.metrics
	if tab.on {
		if tab.tint != "" {
			return s.palette.Fg, faded(ui.Hex(tab.tint), m.projectTabMix)
		}
		if !tab.project {
			return s.palette.Fg, s.palette.AccSoft
		}
		return s.palette.Fg, faded(s.palette.Rail, m.chipOnMix)
	}
	if hovered {
		return s.palette.Fg3, faded(s.palette.Fg, m.chipHoverMix)
	}
	return s.palette.Fg3, ui.Transparent
}
