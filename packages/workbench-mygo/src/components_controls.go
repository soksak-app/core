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
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(controlsOverlayToggleTitle(label, pressed)).Cursor(ui.CursorPointer).Checked(pressed).AlignItems(ui.Center).Padding(0, s.step("u-4"), 0, s.step("u-4")).Radius(s.step("r-2"))
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Height(s.metrics.cardButton)
	// The hover draws the border in rail (packages/workbench/settings.css .set-overlay-toggle:hover (layers 21cd8797c6)).
	hovered := button.Hovered()
	if hovered {
		edge = s.palette.Rail
	}
	if pressed {
		background, edge = s.mix(s.palette.Rail, "mix-3", s.palette.Bg), s.palette.Rail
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
			size := s.metrics.setTextSm
			button.Row().Padding(0, s.metrics.setSegBPad, 0, s.metrics.setSegBPad).Gap(s.metrics.setSegBGap).Radius(s.metrics.setRIn).AlignItems(ui.Center).FontSize(size).Children(func() {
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

// generated:begin controlsSelect by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSelect draws the select of a choice: the chosen choice and a chevron in one box of the field height, and the list of the choices
// under it: the box of the role combobox under the element name name that shows the chosen choice of options and its list of an option per
// choice (ui.SelectBase), option naming no option, as Item builds its row in the context of the select; item tells the selects of one name
// apart, and press gives the params of the command of a choice of a new value. A now that is no value and an empty list are reported once,
// and the box is then disabled and shows no text. It returns the box, which the caller sizes.
func (s *Shell) controlsSelect(c *ui.Context, name, option, current, label, item string, options []RadioChoice, now *string, disabled bool, command string, press func(value string) map[string]any) ui.Element {
	known := false
	for _, choice := range options {
		known = known || now != nil && choice.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("controlsSelect: the options are empty")
	} else if failed {
		s.partError("controlsSelect: now " + *now + " is no value of the options")
	}
	off := disabled || failed
	// An absent now shows the text of the first choice and checks no option.
	value, shown := "", ""
	if known {
		value = *now
	}
	for at, choice := range options {
		if !failed && (known && choice.Value == value || !known && at == 0) {
			shown = choice.Text
		}
	}
	run := s.binder.Control(c, name, command, item)
	selector := ui.SelectBase(c, &value)
	trigger := s.binder.Bound(selector.Trigger, name).Role(ui.RoleComboBox).Cursor(ui.CursorPointer)
	if label != "" {
		trigger.Label(label)
	}
	trigger.ShowChildren()
	open := selector.Open()
	// Tab closes the list as the focus leaves the box.
	focused := ui.Local(trigger, "focused", func() bool { return false })
	if open && *focused && !trigger.Focused() {
		selector.SetOpen(false)
		open = false
	}
	*focused = trigger.Focused()
	// Down and Up move the highlight round at the ends while the list is open; ui.SelectBase stops at the ends.
	at := ui.Local(trigger, "at", func() int { return 0 })
	if open && len(options) > 0 {
		if trigger.Shortcut(0, ui.KeyDown) {
			selector.Highlight(options[(*at+1)%len(options)].Value)
		} else if trigger.Shortcut(0, ui.KeyUp) {
			selector.Highlight(options[(*at+len(options)-1)%len(options)].Value)
		}
	}
	edge := s.palette.Edge
	if open {
		edge = s.palette.Rail
	}
	if !open && !off && trigger.Hovered() {
		edge = mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix"))
	}
	trigger.Row().Height(s.metrics.fieldH).Padding(0, s.step("u-4"), 0, s.metrics.setInputPad).Gap(s.step("u-4")).Radius(s.metrics.setR).Border(s.palette.BorderWidth, edge).Background(s.palette.Bg).AlignItems(ui.Center)
	s.selectFocus(trigger, open, trigger.FocusVisible(), s.metrics.setR, s.palette.AccSoft, s.metrics.setFocusRing)
	if off {
		trigger.Disabled(true).DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber("set-input-disabled-opacity", ""))).Cursor(ui.CursorNotAllowed)
	}
	trigger.Children(func() {
		ui.Text(s.binder.Name(c, current, item), shown).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).TextColor(s.palette.Fg).Grow(1)
		ui.Icon(c, s.declaredIcon("settings-down", "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(s.palette.Muted)
	})
	selector.Popup(func(panel ui.Element) {
		panel.Padding(s.step("u-2"), s.step("u-2"), s.step("u-2"), s.step("u-2")).Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.metrics.setPopR).Shadow(0, s.metrics.setPopShadowY, s.metrics.setPopShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-pop-shadow-opacity", "")))).AttachEdgeMargin(s.metrics.setPopEdge).Margin(s.metrics.setPopGap, 0, 0, 0)
		// The options past the most height of the list scroll.
		ui.Scroll(c).FillWidth().MaxHeight(s.metrics.setPopMaxH - s.step("u-2") - s.step("u-2") - 2*s.palette.BorderWidth).Children(func() {
			for index, choice := range options {
				row := selector.Item(choice.Value).Height(s.metrics.fieldH).Padding(0, s.metrics.setInputPad, 0, s.metrics.setOptPadStart).Gap(s.metrics.setBtnGap).Radius(s.metrics.setRChip).AlignItems(ui.Center).Cursor(ui.CursorPointer)
				if row.Highlighted() {
					*at = index
					row.Background(s.palette.AccSoft)
				}
				on := known && choice.Value == *now
				row.Children(func() {
					mark := ui.Box(c).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0)
					if on {
						mark.Children(func() {
							ui.Icon(c, s.declaredIcon("settings-check", "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(s.palette.Rail)
						})
					}
					ui.Text(c, choice.Text).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).TextColor(s.palette.Fg)
					if choice.Hint != "" {
						ui.Spacer(c).Grow(1)
						ui.Text(c, choice.Hint).Margin(0, 0, 0, s.metrics.setOptHintGap).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).TextColor(s.palette.Muted)
					}
				})
			}
		})
	})
	if trigger.Changed() && !off {
		run(press(value))
	}
	return trigger
}

// generated:end controlsSelect

// generated:begin controlsTextInput by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsTextInput draws the field of a text in one line or several lines, a text input of now in the color fg. It is the element name;
// the caller keeps now and reads the field that it returns.
func (s *Shell) controlsTextInput(c *ui.Context, name string, now *string, placeholder, label string, secret, mono bool, invalidOf func(string) bool, disabled bool, rows, maxLength int) ui.Element {
	base := ui.TextInputBase
	if rows >= 2 {
		base = ui.TextAreaBase
	}
	field := s.binder.Bound(base(c, now), name)
	if secret {
		field.Password()
	}
	if maxLength > 0 {
		field.MaxLength(maxLength)
	}
	if label != "" {
		field.Label(label)
	}
	invalid := invalidOf != nil && invalidOf(*now)
	edge, opacity := s.palette.Edge, float32(1)
	ring := s.palette.AccSoft
	font, size := s.options.Declared.ChromeValue("ui-font"), s.metrics.setText
	// The hover draws the border in fg mixed with edge at set-hover-edge-mix (docs/design/settings-projects-plugins.html:194 .c-input:hover)
	// while no focus, no modifier and no state of a flag holds.
	if field.Hovered() && !field.Focused() && !invalid && !disabled {
		edge = mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix"))
	}
	if field.Focused() {
		edge = s.palette.Rail
	}
	if mono {
		font, size = s.options.Declared.ChromeValue("ui-mono-font"), s.metrics.setTextSm
	}
	if invalid {
		edge, ring = s.palette.No, faded(s.palette.No, s.chromePercent("set-err-ring-mix"))
	}
	if disabled {
		opacity = s.step("alpha-5")
	}
	field.Height(s.metrics.fieldH).Padding(0, s.metrics.setInputPad, 0, s.metrics.setInputPad).FillWidth().Font(font).FontSize(size).TextColor(s.palette.Fg).PlaceholderColor(s.palette.Muted).Background(s.palette.Bg).Border(s.palette.BorderWidth, edge).Radius(s.metrics.setR).Opacity(opacity).Placeholder(placeholder).Disabled(disabled).DimDisabled(false)
	if disabled {
		field.Cursor(ui.CursorNotAllowed)
	}
	s.edgeFocus(field, field.Focused(), s.metrics.setR, ring)
	return field
}

// generated:end controlsTextInput

// generated:begin controlsNumber by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsNumber draws the box of a number stepper: − [number unit] + in one field-high frame as the element name, labelled by label: a row
// of the size width by height whose top line has the width bw, and children draws its items.
func (s *Shell) controlsNumber(c *ui.Context, name, item string, children func(), label string, disabled bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Shrink(0).Height(s.metrics.fieldH).Clip().AlignItems(ui.Stretch).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Role(ui.RoleGroup).Label(label)
	if row.FocusWithin() {
		row.BorderColor(s.palette.Rail)
	}
	s.edgeFocus(row, row.FocusWithin(), s.metrics.setR, s.palette.AccSoft)
	if disabled {
		row.Opacity(s.step("alpha-5"))
	}
	row.Children(children)
}

// generated:end controlsNumber

// generated:begin controlsStepButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsStepButton draws the − or + button of a number stepper, disabled at its bound, showing label in the color fg2. It presses the
// command command with params under the element name name.
func (s *Shell) controlsStepButton(c *ui.Context, name, command, label, item string, params any, disabled bool) {
	color, background := s.palette.Fg2, ui.Color{}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Width(s.step("w-step")).AlignItems(ui.Center).Justify(ui.Center).FontSize(s.metrics.setStepText).Disabled(disabled).DimDisabled(false)
	s.partFocus(button, button.FocusVisible(), 0)
	if disabled {
		button.Opacity(s.step("alpha-7")).Cursor(ui.CursorNotAllowed)
	}
	// The hover draws the label in the token fg and the background in bg4 (docs/design/settings-projects-plugins.html:228
	// .c-step:hover:not(:disabled)).
	hovered := button.Hovered()
	if hovered {
		color, background = s.palette.Fg, s.palette.Bg4
	}
	button.Background(background)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setStepText).TextColor(color)
	})
}

