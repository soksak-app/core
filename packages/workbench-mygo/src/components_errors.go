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

// drawToastHead draws the head of a toast, the .toast__head of the page: the mark of its kind, then its title.
func drawToastHead(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Start).Shrink(0).Children(children)
}

// drawToastText draws the body text of a toast in fg, as the design's .c-toast draws its text (docs/design/settings-projects-plugins.html, line 324).
func drawToastText(c *ui.Context, s *Shell, text string, textWidth float32) {
	ui.Text(c, text).Wrap().TextColor(s.palette.Fg).Label(text).Width(textWidth).Shrink(0).LineHeight(s.metrics.lineHeight).KeepAll()
}

// drawToastActionRow draws the row of the actions of a toast.
func drawToastActionRow(c *ui.Context, s *Shell, children func()) {
	ui.Row(c).Gap(s.metrics.toastGap).Children(children)
}

// drawToastCloseMark draws the close mark of a toast that stays: the icon of the ghost close button of the design, in the color of
// toastCloseColor for the hovered state of its control.
func drawToastCloseMark(c *ui.Context, s *Shell, hovered bool) {
	ui.Icon(c, s.designIcon("settings-close")).Size(s.metrics.noticeGlyph, s.metrics.noticeGlyph).Shrink(0).TextColor(s.toastCloseColor(hovered))
}

// toastCloseColor is the color of the close mark of a toast that stays: fg2 at rest and fg when its control is hovered, as the design's
// ghost close button draws it (docs/design/settings-projects-plugins.html, .c-btn.ghost on line 180 and .c-btn.ghost:hover on line 181).
func (s *Shell) toastCloseColor(hovered bool) ui.Color {
	if hovered {
		return s.palette.Fg
	}
	return s.palette.Fg2
}

// drawToastPopup draws the absolute box that holds the toast stack at its place in the window.
func drawToastPopup(c *ui.Context, top, left, width, height float32) ui.Element {
	return ui.Box(c).Absolute().Top(top).Left(left).Size(width, height)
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

// toastMeasure measures the text of the toasts in the font of the theme at the line height of the workbench, in the locale and the
// direction of the window.
type toastMeasure struct {
	c    *ui.Context
	font ui.Font
}

// newToastMeasure returns the measure of the toasts of c at lineHeight.
func newToastMeasure(c *ui.Context, lineHeight float32) toastMeasure {
	theme := c.Theme()
	return toastMeasure{c: c, font: ui.Font{Family: theme.Font, Size: theme.FontSize, Lang: c.Locale(), LineHeight: lineHeight}}
}

// line is the width and the height of text on one line.
func (t toastMeasure) line(text string) (float32, float32) {
	return ui.ShapeText(text, t.font, 0).Size()
}

// lineAt is the width and the height of text on one line at the font size size.
func (t toastMeasure) lineAt(text string, size float32) (float32, float32) {
	font := t.font
	font.Size = size
	return ui.ShapeText(text, font, 0).Size()
}

// block is the height of text that wraps at width, keeping the words of Korean text whole.
func (t toastMeasure) block(text string, width float32) float32 {
	_, height := ui.ShapeRichTextWith([]ui.Span{{Text: text}}, t.font, ui.TextShape{Direction: t.c.Direction(), KeepAll: true, Width: width}).Size()
	return height
}

// toastCloseButton dresses the close control of a toast: width by height with padX at each side, its mark centred, the pointer cursor and
// its name Close.
func toastCloseButton(close ui.Element, width, height, padX float32) {
	close.Size(width, height).Shrink(0).PaddingX(padX).Center().Label("닫기").Tooltip("닫기").Cursor(ui.CursorPointer)
}

// toastStack lays out the toasts in popup as a column gap apart, which passes the pointer through outside the toasts: at the end of the
// window for the card and the deck forms, and at the center for the line form.
func toastStack(popup ui.Element, line bool, gap float32, children func()) {
	align := ui.End
	if line {
		align = ui.Center
	}
	popup.PassThrough().Column().AlignItems(align).Gap(gap).Children(children)
}

// generated:begin toastMark by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastMark draws the mark of the kind of a toast before its title: the icon of kind of the table of the spec, and returns it.
func (s *Shell) toastMark(c *ui.Context, kind string) ui.Element {
	icon := "notice-success"
	switch kind {
	case "info":
		icon = "notice-info"
	case "warning":
		icon = "notice-warning"
	case "error":
		icon = "notice-error"
	case "progress":
		icon = "notice-progress"
	}
	color := s.palette.Rail
	if kind == "success" {
		color = s.palette.Ok
	}
	if kind == "warning" {
		color = s.palette.Warn
	}
	if kind == "error" {
		color = s.palette.No
	}
	drawn := ui.Icon(c, s.declaredIcon(icon, "icon")).Size(s.metrics.noticeGlyph, s.metrics.noticeGlyph).Shrink(0).TextColor(color)
	if kind == "progress" && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		drawn.Rotate(drawn.Loop("toastMark", s.metrics.spinnerTurn, ui.Linear) * 360)
	}
	return drawn
}

// generated:end toastMark
