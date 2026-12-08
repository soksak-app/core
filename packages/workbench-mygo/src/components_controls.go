package workbench

import (
	"github.com/egoist/mygo/ui"
)

// The components of the controls of the mygo workbench (F1290-12). Each component draws one visible object of a page with the builder
// chain, and a page calls it instead of setting the look itself.

// FormControls is the look of the Text and Select parts of the settings (.set-input, .set-select, .set-pop and .set-opt of
// packages/workbench/settings.css, docs/spec/settings.md#controls), which a view other than the settings draws with Field and Select.
type FormControls struct {
	// Background and Edge are the fill and the border, HoverEdge the border under the pointer (fg mixed into edge at
	// set-hover-edge-mix), Rail the border of a focused or open part and AccSoft the ring around it and the highlighted option.
	Background, Edge, HoverEdge, Rail, AccSoft, Fg, Muted, Card, Highlight ui.Color
	Font                                                                   string
	Text, TextXs                                                           float32
	EdgeW, Height, PadX, PadEnd, Gap, Radius, Ring                         float32
	MenuIcon, PopPad, PopRadius, OptPadStart, OptRadius                    float32
	Chevron, Check                                                         *ui.SVG
}

// edge is the border of a part: the rail while it has the focus or is open, the hover edge under the pointer and the edge else.
func (f FormControls) edge(lit, hovered bool) ui.Color {
	if lit {
		return f.Rail
	}
	if hovered {
		return f.HoverEdge
	}
	return f.Edge
}

// ring draws the ring of a focused or open part around box, the box-shadow of .set-input:focus.
func (f FormControls) ring(painter *ui.Painter, box ui.Rect) {
	w := f.Ring
	painter.Stroke(ui.Rect{X: box.X - w, Y: box.Y - w, W: box.W + 2*w, H: box.H + 2*w}, f.AccSoft, f.Radius+w, w)
}

// Field gives a text field the look of .set-input: field-h high on the background inside the edge, set-input-pad at both sides and the
// text at set-text; the focus draws the rail border and the ring.
func (f FormControls) Field(field ui.Element) ui.Element {
	focused := field.Focused()
	return field.FocusRing(false).Height(f.Height).Padding(0, f.PadX).Radius(f.Radius).Border(f.EdgeW, f.edge(focused, field.Hovered())).
		Background(f.Background).TextColor(f.Fg).PlaceholderColor(f.Muted).Font(f.Font).FontSize(f.Text).
		DrawOver(func(painter *ui.Painter, box ui.Rect) {
			if focused {
				f.ring(painter, box)
			}
		})
}

// Select draws the Select of the settings with the options options as their own labels and reports that the value changed: the value
// and the chevron in the box, which is as wide as its widest option, and the list of the options under it with the check on the chosen
// one (.set-select, .set-pop and .set-opt).
func (f FormControls) Select(c *ui.Context, binder *Binder, name, label string, value *string, options []string) bool {
	var longest float32
	for _, option := range options {
		longest = max(longest, textWidth(c, option, f.Text, f.Font))
	}
	selector := ui.SelectBase(c, value)
	binder.Bound(selector.Trigger, name)
	open := selector.Trigger.Focused()
	selector.Trigger.ShowChildren().FocusRing(false).Row().AlignItems(ui.Center).Gap(f.Gap).Shrink(0).
		Width(f.PadX+longest+f.Gap+f.MenuIcon+f.PadEnd+2*f.EdgeW).Height(f.Height).Padding(0, f.PadEnd, 0, f.PadX).Radius(f.Radius).
		Border(f.EdgeW, f.edge(open, selector.Trigger.Hovered())).Background(f.Background).Label(label).
		DrawOver(func(painter *ui.Painter, box ui.Rect) {
			if open {
				f.ring(painter, box)
			}
		}).Children(func() {
		ui.Text(c, *value).Font(f.Font).FontSize(f.Text).TextColor(f.Fg).NoWrap().Grow(1).Shrink(1).MinWidth(0)
		if f.Chevron != nil {
			ui.Icon(c, f.Chevron).Size(f.MenuIcon, f.MenuIcon).Shrink(0).TextColor(f.Muted)
		}
	})
	selector.Popup(func(panel ui.Element) {
		panel.Padding(f.PopPad).Background(f.Card).Border(f.EdgeW, f.Edge).Radius(f.PopRadius).Column()
		for _, option := range options {
			item := selector.Item(option).Height(f.Height).Padding(0, f.PadX, 0, f.OptPadStart).Gap(f.Gap).Radius(f.OptRadius).AlignItems(ui.Center)
			if item.Highlighted() {
				item.Background(f.Highlight)
			}
			item.Children(func() {
				ui.Box(c).Size(f.MenuIcon, f.MenuIcon).Shrink(0).Children(func() {
					if option == *value && f.Check != nil {
						ui.Icon(c, f.Check).Size(f.MenuIcon, f.MenuIcon).TextColor(f.Rail)
					}
				})
				ui.Text(c, option).Font(f.Font).FontSize(f.Text).TextColor(f.Fg).NoWrap()
			})
		}
	})
	return selector.Trigger.Changed()
}

// formControls reads the look of the Text and Select parts from the theme and the chrome metrics of the declaration.
func (s *Shell) formControls() FormControls {
	declared := s.options.Declared
	metric := func(name string) float32 { return float32(declared.ChromeNumber(name, "px")) }
	return FormControls{Background: s.palette.Bg, Edge: s.palette.Edge, HoverEdge: mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix")),
		Rail: s.palette.Rail, AccSoft: s.palette.AccSoft, Fg: s.palette.Fg, Muted: s.palette.Muted, Card: s.palette.Card, Highlight: s.palette.AccSoft,
		Font: s.settingsFont(), Text: s.settingsText("set-text"), TextXs: s.settingsText("set-text-xs"),
		EdgeW: s.palette.BorderWidth, Height: metric("field-h"), PadX: metric("set-input-pad"), PadEnd: metric("space-2"), Gap: metric("space-2"),
		Radius: metric("set-r"), Ring: metric("set-focus-ring"), MenuIcon: metric("set-menu-icon"), PopPad: metric("space-1"),
		PopRadius: metric("set-pop-r"), OptPadStart: metric("set-opt-pad-start"), OptRadius: metric("set-r-chip"),
		Chevron: s.designIcon("settings-down"), Check: s.designIcon("settings-check")}
}

// systemRing is the focus color of the system in the appearance of the page, which follows the accent color: the browser rings a range
// input, which has no ring of its own, in it. The focus token takes its place on a desktop without one.
func (s *Shell) systemRing(c *ui.Context) ui.Color {
	if ring := c.Preferences().DarkFocusRing; ring.A != 0 {
		return ring
	}
	return s.palette.Focus
}