// generated:end controlsStepButton

// generated:begin controlsStepRule by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsStepRule draws the rule line before the number of a stepper: a row of no element name, and children draws its items.
func (s *Shell) controlsStepRule(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).BorderWidth(0, 0, 0, s.palette.BorderWidth).BorderColor(s.palette.Rule).Children(children)
}

// generated:end controlsStepRule

// generated:begin controlsStepValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsStepValue draws the number of a stepper, bare in its box, at the end of its line, a text input of value in the color fg. It is
// the element name; the caller keeps value and reads the field that it returns. It is a spin button, and the step that it returns is 1 for
// the key Up, -1 for Down and 0 for none, which the caller runs.
func (s *Shell) controlsStepValue(c *ui.Context, name string, value *string, label string, disabled bool) (ui.Element, int) {
	field := s.binder.Bound(ui.TextInputBase(c, value), name)
	field.Role(ui.RoleStepper)
	if label != "" {
		field.Label(label)
	}
	field.Padding(0, s.step("u-1"), 0, s.step("u-1")).Width(s.step("w-step-number")).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextSm).TextColor(s.palette.Fg).TextAlign(ui.End).FocusRing(false).Disabled(disabled).DimDisabled(false)
	if disabled {
		field.Cursor(ui.CursorNotAllowed)
	}
	step := 0
	if field.Shortcut(0, ui.KeyUp) {
		step = 1
	}
	if field.Shortcut(0, ui.KeyDown) {
		step = -1
	}
	return field, step
}

