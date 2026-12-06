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

// statusLine is the line of a status bar text: the line box of statusbar-text at the line height line-height, as the page lays out the
// line of a .statusbar item.
func (s *Shell) statusLine() float32 { return lineBox(s.metrics.statusbarText, s.metrics.lineHeight) }

// statusText draws one text item of a status bar in one line of the control text size and the color color. A nonempty name exposes the
// item as the element of that name, whose text the commands read.
func (s *Shell) statusText(c *ui.Context, name, text string, color ui.Color) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.settingsMono()).FontSize(s.metrics.statusbarText).FixedLineHeight(s.statusLine()).TextColor(color)
}

// statusButton draws a button item of a status bar that presses the command command under the name name, with the label label in the
// color color.
func (s *Shell) statusButton(c *ui.Context, name, command, label string, color ui.Color) {
	button := s.binder.Press(c, name, command, "", nil).Role(ui.RoleButton).Label(label)
	// The hover draws the label in the token fg and underlines it, as the design button of the bar does (docs/design/settings-projects-plugins.html, .sbar
	// button:hover).
	hovered := button.Hovered()
	if hovered {
		color = s.palette.Fg
	}
	button.Children(func() {
		text := ui.Text(c, label).SingleLine().Font(s.settingsMono()).FontSize(s.metrics.statusbarText).FixedLineHeight(s.statusLine()).TextColor(color)
		if hovered {
			text = text.Underline()
		}
	})
}

// statusSpacer draws the flexible space that moves the items after it to the right edge of a status bar.
func statusSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}
