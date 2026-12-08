// The bar components of the mygo workbench (F1290): the status bar and its items. The draw functions of statusbar.go compose them, and
// each component draws its object with the builder chain of the draw function that it replaced, so the look does not change.
package workbench

import "github.com/egoist/mygo/ui"

// statusBar draws the status bar of a window as the declared element name, which is also its label: a row of width and height whose
// top line has the width topLine, and children draw its items.
func (s *Shell) statusBar(c *ui.Context, name string, width, height, topLine float32, children func()) {
	m := s.metrics
	ui.Row(s.binder.Name(c, name, "")).Size(width, height).Padding(0, m.statusbarPad, 0, m.statusbarPad).AlignItems(ui.Center).Gap(m.statusbarGap).
		Background(s.palette.Bg2).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Line).Role(ui.RoleGroup).Label(name).Children(children)
}

// generated:begin statusText by scripts/generate-components.mjs from docs/spec/components.json; edit the spec, not this block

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

// generated:begin statusButton by scripts/generate-components.mjs from docs/spec/components.json; edit the spec, not this block

// statusButton draws a button item of a status bar: its label in one line of the size statusbar-text, showing label in the color color. It
// presses the command command under the element name name.
func (s *Shell) statusButton(c *ui.Context, name, command, label string, color ui.Color) {
	button := s.binder.Press(c, name, command, "", nil).Role(ui.RoleButton).Label(label)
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
}

// generated:end statusButton

// statusSpacer draws the flexible space that moves the items after it to the right edge of a status bar.
func statusSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}