// generated:end controlsStepValue

// generated:begin controlsStepUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsStepUnit draws the unit of a stepper with the rule line after it: a row of no element name, and children draws its items.
func (s *Shell) controlsStepUnit(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Center).BorderWidth(0, s.palette.BorderWidth, 0, 0).BorderColor(s.palette.Rule).Children(children)
}

// generated:end controlsStepUnit

// generated:begin controlsStepUnitText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsStepUnitText draws the text of the unit of a stepper, showing text in the color muted. It is no element.
func (s *Shell) controlsStepUnitText(c *ui.Context, text string) {
	ui.Text(c, text).Padding(0, s.step("u-4"), 0, s.metrics.setUnitInPadStart).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextXs).TextColor(s.palette.Muted)
}

// generated:end controlsStepUnitText

// generated:begin controlsSliderValueBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSliderValueBox draws the box of the value of a slider: the number and its unit in one field-high frame of the design width as the
// element name, labelled by label: a row of the size width by height whose top line has the width bw, and children draws its items.
func (s *Shell) controlsSliderValueBox(c *ui.Context, name, item string, children func(), label string, disabled bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Shrink(0).Height(s.metrics.fieldH).Padding(0, s.step("u-4"), 0, 0).Width(s.step("w-number-box")).AlignItems(ui.Center).Gap(s.step("u-1")).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Role(ui.RoleGroup).Label(label)
	if row.Hovered() && !disabled {
		row.BorderColor(mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix")))
	}
	if row.FocusWithin() {
		row.BorderColor(s.palette.Rail)
	}
	s.edgeFocus(row, row.FocusWithin(), s.metrics.setR, s.palette.AccSoft)
	if disabled {
		row.Opacity(s.step("alpha-5"))
	}
	row.Children(children)
}

// generated:end controlsSliderValueBox

// generated:begin controlsSliderValue by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSliderValue draws the number of a slider, bare in its box, at the end of its line, a text input of value in the color fg. It is
// the element name; the caller keeps value and reads the field that it returns. It is a spin button, and the step that it returns is 1 for
// the key Up, -1 for Down and 0 for none, which the caller runs.
func (s *Shell) controlsSliderValue(c *ui.Context, name string, value *string, label string, disabled bool) (ui.Element, int) {
	field := s.binder.Bound(ui.TextInputBase(c, value), name)
	field.Role(ui.RoleStepper)
	if label != "" {
		field.Label(label)
	}
	field.Padding(0, s.step("u-1"), 0, s.step("u-3")).FillWidth().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextSm).TextColor(s.palette.Fg).TextAlign(ui.End).FocusRing(false).Disabled(disabled).DimDisabled(false)
	if disabled {
		field.Cursor(ui.CursorNotAllowed)
	}
	step := 0
	if field.Shortcut(0, ui.KeyUp) {
		step = 1
	}
	if field.Shortcut(0, ui.KeyDown) {
		step = -1
	}
	return field, step
}

