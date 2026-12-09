package workbench

import "github.com/egoist/mygo/ui"

// The components of the toast stack (F1290-15): each one draws one object of a toast, and drawErrorToasts composes them. The
// metrics and colors of the shell are read here, so the composition passes only the values that differ per toast.

// The box, the line, the body and the action row of a toast are components of docs/spec/components/toast.json.

// generated:begin toastBox by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastBox draws the box of a toast in the card and the deck forms: its body, its close control and its bar: a row of no element name, and
// children draws its items. It returns the row, which its caller places.
func (s *Shell) toastBox(c *ui.Context, children func()) ui.Element {
	return ui.Row(c).Padding(s.metrics.toastPadTop, s.metrics.toastPadRight, s.metrics.toastPadBottom, s.metrics.toastPadX).AlignItems(ui.Start).Gap(s.metrics.toastGap).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.step("r-1")).Shadow(0, s.metrics.toastShadowY, s.metrics.toastShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("toast-shadow-opacity", "")))).Clip().Children(children)
}

// generated:end toastBox

// generated:begin toastLine by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastLine draws the line of a toast in the line form, in inverted colors: its head, its first action, its close control and its bar: a
// row of no element name, and children draws its items. It returns the row, which its caller places.
func (s *Shell) toastLine(c *ui.Context, children func()) ui.Element {
	return ui.Row(c).Height(s.metrics.toastLineH).Padding(0, s.metrics.toastPadRight, 0, s.metrics.toastPadX).AlignItems(ui.Center).Gap(s.metrics.toastGap).Background(s.palette.Fg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Fg).Radius(s.metrics.toastLineH).Shadow(0, s.metrics.toastShadowY, s.metrics.toastShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("toast-shadow-opacity", "")))).Clip().Children(children)
}

// generated:end toastLine

// generated:begin toastBody by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastBody draws the body of a toast, which grows: its head, its text and the row of its actions: a row of no element name, and children
// draws its items.
func (s *Shell) toastBody(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Shrink(1).MinWidth(0).Children(children)
}

// generated:end toastBody

// generated:begin toastActionRow by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastActionRow draws the row of the actions of a toast, below its text: a row of no element name, and children draws its items.
func (s *Shell) toastActionRow(c *ui.Context, children func()) {
	ui.Row(c).Padding(s.metrics.toastGap, 0, 0, 0).Gap(s.metrics.toastGap).Children(children)
}

// generated:end toastActionRow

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

// generated:begin toastHead by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastHead draws the head of a toast: the mark of its kind and its title, at the first line of the title: a row of no element name, and
// children draws its items.
func (s *Shell) toastHead(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Start).Gap(s.metrics.toastGap).Children(children)
}

// generated:end toastHead

// generated:begin toastMark by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastMark draws the mark of the kind of a toast before its title, drawing the declared icon icon in the tone of kind, which turns while
// turning is set and the motion is not reduced, and returns it.
func (s *Shell) toastMark(c *ui.Context, icon, kind string, turning bool) ui.Element {
	color := s.palette.Focus
	switch kind {
	case "success":
		color = s.palette.Ok
	case "warning":
		color = s.palette.Warn
	case "error":
		color = s.palette.No
	}
	size := s.metrics.noticeGlyph
	mark := ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).Shrink(0).TextColor(color)
	if turning && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		mark.Rotate(mark.Loop("toastMark-turn", s.metrics.spinnerTurn, ui.Linear) * 360)
	}
	return mark
}

// generated:end toastMark

// generated:begin toastTitle by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastTitle draws the title of a toast, which wraps, showing text in the color color. It is no element.
func (s *Shell) toastTitle(c *ui.Context, text string, color ui.Color) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).FontSize(s.textSmall()).FontWeight(s.weight("weight-strong")).TextColor(color)
}

// generated:end toastTitle

// generated:begin toastText by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastText draws the text of a toast, which wraps, showing text in the color fg2. It is no element.
func (s *Shell) toastText(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).FontSize(s.textSmall()).TextColor(s.palette.Fg2)
}

// generated:end toastText

// generated:begin toastAction by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastAction draws an action of a toast, whose press runs its command and closes the toast, showing text in the color focus. It presses
// the command command with params under the element name name.
func (s *Shell) toastAction(c *ui.Context, name, command, text, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textSmall()).FontWeight(s.weight("weight-strong"))
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().FontSize(s.textSmall()).FontWeight(s.weight("weight-strong")).TextColor(s.palette.Focus)
	})
}

