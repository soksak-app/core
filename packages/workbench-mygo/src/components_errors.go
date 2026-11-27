package workbench

import "github.com/egoist/mygo/ui"

// The components of the toast stack (F1290-15): each one draws one object of a toast, and drawErrorToasts composes them. The
// metrics and colors of the shell are read here, so the composition passes only the values that differ per toast.

// drawToastBox draws the box of a toast row with its size, its padding and its card.
func drawToastBox(c *ui.Context, s *Shell, row toastRow) ui.Element {
	m := s.metrics
	return ui.Row(c).Size(row.width, row.height).Shrink(0).AlignItems(ui.Start).Gap(m.toastGap).Padding(m.toastPadTop, m.toastPadRight, m.toastPadBottom, m.toastPadX).
		Background(s.palette.Card).Radius(s.radiusMiddle())
}

// drawToastBody draws the column of a toast that holds its title, its body and its actions.
func drawToastBody(c *ui.Context, s *Shell, textWidth float32, children func()) {
	ui.Column(c).Width(textWidth).Shrink(0).Gap(s.metrics.toastGap).Children(children)
}

// drawToastText draws the body text of a toast.
func drawToastText(c *ui.Context, s *Shell, text string, textWidth float32) {
	ui.Text(c, text).Wrap().TextColor(s.palette.Muted).Label(text).Width(textWidth).Shrink(0).LineHeight(s.metrics.lineHeight).KeepAll()
}

// drawToastActionRow draws the row of the actions of a toast.
func drawToastActionRow(c *ui.Context, s *Shell, children func()) {
	ui.Row(c).Gap(s.metrics.toastGap).Children(children)
}

// drawToastCloseMark draws the close glyph of a toast.
func drawToastCloseMark(c *ui.Context, s *Shell) {
	ui.Text(c, "×").SingleLine().LineHeight(s.metrics.lineHeight).TextColor(s.palette.Fg)
}

// drawToastPopup draws the absolute box that holds the toast stack at the top of the window.
func drawToastPopup(c *ui.Context, s *Shell, top, width, height float32) ui.Element {
	return ui.Box(c).Absolute().Top(top).Right(s.metrics.toastRight).Size(width, height)
}

// drawToastCount draws the count of the toasts that the stack does not show.
func drawToastCount(c *ui.Context, s *Shell, text string) {
	ui.Text(c, text).SingleLine().TextColor(s.palette.Muted)
}

// drawToastScroll draws the scroll area of a toast stack that is taller than its popup.
func drawToastScroll(c *ui.Context, s *Shell, children func()) {
	ui.Scroll(c).Fill().Column().AlignItems(ui.End).Gap(s.metrics.toastGap).Children(children)
}

// drawErrorText draws the title of a toast, the one element that takes the error color.
func drawErrorText(c *ui.Context, text string) ui.Element {
	return ui.Text(c, text).Wrap().TextColor(c.Theme().Danger).Role(ui.RoleStatus).Label(text)
}