// generated:end controlsSliderValue

// generated:begin controlsSliderUnit by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSliderUnit draws the unit of a slider after its number, showing text in the color muted. It is no element.
func (s *Shell) controlsSliderUnit(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextXs).TextColor(s.palette.Muted)
}

// generated:end controlsSliderUnit

// generated:begin controlsSearchBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchBox draws the box of a search field: the search icon, the field and the key hint in one field-high frame as the element
// name, labelled by label: a row of the size width by height whose top line has the width bw, and children draws its items.
func (s *Shell) controlsSearchBox(c *ui.Context, name, item string, children func(), label string) {
	row := ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.fieldH).Padding(0, s.step("u-3"), 0, s.step("u-4")).FillWidth().AlignItems(ui.Center).Gap(s.step("u-3")).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Role(ui.RoleGroup).Label(label)
	if row.Hovered() {
		row.BorderColor(mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix")))
	}
	if row.FocusWithin() {
		row.BorderColor(s.palette.Rail)
	}
	s.edgeFocus(row, row.FocusWithin(), s.metrics.setR, s.palette.AccSoft).Children(children)
}

// generated:end controlsSearchBox

// generated:begin controlsSearchIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchIcon draws the search icon at the start of a search box, and returns it.
func (s *Shell) controlsSearchIcon(c *ui.Context) ui.Element {
	return ui.Icon(c, s.declaredIcon("search", "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(s.palette.Muted)
}

// generated:end controlsSearchIcon

// generated:begin controlsSearchField by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchField draws the text of a search, bare in its box between the icon and the key hint, a text input of now in the color fg.
// It is the element name; the caller keeps now and reads the field that it returns.
func (s *Shell) controlsSearchField(c *ui.Context, name string, now *string, placeholder, label string) ui.Element {
	field := s.binder.Bound(ui.TextInputBase(c, now), name)
	if label != "" {
		field.Label(label)
	}
	field.FillWidth().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).TextColor(s.palette.Fg).PlaceholderColor(s.palette.Muted).Placeholder(placeholder).FocusRing(false)
	return field
}

// generated:end controlsSearchField

// generated:begin controlsSearchKey by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchKey draws the key hint at the end of a search box: the key text in an edged box: a row of no element name, and children
// draws its items.
func (s *Shell) controlsSearchKey(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Height(s.metrics.setKbdH).Padding(0, s.step("u-2"), 0, s.step("u-2")).AlignItems(ui.Center).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setRIn).Children(children)
}

