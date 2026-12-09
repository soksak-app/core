package workbench

import (
	"fmt"

	"github.com/egoist/mygo/ui"
)

// The components of the plain controls of the mygo workbench (F1290-12). Each component draws one visible object of a page with the
// builder chain, and a page calls it instead of setting the look itself.

// field gives a text field the look of an input: it starts as wide as twenty figures, the size that an input takes by default,
// and the browser rings it while it has the focus.
func (p PlainControls) field(c *ui.Context, field ui.Element) ui.Element {
	focused, ring := field.Focused(), p.ringColor(c)
	return field.Basis(p.Figures*p.textWidth(c, "0")+2*(p.PadX+p.EdgeW)).Height(p.Height).Padding(p.PadY, p.PadX, p.PadY, p.PadX).
		Border(p.EdgeW, p.Edge).Radius(p.Radius).Background(p.Background).TextColor(p.Fg).PlaceholderColor(p.Placeholder).FontSize(p.Size).
		DrawOver(func(painter *ui.Painter, box ui.Rect) {
			if focused {
				p.ring(painter, box, p.Radius, ring)
			}
		})
}

// ring draws the ring of the browser around box, whose corners have radius.
func (p PlainControls) ring(painter *ui.Painter, box ui.Rect, radius float32, color ui.Color) {
	painter.Stroke(ui.Rect{X: box.X - p.RingW, Y: box.Y - p.RingW, W: box.W + 2*p.RingW, H: box.H + 2*p.RingW}, color, radius+p.RingW, p.RingW)
}

// PlainControls is the look of an input and a select of the page without a rule of their own: the controls of the color scheme of
// the page, as WebKit draws them. The declaration holds what a window of the page measures.
type PlainControls struct {
	Background, Edge, Fg, Placeholder, SelectFill, SelectFg, Muted ui.Color
	Font                                                           string
	Size, Figures                                                  float32
	EdgeW, PadX, PadY, Radius, Height                              float32
	SelectH, SelectPad, SelectRoom, SelectRadius, Halo             float32
	ArrowsW, ArrowsH, ArrowsEnd                                    float32
	PanelGap, PanelRadius, PanelEdgeW                              float32
	PanelFill, PanelEdge                                           ui.Color
	Arrows                                                         *ui.SVG
	// RingW is the width of the ring of the browser around a focused control. Its color is that of the system (ringColor), and
	// Focus takes its place on a desktop without one.
	RingW float32
	Focus ui.Color
}

// plainControls reads the look from the declaration.
func (s *Shell) plainControls() PlainControls {
	declared := s.options.Declared
	metric := func(name string) float32 {
		return float32(declared.PlainNumber(name, "px"))
	}
	chrome := func(name string) float32 {
		return float32(declared.ChromeNumber(name, "px"))
	}
	color := func(name string) ui.Color { return ui.Hex(declared.PlainControl(name)) }
	figures := declared.PlainNumber("text-w", "ch")
	size := float32(s.settings.Value("size").(float64))
	stroke := `fill="none" stroke="currentColor" stroke-width="%s" stroke-linecap="round" stroke-linejoin="round"`
	return PlainControls{Background: color("bg"), Edge: color("edge"), Fg: color("fg"),
		Placeholder: color("placeholder"), SelectFill: color("select-bg"), SelectFg: color("select-fg"), Muted: s.palette.Muted,
		Font: s.fontFamily(), Size: size, Figures: float32(figures),
		EdgeW: metric("edge-w"), PadX: metric("pad-x"), PadY: metric("pad-y"), Radius: metric("r"),
		// Height is the input height of the declaration: an input and a select are 28 points high (docs/spec/settings.md#controls).
		Height:  chrome("field-h"),
		SelectH: metric("select-h"), SelectPad: metric("select-pad"), SelectRoom: metric("select-room"),
		SelectRadius: metric("select-r"), Halo: metric("select-halo"), ArrowsW: metric("select-arrows-w"), ArrowsH: metric("select-arrows-h"), ArrowsEnd: metric("select-arrows-end"),
		PanelGap: chrome("u-2"), PanelRadius: s.radiusSmall(), PanelEdgeW: s.palette.BorderWidth,
		RingW: metric("ring-w"), Focus: s.palette.Focus,
		PanelFill: s.palette.Card, PanelEdge: s.palette.Edge,
		Arrows: s.declaredIcon("0 0 7.5 10", fmt.Sprintf(stroke, "1.1"), declared.Icons["control-select-arrows"])}
}

// ringColor is the focus color of the system in the appearance of the page, which follows the accent color.
func (p PlainControls) ringColor(c *ui.Context) ui.Color {
	if ring := c.Preferences().DarkFocusRing; ring.A != 0 {
		return ring
	}
	return p.Focus
}

// textWidth is the width of text in the font of the controls.
func (p PlainControls) textWidth(c *ui.Context, text string) float32 {
	return textWidth(c, text, p.Size, p.Font)
}

// generated:begin controlsLink by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsLink draws the link of a web address, showing text in the color rail. It opens url with core.url.open under the element name
// name.
func (s *Shell) controlsLink(c *ui.Context, name, text, url string) {
	link := s.binder.Press(c, name, "core.url.open", "", map[string]any{"url": url}).Role(ui.RoleLink).Label(text).Tooltip(url).Cursor(ui.CursorPointer)
	s.partFocus(link, link.FocusVisible(), 0)
	link.Children(func() {
		ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).Underline().TextColor(s.palette.Rail)
	})
}

// generated:end controlsLink

// generated:begin controlsValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsValue draws a read-only value of a row, showing text in the color fg. It is the element name.
func (s *Shell) controlsValue(c *ui.Context, name, text string, mono bool) {
	font, size := s.options.Declared.ChromeValue("ui-font"), s.metrics.setText
	if mono {
		font, size = s.options.Declared.ChromeValue("ui-mono-font"), s.metrics.setTextSm
	}
	ui.Text(s.binder.Name(c, name, ""), text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(font).FontSize(size).TextColor(s.palette.Fg).Tooltip(text)
}

// generated:end controlsValue
