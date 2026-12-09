package workbench

// The generic kinds of a spec surface (docs/spec/spec-renderer.md#generic-kinds): each draw method draws one kind from its
// component spec in docs/spec/components/generic.json.

import "github.com/egoist/mygo/ui"

// generated:begin genericText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericText draws one text run of a spec surface: its size, tone, weight and font from its props, ellipsis at its end, showing text in
// the color fg. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) genericText(c *ui.Context, name, text string, mono bool, textSize, tone, textWeight string) {
	color, weight, font, size := s.palette.Fg, s.weight("weight-regular"), s.options.Declared.ChromeValue("ui-font"), s.step("size-small")
	if textSize == "caption" {
		size = s.step("size-caption")
	}
	if textWeight == "strong" {
		weight = s.weight("weight-strong")
	}
	if mono {
		font = s.options.Declared.ChromeValue("ui-mono-font")
	}
	if tone == "muted" {
		color = s.palette.Fg3
	}
	if tone == "warn" {
		color = s.palette.Warn
	}
	if tone == "accent" {
		color = s.palette.Rail
	}
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(font).FontSize(size).FontWeight(weight).TextColor(color)
}

// generated:end genericText

// generated:begin genericRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericRow draws a horizontal stack of a spec surface: its children centered across it with a small gap: a row of no element name, and
// children draws its items.
func (s *Shell) genericRow(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-3")).Children(children)
}

// generated:end genericRow

// generated:begin genericColumn by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericColumn draws a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and
// filling the remaining height by its props: a row of no element name, and children draws its items.
func (s *Shell) genericColumn(c *ui.Context, children func(), fill bool, align, scroll string) {
	row := ui.Column(c).Gap(s.step("u-3"))
	if scroll == "y" {
		row = ui.Scroll(c).Column().Gap(s.step("u-3"))
	}
	if align == "start" {
		row.AlignItems(ui.Start)
	}
	if align == "center" {
		row.AlignItems(ui.Center)
	}
	if align == "end" {
		row.AlignItems(ui.End)
	}
	if fill {
		row.Grow(1).Shrink(1).MinWidth(0).MinHeight(0)
	}
	row.Children(children)
}

// generated:end genericColumn

// generated:begin genericButton by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericButton draws a push button of a spec surface: its label in an edged box, filled with the accent for the tone accent, showing label
// in the color fg. It presses the command command with params under the element name name.
func (s *Shell) genericButton(c *ui.Context, name, command, label string, params any, disabled bool, tone string) ui.Element {
	color, background, edge := s.palette.Fg, s.palette.Bg, s.palette.Edge
	if tone == "accent" {
		color, background, edge = s.palette.AccFg, s.palette.Rail, s.palette.Rail
	}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false).AlignItems(ui.Center).Padding(s.metrics.fieldPadY, s.step("u-6"), s.metrics.fieldPadY, s.step("u-6")).Radius(s.step("r-2"))
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	if disabled {
		button.Opacity(s.step("alpha-4")).Cursor(ui.CursorNotAllowed)
	}
	// The hover draws the border in rail.
	hovered := button.Hovered()
	if hovered {
		edge = s.palette.Rail
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Text(c, label).SingleLine().FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight)).TextColor(color)
	})
	return button
}

// generated:end genericButton