// generated:end controlsSearchKey

// generated:begin controlsSearchKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchKeyText draws the key text of the hint of a search box, showing text in the color muted. It is no element.
func (s *Shell) controlsSearchKeyText(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextKbd).TextColor(s.palette.Muted)
}

// generated:end controlsSearchKeyText

// generated:begin controlsButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsButton draws the button of the component set: a label with an optional icon before it, the variants secondary, primary, ghost and
// danger, the sizes md and sm, an icon-only square and disabled, showing label in the color fg. It presses the command command with params
// under the element name name.
func (s *Shell) controlsButton(c *ui.Context, name, command, label, item, icon string, params any, iconOnly, disabled, selected bool, variant, size string) {
	color, background, edge, size, pad := s.palette.Fg, s.palette.Card, s.palette.Edge, s.metrics.setText, [4]float32{0, s.metrics.setBtnPad, 0, s.metrics.setBtnPad}
	if variant == "primary" {
		color, background, edge = s.palette.AccFg, s.palette.Rail, s.palette.Rail
	}
	if variant == "ghost" {
		color, background, edge = s.palette.Fg2, ui.Transparent, ui.Transparent
	}
	if variant == "danger" {
		color, edge = s.palette.No, mixed(s.palette.No, s.palette.Edge, s.chromePercent("set-danger-edge-mix"))
	}
	if size == "sm" {
		size, pad = s.metrics.setTextSm, [4]float32{0, s.metrics.setBtnSmPad, 0, s.metrics.setBtnSmPad}
	}
	if iconOnly {
		pad = [4]float32{0, 0, 0, 0}
	}
	if selected {
		background = s.alpha(s.palette.Fg, "alpha-2")
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false).AlignItems(ui.Center).Justify(ui.Center).AlignItems(ui.Center).Gap(s.step("u-3")).Padding(0, s.metrics.setBtnPad, 0, s.metrics.setBtnPad).Radius(s.metrics.setR)
	s.partFocus(button, button.FocusVisible(), s.metrics.setR)
	button.Height(s.metrics.fieldH)
	if disabled {
		button.Opacity(s.metrics.setDisabledOpacity).Cursor(ui.CursorDefault)
	}
	if size == "sm" {
		button.Height(s.metrics.buttonSmH)
	}
	if iconOnly {
		button.AspectRatio(1)
	}
	// The hover draws the background in bg4 (docs/design/settings-projects-plugins.html:176 .c-btn:hover:not(:disabled)).
	hovered := button.Hovered()
	if hovered {
		background = s.palette.Bg4
		if variant == "primary" {
			background = s.palette.Rail
		}
		if variant == "ghost" {
			color, background = s.palette.Fg, s.palette.Bg4
		}
		if variant == "danger" {
			background = faded(s.palette.No, s.chromePercent("set-danger-hover-mix"))
		}
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		if icon != "" {
			ui.Icon(c, s.declaredIcon(icon, "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(color)
		}
		if !iconOnly {
			ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(size).FontWeight(int(s.options.Declared.ChromeNumber("set-btn-weight", ""))).TextColor(color)
		}
	})
}

// generated:end controlsButton
