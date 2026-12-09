package workbench

import (
	"github.com/egoist/mygo/ui"
)

// The components of the plain controls of the mygo workbench (F1290-12). Each component draws one visible object of a page with the
// builder chain, and a page calls it instead of setting the look itself.

// RadioChoice is one choice of a radio group: the value that tells it apart, its label and the name of its design icon, or "" for
// none (docs/spec/host-parity.md).
type RadioChoice struct {
	Value, Text, Icon string
	// Hint is the text that the option of a select shows at its end (F1987-6.27).
	Hint string
}

// partError reports the error text of a part through the error place of the workbench, which shows it and writes its record, once
// for each text: a part draws each frame, and fail asks for the next one (docs/spec/host-parity.md).
func (s *Shell) partError(text string) {
	if s.partErrors[text] {
		return
	}
	if s.partErrors == nil {
		s.partErrors = map[string]bool{}
	}
	s.partErrors[text] = true
	s.fail(fmt.Errorf("%s", text))
}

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
		Arrows: s.declaredIcon("control-select-arrows", "select")}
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

// generated:begin controlsOverlayToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsOverlayToggle draws the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown,
// showing label in the color fg. It presses the command command with params under the element name name.
func (s *Shell) controlsOverlayToggle(c *ui.Context, name, command, label, item string, params any, pressed bool) {
	background, edge := s.palette.Bg, s.palette.Edge
	if pressed {
		background, edge = s.mix(s.palette.Rail, "mix-3", s.palette.Bg), s.palette.Rail
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(controlsOverlayToggleTitle(label, pressed)).Cursor(ui.CursorPointer).Checked(pressed).AlignItems(ui.Center).Padding(0, s.step("u-4"), 0, s.step("u-4")).Radius(s.step("r-2"))
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Height(s.metrics.cardButton)
	// The hover draws the border in rail (packages/workbench/settings.css .set-overlay-toggle:hover (layers 21cd8797c6)).
	hovered := button.Hovered()
	if hovered {
		edge = s.palette.Rail
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Text(c, label).SingleLine().FontSize(s.textSmall()).TextColor(s.palette.Fg)
	})
}

// controlsOverlayToggleTitle is the title of the toggle of a tab overlay in a card head and in the head of a layer, pressed while its
// overlay is shown, its tooltip.
func controlsOverlayToggleTitle(label string, pressed bool) string {
	if pressed {
		return label + " 닫고 탭 보기"
	}
	return label + " 보기"
}

// generated:end controlsOverlayToggle

// generated:begin toastUndo by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// toastUndo draws the undo toast of the settings tab foot, a status of its text and its undo button as the element name of the role status,
// labelled by text: a row at least set-toast-h high that grows to hold its items, and items draws its items.
func (s *Shell) toastUndo(c *ui.Context, name, text string, items func()) {
	ui.Row(s.binder.Name(c, name, "")).MinHeight(s.metrics.setToastH).Padding(0, s.step("u-2"), 0, s.metrics.setToastPadL).AlignItems(ui.Center).Gap(s.step("u-4")).Background(s.palette.Bg4).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Role(ui.RoleStatus).Label(text).Children(items)
}

// generated:end toastUndo

// generated:begin toastUndoText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// toastUndoText draws the text of the undo toast, which wraps, showing text in the color fg. It is no element.
func (s *Shell) toastUndoText(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).FontSize(s.metrics.setTextHelp).TextColor(s.palette.Fg)
}

// generated:end toastUndoText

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

// generated:begin controlsSegmented by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSegmented draws the segments of a choice in one box of the field height: the box of the role radiogroup under the element name
// name and a radio under the element name choice per choice of options, the one of now checked; item tells the radios of one group apart,
// and press gives the params of the command of a radio with its value. The arrows, Home and End move the focus and choose (ui.RadioGroup).
// A now that is no value and an empty list are reported once, and the group is then disabled with no radio checked.
func (s *Shell) controlsSegmented(c *ui.Context, name, choice, label, item string, options []RadioChoice, now *string, disabled bool, command string, press func(value string) map[string]any) {
	known := false
	for _, option := range options {
		known = known || now != nil && option.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("controlsSegmented: the options are empty")
	} else if failed {
		s.partError("controlsSegmented: now " + *now + " is no value of the options")
	}
	off := disabled || failed
	group := ui.RadioGroup(s.binder.Name(c, name, item), func() {
		for _, option := range options {
			on := !failed && now != nil && option.Value == *now
			button := s.binder.Press(c, choice, command, item+":"+option.Value, press(option.Value)).Role(ui.RoleRadio).Checked(on).Label(option.Text).Cursor(ui.CursorPointer)
			if off {
				button.Disabled(true).DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber("set-input-disabled-opacity", "")))
			}
			color := s.palette.Fg2
			if on {
				color = s.palette.Fg
				ring := faded(s.palette.Rail, s.chromePercent("set-seg-on-mix"))
				button.Background(s.palette.AccSoft).DrawOver(func(painter *ui.Painter, box ui.Rect) {
					painter.Stroke(box, ring, s.metrics.setRIn, s.palette.BorderWidth)
				})
			}
			if !on && !off && button.Hovered() {
				color = s.palette.Fg
			}
			weight := s.weight("weight-regular")
			if on {
				weight = s.weight("weight-strong")
			}
			size := s.metrics.setTextSm
			button.Row().Padding(0, s.metrics.setSegBPad, 0, s.metrics.setSegBPad).Gap(s.metrics.setSegBGap).Radius(s.metrics.setRIn).AlignItems(ui.Center).FontSize(size).FontWeight(weight).Children(func() {
				if option.Icon != "" {
					ui.Icon(c, s.designIcon(option.Icon)).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(color)
				}
				text := ui.Text(c, option.Text).NoWrap().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(size).TextColor(color)
				if on {
					text.FontWeight(s.weight("weight-strong"))
				}
			})
		}
	}).Row().Shrink(0).Height(s.metrics.fieldH).Gap(s.metrics.setSegPad).Padding(s.metrics.setSegPad, s.metrics.setSegPad, s.metrics.setSegPad, s.metrics.setSegPad).AlignItems(ui.Stretch).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.metrics.setR).Background(s.palette.Bg)
	if label != "" {
		group.Label(label)
	}
}

// generated:end controlsSegmented