// generated:end toastAction

// generated:begin toastClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastClose draws the close control of a toast, which runs core.notices.close: the declared icon icon at the named stroke design in the
// color fg2, and text is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) toastClose(c *ui.Context, name, command, text, icon, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.metrics.noticeRadiusSm)
	button.Size(s.metrics.noticeIconBox, s.metrics.noticeIconBox).Shrink(0).Center().Radius(s.metrics.noticeRadiusSm)
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html:181
	// .c-btn.ghost:hover).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.noticeGlyph
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).TextColor(color)
	})
}

// generated:end toastClose

// generated:begin toastLineClose by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastLineClose draws the close control of a toast in the line form, in the inverted foregrounds of the line, which runs
// core.notices.close: the declared icon icon at the named stroke design in the color fg2-inv, and text is its name and its tooltip. It
// presses the command command with params under the element name name.
func (s *Shell) toastLineClose(c *ui.Context, name, command, text, icon, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.metrics.noticeRadiusSm)
	button.Size(s.metrics.noticeIconBox, s.metrics.noticeIconBox).Shrink(0).Center().Radius(s.metrics.noticeRadiusSm)
	color := s.palette.Fg2Inv
	// The hover draws the icon in the token bg and the background in bg at inset-mix (docs/design/settings-projects-plugins.html:181
	// .c-btn.ghost:hover).
	if button.Hovered() {
		color = s.palette.Bg
		button.Background(faded(s.palette.Bg, s.chromePercent("inset-mix")))
	}
	button.Children(func() {
		size := s.metrics.noticeGlyph
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).TextColor(color)
	})
}

// generated:end toastLineClose

// generated:begin toastMore by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastMore draws the count of the toasts that the stack does not show, showing text in the color tone, in the tone of tone. It presses the
// command command with params under the element name name.
func (s *Shell) toastMore(c *ui.Context, name, command, text, tone string, params any) {
	fill, color := s.palette.Card, s.palette.Muted
	switch tone {
	case "error":
		fill, color = s.palette.No, s.palette.Bg
	}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption()).Radius(s.metrics.toastLineH)
	s.partFocus(button, button.FocusVisible(), s.metrics.toastLineH)
	button.Padding(0, s.metrics.toastMorePadX, 0, s.metrics.toastMorePadX).Background(fill)
	button.Children(func() {
		ui.Text(c, text).SingleLine().FontSize(s.textCaption()).TextColor(color)
	})
}

// generated:end toastMore

// generated:begin toastBar by scripts/generate-components.mjs from docs/spec/components/toast.json; edit the spec, not this block

// toastBar draws the bar of the remaining time of a toast that closes by itself, along its bottom edge, from the share left of its full
// width to none in time milliseconds, which stands while held is set, or no bar while left is nil or the motion is reduced; while it runs
// it asks for the next frame.
func (s *Shell) toastBar(c *ui.Context, left *float64, time float64, held bool, color ui.Color) {
	if left == nil || effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		return
	}
	share := float32(min(max(*left, 0), 1))
	ui.Box(c).Absolute().Left(0).Bottom(0).WidthPercent(share * 100).Height(s.metrics.toastBar).Background(color).Opacity(float32(s.options.Declared.ChromeNumber("toast-bar-opacity", "")))
	if !held && time > 0 {
		c.AnimationFrame()
	}
}

// generated:end toastBar

// drawToastScroll draws the scroll area of a toast stack that is taller than its popup.
func drawToastScroll(c *ui.Context, s *Shell, children func()) {
	ui.Scroll(c).Fill().Column().AlignItems(ui.End).Gap(s.metrics.toastGap).Children(children)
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

// lineAt is the width and the height of text on one line at the font size size.
func (t toastMeasure) lineAt(text string, size float32) (float32, float32) {
	font := t.font
	font.Size = size
	return ui.ShapeText(text, font, 0).Size()
}

// blockAt is the height of text that wraps anywhere at width at the font size size, as toastTitle and toastText of the spec wrap: a word
// breaks where the line ends, as the page breaks it by overflow-wrap anywhere, so the words of Korean text are not kept whole.
func (t toastMeasure) blockAt(text string, width, size float32) float32 {
	font := t.font
	font.Size = size
	_, height := ui.ShapeRichTextWith([]ui.Span{{Text: text}}, font, ui.TextShape{Direction: t.c.Direction(), Width: width}).Size()
	return height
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
