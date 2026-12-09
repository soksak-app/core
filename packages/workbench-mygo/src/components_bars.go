// The bar components of the mygo workbench (F1290): the status bar and its items. The draw functions of statusbar.go compose them, and
// each component draws its object with the builder chain of the draw function that it replaced, so the look does not change.
package workbench

import "github.com/egoist/mygo/ui"

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusBar draws the status bar of a window as the element name, which is also its label: a row of the size width by height whose top line
// has the width topLine, and children draws its items.
func (s *Shell) statusBar(c *ui.Context, name string, width, height, topLine float32, children func()) {
	ui.Row(s.binder.Name(c, name, "")).Size(width, height).Shrink(0).Padding(0, s.metrics.statusbarPad, 0, s.metrics.statusbarPad).AlignItems(ui.Center).Gap(s.metrics.statusbarGap).Background(s.palette.Bg2).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Line).Role(ui.RoleGroup).Label(name).Children(children)
}

// generated:end statusBar

// generated:begin statusText by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusText draws one text item of a status bar in one line of the size statusbar-text, showing text in the color color. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) statusText(c *ui.Context, name, text string, color ui.Color) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).TextColor(color)
}

// generated:end statusText

// generated:begin statusButton by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusButton draws a button item of a status bar: its label in one line of the size statusbar-text, showing label in the color color. It
// presses the command command with params under the element name name.
func (s *Shell) statusButton(c *ui.Context, name, command, label string, params any, color ui.Color) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontSize(s.metrics.statusbarText)
	s.partFocus(button, button.FocusVisible(), 0)
	// The hover draws the label in the token fg and underlines it (docs/design/settings-projects-plugins.html, .sbar button:hover).
	hovered := button.Hovered()
	if hovered {
		color = s.palette.Fg
	}
	button.Children(func() {
		text := ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.statusbarText).FixedLineHeight(lineBox(s.metrics.statusbarText, s.metrics.lineHeight)).TextColor(color)
		if hovered {
			text = text.Underline()
		}
	})
	return button
}

// generated:end statusButton

// generated:begin statusSpacer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusSpacer draws the flexible space that moves the items after it to the end of a status bar.
func statusSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}

// generated:end statusSpacer

// generated:begin statusDot by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block

// statusDot draws the round run-state dot of a member or a work item, in the tone of state, and returns it.
func (s *Shell) statusDot(c *ui.Context, state string) ui.Element {
	fill := s.palette.Edge
	switch state {
	case "work":
		fill = s.palette.Rail
	case "wait":
		fill = s.palette.Warn
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)
}

// generated:end statusDot
