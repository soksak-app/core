package workbench

import (
	"fmt"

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
	// Count is the number that radios with a count show after the text, and Disabled disables the choice on its own (F1987-17.01).
	Count    int
	Disabled bool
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

// PlainControls is the look of an input of the page without a rule of its own: the control of the color scheme of the page, as WebKit
// draws it. The declaration holds what a window of the page measures.
type PlainControls struct {
	Background, Edge, Fg, Placeholder ui.Color
	Font                              string
	Size, Figures                     float32
	EdgeW, PadX, PadY, Radius, Height float32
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
	return PlainControls{Background: color("bg"), Edge: color("edge"), Fg: color("fg"), Placeholder: color("placeholder"),
		Font: s.fontFamily(), Size: size, Figures: float32(figures),
		EdgeW: metric("edge-w"), PadX: metric("pad-x"), PadY: metric("pad-y"), Radius: metric("r"),
		// Height is the input height of the declaration: an input is 28 points high (docs/spec/settings.md#controls).
		Height: chrome("field-h"),
		RingW:  metric("ring-w"), Focus: s.palette.Focus}
}

// ringColor is the focus color of the system in the appearance of the page, which follows the accent color.
func (p PlainControls) ringColor(c *ui.Context) ui.Color {
	if ring := c.Preferences().DarkFocusRing; ring.A != 0 {
		return ring
	}
	return p.Focus
}

// generated:begin controlsLink by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsLink draws the link of a web address, showing text in the color rail. It opens url with core.url.open under the element name
// name.
func (s *Shell) controlsLink(c *ui.Context, name, text, url string) {
	link := s.binder.Press(c, name, "core.url.open", "", map[string]any{"url": url}).Role(ui.RoleLink).Label(text).Tooltip(url).Cursor(ui.CursorPointer)
	s.partFocus(link, link.FocusVisible(), 0)
	link.Children(func() {
		ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Underline().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Rail)
	})
}

// generated:end controlsLink

// generated:begin controlsOverlayToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsOverlayToggle draws the toggle of a tab overlay in a card head and in the head of a layer, pressed while its overlay is shown,
// showing label in the color fg. It presses the command command with params under the element name name.
func (s *Shell) controlsOverlayToggle(c *ui.Context, name, command, label, item string, params any, pressed bool) ui.Element {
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
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
	})
	return button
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
	ui.Text(s.binder.Name(c, name, ""), text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(font).FontSize(size).FixedLineHeight(lineBox(size, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(size * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg).Tooltip(text)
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
			// A choice of its own field Disabled is drawn disabled as the group is (F1987-17.01).
			dead := off || option.Disabled
			if dead {
				button.Disabled(true).DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber("set-input-disabled-opacity", "")))
			}
			color := s.palette.Fg2
			if on {
				button.FontWeight(s.weight("weight-strong"))
				color = s.palette.Fg
				button.Background(s.palette.AccSoft)
			}
			focused := button.FocusVisible()
			ring := faded(s.palette.Rail, s.chromePercent("set-seg-on-mix"))
			button.FocusRing(false).DrawOver(func(painter *ui.Painter, box ui.Rect) {
				if on {
					painter.Stroke(box, ring, s.metrics.setRIn, s.palette.BorderWidth)
				}
				if focused {
					painter.Stroke(box, s.palette.Rail, s.metrics.setRIn, float32(s.options.Declared.ChromeNumber("focus-outline", "px")))
				}
			})
			if !on && !dead && button.Hovered() {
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
// choice (ui.SelectBase), option names each option by its value, as Item builds its row in the context of the select; item tells the
// selects of one name apart, and press gives the params of the command of a choice of a new value. A now that is no value and an empty list
// are reported once, and the box is then disabled and shows no text. It returns the box, which the caller sizes.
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
	focused := ui.Local(trigger, "focused", func() bool { return false })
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
	panel := selector.Popup(func(panel ui.Element) {
		panel.Padding(s.step("u-2"), s.step("u-2"), s.step("u-2"), s.step("u-2")).Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.metrics.setPopR).Shadow(0, s.metrics.setPopShadowY, s.metrics.setPopShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-pop-shadow-opacity", "")))).AttachEdgeMargin(s.metrics.setPopEdge).Margin(s.metrics.setPopGap, 0, 0, 0)
		// The options past the most height of the list scroll.
		ui.Scroll(c).FillWidth().MaxHeight(s.metrics.setPopMaxH - s.step("u-2") - s.step("u-2") - 2*s.palette.BorderWidth).Children(func() {
			for index, choice := range options {
				s.binder.Name(c, option, choice.Value)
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
	// The list closes as the focus leaves the box for anything but its own options, as by Tab, Shift+Tab or a command; a press on an
	// option chooses it before the list closes.
	// A press inside the box or its list leaves the focus nowhere until its option chooses, so it holds the list open.
	pressing := ui.Local(trigger, "pressing", func() bool { return false })
	*pressing = selector.Open() && !trigger.Focused() && (*pressing || trigger.PressedInside())
	within := trigger.Focused() || panel.FocusWithin() || *pressing
	if selector.Open() && *focused && !within && !trigger.Changed() {
		selector.SetOpen(false)
	}
	*focused = within
	if trigger.Changed() && !off {
		run(press(value))
	}
	return trigger
}

// generated:end controlsSelect

// generated:begin controlsSectionTitle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSectionTitle draws the title of a Section of the component set above its box, a heading of level 3 on one line that ends in an
// ellipsis; a named title is the element of its name, showing text in the color fg. A nonempty name exposes the item as the element of that
// name, whose text the commands read.
func (s *Shell) controlsSectionTitle(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Padding(0, 0, s.metrics.setGrpTGap, s.metrics.setGrpIndent).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextSm).FixedLineHeight(lineBox(s.metrics.setTextSm, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-grp-t-weight", ""))).LetterSpacing(s.metrics.setTextSm * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg).Role(ui.RoleHeading).Level(3)
}

// generated:end controlsSectionTitle

// generated:begin controlsSectionDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSectionDescription draws the description of a Section of the component set under its title, one paragraph that wraps within the
// reading width, showing text in the color muted. It is no element.
func (s *Shell) controlsSectionDescription(c *ui.Context, text string) {
	ui.Text(c, text).Padding(0, 0, s.metrics.setGrpDGap, s.metrics.setGrpIndent).MaxWidth(s.step("w-reading")).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end controlsSectionDescription

// generated:begin controlsRowName by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsRowName draws the name line of a Row of the component set at the top of its label, one line of the row label of the design
// (.c-lab) that ends in an ellipsis, showing text in the color fg. It is no element.
func (s *Shell) controlsRowName(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-row-name-weight", ""))).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end controlsRowName

// generated:begin controlsRowDescription by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsRowDescription draws the description of a Row of the component set under its label, one paragraph of help text that wraps within
// the label column, showing text in the color muted. It is no element.
func (s *Shell) controlsRowDescription(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end controlsRowDescription
// generated:begin controlsBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsBox draws the box of the rows of a Section of the component set, the card of the design (.c-card) in the rule line on the card
// fill, which its rows lay out by: a row of no element name, and rows draws its items.
func (s *Shell) controlsBox(c *ui.Context, label string, rows func()) {
	ui.Column(c).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rule).Radius(s.metrics.setBoxR).Clip().Gap(s.palette.BorderWidth).Dividers(s.palette.BorderWidth, s.palette.Rule).Role(ui.RoleGroup).Label(label).Children(rows)
}

// generated:end controlsBox

// generated:begin toastUndo by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// toastUndo draws the undo toast of the foot of a settings tab: its text and its undo button as the element name labelled by text: a row,
// and children draws its items.
func (s *Shell) toastUndo(c *ui.Context, name, text string, children func()) {
	ui.Row(s.binder.Name(c, name, "")).Height(s.metrics.setToastH).Padding(0, s.step("u-2"), 0, s.metrics.setToastPadL).AlignItems(ui.Center).Gap(s.step("u-4")).Background(s.palette.Bg4).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Role(ui.RoleStatus).Label(text).Children(children)
}

// generated:end toastUndo

// generated:begin toastUndoText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// toastUndoText draws the text of the undo toast, on one line that ends in an ellipsis, showing text in the color fg. It is no element.
func (s *Shell) toastUndoText(c *ui.Context, text string) {
	ui.Text(c, text).Grow(1).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end toastUndoText

// generated:begin controlsCaption by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsCaption draws one line of muted help text that wraps anywhere, showing text in the color muted. It is no element.
func (s *Shell) controlsCaption(c *ui.Context, text string, help, strong, regular bool) {
	weight, size := s.weight("weight-regular"), s.textCaption()
	if help {
		size = s.metrics.setTextHelp
	}
	if strong {
		weight = s.weight("weight-strong")
	}
	if regular {
		weight = s.weight("weight-regular")
	}
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(size).FixedLineHeight(lineBox(size, s.metrics.lineHeight)).FontWeight(weight).LetterSpacing(size * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted).Role(ui.RoleParagraph)
}

// generated:end controlsCaption

// generated:begin controlsPath by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsPath draws a file path in the small mono font in muted, which wraps anywhere or keeps its end on one line, showing text in the
// color muted. It is no element.
func (s *Shell) controlsPath(c *ui.Context, text string, elide bool) {
	line := ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
	if elide {
		line.SingleLine().Ellipsis("…").EllipsisStart().MinWidth(0).Shrink(1)
	} else {
		line.Wrap().MinWidth(0).Shrink(1)
	}
}

// generated:end controlsPath

// generated:begin controlsTextInput by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsTextInput draws the field of a text in one line or several lines, a text input of now in the color fg. It is the element name;
// the caller keeps now and reads the field that it returns.
func (s *Shell) controlsTextInput(c *ui.Context, name string, now *string, placeholder, label string, secret, mono bool, invalidOf func(string) bool, disabled bool, rows, maxLength int) ui.Element {
	base := ui.TextInputBase
	if rows >= 1 {
		base = ui.TextAreaBase
	}
	field := s.binder.Bound(base(c, now), name)
	if rows >= 1 {
		field.Lines(rows, max(rows, rows))
	}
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
	if rows >= 1 {
		field.Padding(s.step("u-2"), s.metrics.setInputPad, s.step("u-2"), s.metrics.setInputPad).FixedLineHeight(lineBox(size, s.metrics.lineHeight))
	}
	if rows >= 1 && *now == "" && placeholder != "" {
		s.fitHint(c, field, placeholder, font, size, rows, rows, s.metrics.setInputPad+s.metrics.setInputPad+2*s.palette.BorderWidth)
	}
	if disabled {
		field.Cursor(ui.CursorNotAllowed)
	}
	s.edgeFocus(field, field.Focused(), s.metrics.setR, ring)
	return field
}

// generated:end controlsTextInput

// generated:begin controlsChip by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsChip draws a value chip: its text in a small bordered box on bg4, which ends at its remove button when it is removable and is
// dashed, faded and struck through when its plugin is missing as the element name labelled by label of the item item: a row, and children
// draws its items.
func (s *Shell) controlsChip(c *ui.Context, name, item, label, tip string, children func(), missing, removable bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.setChipH).Shrink(0).Padding(0, s.step("u-4"), 0, s.step("u-4")).AlignItems(ui.Center).Gap(s.metrics.setChipGap).Background(s.palette.Bg4).TextColor(s.palette.Fg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Rule).Radius(s.metrics.setRChip).Role(ui.RoleGroup).Label(label).Tooltip(tip)
	if missing {
		row.BorderStyle(ui.BorderDashed).Opacity(float32(s.options.Declared.ChromeNumber("set-miss-opacity", ""))).Strikethrough().DecorationColor(faded(s.palette.Fg, s.chromePercent("set-miss-line-mix")))
	}
	if removable {
		row.PaddingEnd(s.metrics.setChipRmPad)
	}
	row.Children(children)
}

// generated:end controlsChip

// generated:begin controlsChipText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsChipText draws the text of a value chip, on one line, showing text in the color fg. It is no element.
func (s *Shell) controlsChipText(c *ui.Context, text string) {
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end controlsChipText

// generated:begin controlsChipRemove by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsChipRemove draws the remove button at the end of a removable chip: the declared icon icon at the named stroke design in the color
// muted, and label is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) controlsChipRemove(c *ui.Context, name, command, item, label, icon string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.metrics.setRIn)
	button.Size(s.metrics.setChipX, s.metrics.setChipX).Shrink(0).Center().Radius(s.metrics.setRIn)
	color := s.palette.Muted
	// The hover draws the icon in the token fg and the background in edge (canvas/Components.dc.html, .set-chip__x:hover).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(s.palette.Edge)
	}
	button.Children(func() {
		size := s.metrics.setMenuIcon
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end controlsChipRemove
// generated:begin controlsKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsKeyText draws the label after the key of a shortcut line, in the help size in muted, showing text in the color muted. It is no
// element.
func (s *Shell) controlsKeyText(c *ui.Context, text string) {
	ui.Text(c, text).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(lineBox(s.metrics.setTextHelp, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end controlsKeyText
// generated:begin controlsKeyItem by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsKeyItem draws one key of a shortcut line: the key box and its label, in a row: a row of no element name, and children draws its
// items.
func (s *Shell) controlsKeyItem(c *ui.Context, children func()) {
	ui.Row(c).AlignItems(ui.Center).Children(children)
}

// generated:end controlsKeyItem
// generated:begin controlsKeyLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsKeyLine draws a wrapping line of key items, each key box followed by its label, then the controls: a row of no element name, and
// children draws its items.
func (s *Shell) controlsKeyLine(c *ui.Context, children func()) {
	ui.Row(c).Wrap().AlignContent(ui.Stretch).Margin(s.step("u-4"), 0, 0, 0).FillWidth().AlignItems(ui.Stretch).GapX(s.metrics.setKeysGapX).GapY(s.metrics.setKeysGapY).Children(children)
}

// generated:end controlsKeyLine
// generated:begin controlsChoiceText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsChoiceText draws the text of a choice, in the row label weight, which wraps between words and inside a long word, showing text in
// the color fg. It is no element.
func (s *Shell) controlsChoiceText(c *ui.Context, text string) {
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).FixedLineHeight(lineBox(s.metrics.setText, s.metrics.lineHeight)).FontWeight(s.weight("weight-medium")).LetterSpacing(s.metrics.setText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end controlsChoiceText
// generated:begin controlsChoiceBody by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsChoiceBody draws the body of a choice: its text and the help caption under it, in a column that takes the rest of the row: a row
// of no element name, and children draws its items.
func (s *Shell) controlsChoiceBody(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Gap(s.step("u-2")).Children(children)
}

// generated:end controlsChoiceBody
// generated:begin controlsChoiceRow by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsChoiceRow draws one choice of a list in a box: its body with the text and an optional help caption, and the small Button at the
// end, primary for the current choice: a row of no element name, and each nested part draws its items.
func (s *Shell) controlsChoiceRow(c *ui.Context, topLine float32, body, children func()) {
	row := ui.Row(c).MinHeight(s.metrics.setRowH).Padding(s.metrics.setRowPadY, s.metrics.setRowPadX, s.metrics.setRowPadY, s.metrics.setRowPadX).FillWidth().AlignItems(ui.Center).Gap(s.metrics.setRowGap).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Rule)
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-row-stack") {
		row.Column().AlignItems(ui.Start).Gap(s.step("u-4")).Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6")).MinHeight(0)
	} else if width > 0 && width < s.step("bp-row-narrow") {
		row.Gap(s.step("u-6")).Padding(s.step("u-2"), s.step("u-6"), s.step("u-2"), s.step("u-6")).MinHeight(0)
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-row-narrow"), s.step("bp-row-stack")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(func() {
		var bodyRow ui.Element
		if width > 0 && width < s.step("bp-row-stack") {
			bodyRow = ui.Row(c).Grow(0).Shrink(0).AlignSelf(ui.Stretch)
		} else {
			bodyRow = ui.Row(c).Grow(1).Basis(0).MinWidth(0)
		}
		bodyRow.Children(body)
		children()
	})
}

// generated:end controlsChoiceRow
// generated:begin controlsFolder by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsFolder draws the folder control: the folder path, which wraps, and the small Browse button after it: a row of no element name,
// and children draws its items.
func (s *Shell) controlsFolder(c *ui.Context, label string, children func()) {
	ui.Row(c).Shrink(0).Wrap().AlignContent(ui.Stretch).FillWidth().AlignItems(ui.Center).Gap(s.step("u-4")).Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end controlsFolder

// generated:begin controlsBadge by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsBadge draws Status pill: text with an optional icon before it, in a tone color on that tone at its mix; tones ok, acc, warn, err,
// neutral; smaller inside a chip, showing text in the color tone, in the tone of tone. A nonempty name exposes the item as the element of
// that name, whose text the commands read.
func (s *Shell) controlsBadge(c *ui.Context, name, item, text, icon, tone, tip string, chip bool) {
	size, pad := s.metrics.setTextXs, [4]float32{0, s.metrics.setBadgePad, 0, s.metrics.setBadgePad}
	if chip {
		size, pad = float32(s.options.Declared.ChromeNumber("set-text-chip-badge", "px")), [4]float32{0, float32(s.options.Declared.ChromeNumber("set-chip-badge-pad", "px")), 0, float32(s.options.Declared.ChromeNumber("set-chip-badge-pad", "px"))}
	}
	at := c
	if name != "" {
		at = s.binder.Name(c, name, item)
	}
	fill := faded(s.palette.Fg2, s.chromePercent("set-badge-mix"))
	switch tone {
	case "ok":
		fill = faded(s.palette.Ok, s.chromePercent("set-badge-mix"))
	case "acc":
		fill = faded(s.palette.Rail, s.chromePercent("set-badge-mix"))
	case "warn":
		fill = faded(s.palette.Warn, s.chromePercent("set-badge-mix"))
	case "err":
		fill = faded(s.palette.No, s.chromePercent("set-badge-mix"))
	case "neutral":
		fill = faded(s.palette.Fg2, s.chromePercent("set-badge-mix"))
	}
	color := s.palette.Fg2
	switch tone {
	case "ok":
		color = s.palette.Ok
	case "acc":
		color = s.palette.Rail
	case "warn":
		color = s.palette.Warn
	case "err":
		color = s.palette.No
	case "neutral":
		color = s.palette.Fg2
	}
	height := s.metrics.setBadgeH
	if chip {
		height = float32(s.options.Declared.ChromeNumber("set-chip-badge-h", "px"))
	}
	ui.Box(at).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.setRPill).Background(fill).Height(height).Tooltip(tip).Role(ui.RoleGroup).Label(text).Font(s.options.Declared.ChromeValue("ui-font")).FontWeight(s.weight("weight-regular")).LetterSpacing(size * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).Row().AlignItems(ui.Center).Gap(s.step("u-2")).Children(func() {
		if icon != "" {
			ui.Icon(c, s.declaredIcon(icon, "design")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(color)
		}
		ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(size).FixedLineHeight(lineBox(size, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(size * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
}

// generated:end controlsBadge

// generated:begin controlsAppliedMark by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsAppliedMark draws the applied mark of a project override in the common scope, the warn badge '<project>: <value>' whose press
// opens the project scope, showing label in the color warn. It presses the command command with params under the element name name.
func (s *Shell) controlsAppliedMark(c *ui.Context, name, command, item, label string, params any) ui.Element {
	background := faded(s.palette.Warn, s.chromePercent("set-badge-mix"))
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).Shrink(0).AlignItems(ui.Center).Padding(0, s.metrics.setBadgePad, 0, s.metrics.setBadgePad).Radius(s.metrics.setRPill)
	s.partFocus(button, button.FocusVisible(), s.metrics.setRPill)
	button.Height(s.metrics.setBadgeH)
	button.Background(background)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Warn)
	})
	return button
}

// generated:end controlsAppliedMark
// generated:begin controlsKeyBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsKeyBox draws the key of a shortcut line: its text in the mono font in a small edged box, in fg2, showing text in the color fg2.
// It is no element.
func (s *Shell) controlsKeyBox(c *ui.Context, text string) {
	pad := [4]float32{0, s.step("u-2"), 0, s.step("u-2")}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.setRIn).Border(s.palette.BorderWidth, s.palette.Edge).Children(func() {
		ui.Text(c, text).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextKbd).FixedLineHeight(lineBox(s.metrics.setTextKbd, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextKbd * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
	})
}

// generated:end controlsKeyBox

// generated:begin controlsNumber by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsNumber draws the box of a number stepper: − [number unit] + in one field-high frame as the element name labelled by label of the
// item item: a row, and children draws its items.
func (s *Shell) controlsNumber(c *ui.Context, name, item string, children func(), label string, disabled bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.fieldH).Shrink(0).AlignItems(ui.Stretch).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Clip().Role(ui.RoleGroup).Label(label)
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
func (s *Shell) controlsStepButton(c *ui.Context, name, command, label, item string, params any, disabled bool) ui.Element {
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
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setStepText).FixedLineHeight(lineBox(s.metrics.setStepText, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setStepText * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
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
	ui.Text(c, text).Padding(0, s.step("u-4"), 0, s.metrics.setUnitInPadStart).Shrink(0).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end controlsStepUnitText

// generated:begin controlsSliderValueBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSliderValueBox draws the box of the value of a slider: the number and its unit in one field-high frame of the design width as the
// element name labelled by label of the item item: a row, and children draws its items.
func (s *Shell) controlsSliderValueBox(c *ui.Context, name, item string, children func(), label string, disabled bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.fieldH).Shrink(0).Padding(0, s.step("u-4"), 0, 0).Width(s.step("w-number-box")).AlignItems(ui.Center).Gap(s.step("u-1")).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setR).Role(ui.RoleGroup).Label(label)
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
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end controlsSliderUnit

// generated:begin controlsSearchBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchBox draws the box of a search field: the search icon, the field and the key hint in one field-high frame as the element
// name labelled by label of the item item: a row, and children draws its items.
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

// generated:begin controlsIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsIcon draws the bare icon a view of the component kit draws, the svg of its markup: the declared icon icon at the stroke icon, and
// returns it.
func (s *Shell) controlsIcon(c *ui.Context, icon string) ui.Element {
	return ui.Icon(c, s.declaredIcon(icon, "icon")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(s.palette.Fg)
}

// generated:end controlsIcon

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
	ui.Row(c).Height(s.metrics.setKbdH).Shrink(0).Padding(0, s.step("u-2"), 0, s.step("u-2")).AlignItems(ui.Center).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setRIn).Children(children)
}

// generated:end controlsSearchKey

// generated:begin controlsSearchKeyText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSearchKeyText draws the key text of the hint of a search box, showing text in the color muted. It is no element.
func (s *Shell) controlsSearchKeyText(c *ui.Context, text string) {
	ui.Text(c, text).Shrink(0).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextKbd).FixedLineHeight(lineBox(s.metrics.setTextKbd, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextKbd * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end controlsSearchKeyText

// generated:begin controlsButton by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsButton draws the button of the component set: a label with an optional icon before it, the variants secondary, primary, ghost and
// danger, the sizes md and sm, an icon-only square and disabled, showing label in the color fg. It presses the command command with params
// under the element name name.
func (s *Shell) controlsButton(c *ui.Context, name, command, label, item, tip, icon string, params any, iconOnly, disabled, selected bool, variant, size string) ui.Element {
	variant = s.choiceOr("controlsButton", "variant", variant, "secondary", "secondary", "primary", "ghost", "danger")
	size = s.choiceOr("controlsButton", "size", size, "md", "md", "sm")
	color, background, edge, textSize, pad := s.palette.Fg, s.palette.Card, s.palette.Edge, s.metrics.setText, [4]float32{0, s.metrics.setBtnPad, 0, s.metrics.setBtnPad}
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
		textSize, pad = s.metrics.setTextSm, [4]float32{0, s.metrics.setBtnSmPad, 0, s.metrics.setBtnSmPad}
	}
	if iconOnly {
		pad = [4]float32{0, 0, 0, 0}
	}
	if selected {
		background = s.alpha(s.palette.Fg, "alpha-2")
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).FontSize(textSize).Disabled(disabled).DimDisabled(false).Justify(ui.Center).Shrink(0).AlignItems(ui.Center).Gap(s.step("u-3")).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.setR)
	if iconOnly {
		button.Tooltip(label)
	} else if tip != "" {
		button.Tooltip(tip)
	}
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
			ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(textSize).FixedLineHeight(lineBox(textSize, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("set-btn-weight", ""))).LetterSpacing(textSize * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
		}
	})
	return button
}

// generated:end controlsButton
// generated:begin controlsToggle by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsToggle draws the switch of a setting: a track of the toggle width and height in edge, and a knob at the start, in the rail track
// and at the end while checked, bound to the element name and labelled by label; the press belongs to the caller.
func (s *Shell) controlsToggle(c *ui.Context, name, label string, on, disabled bool) ui.Element {
	width := float32(s.options.Declared.ChromeNumber("set-toggle-w", "px"))
	height := float32(s.options.Declared.ChromeNumber("set-toggle-h", "px"))
	knobSize := float32(s.options.Declared.ChromeNumber("set-knob", "px"))
	inset := float32(s.options.Declared.ChromeNumber("set-knob-inset", "px"))
	track, ink, left := s.palette.Edge, s.palette.Fg, inset
	if on {
		track, ink, left = s.palette.Rail, s.palette.AccFg, width-knobSize-inset
	}
	body := s.binder.Bound(ui.SwitchBase(c, &on), name).Label(label)
	body.Size(width, height).Radius(height / 2).Background(track).Children(func() {
		ui.Box(c).Absolute().Left(left).Top(inset).Size(knobSize, knobSize).Radius(knobSize / 2).Background(ink)
	})
	if disabled {
		body.DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber("set-disabled-opacity", "")))
	}
	return body
}

// generated:end controlsToggle

// generated:begin controlsTextBox by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsTextBox draws Text: the field and its error line under it, in one column of the width of the field as the element name labelled
// by label: a row, and children draws its items.
func (s *Shell) controlsTextBox(c *ui.Context, name, label string, children func()) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Column(at).FillWidth().Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end controlsTextBox

// generated:begin controlsHelpLine by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsHelpLine draws the help line under a control: its warn icon and its message at the error or the warn color, hidden while no
// message is shown as the element name, which is also its label of the item item: a row, and children draws its items.
func (s *Shell) controlsHelpLine(c *ui.Context, name, item string, children func(), shown bool) {
	row := ui.Row(s.binder.Name(c, name, item)).Margin(s.step("u-2"), 0, 0, 0).AlignItems(ui.Center).Gap(s.step("u-2")).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setTextHelp).LineHeight(float32(s.options.Declared.ChromeNumber("set-help-line", ""))).Role(ui.RoleStatus).Label(name)
	if !(shown) {
		row.Hidden(true)
	}
	row.Children(children)
}

// generated:end controlsHelpLine

// generated:begin controlsHelpIcon by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsHelpIcon draws the warn icon at the start of a help line, drawing the declared icon icon in the tone of tone, and returns it.
func (s *Shell) controlsHelpIcon(c *ui.Context, icon, tone string) ui.Element {
	color := s.palette.No
	switch tone {
	case "warn":
		color = s.palette.Warn
	}
	size := s.metrics.setMenuIcon
	mark := ui.Icon(c, s.declaredIcon(icon, "design")).Size(size, size).Shrink(0).TextColor(color)
	return mark
}

// generated:end controlsHelpIcon

// generated:begin controlsHelpText by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsHelpText draws the message of a help line, in the error or the warn color, showing text in the color no. It is no element.
func (s *Shell) controlsHelpText(c *ui.Context, text string, warn bool) {
	color := s.palette.No
	if warn {
		color = s.palette.Warn
	}
	if warn {
		color = s.palette.Warn
	}
	ui.Text(c, text).Wrap().MinWidth(0).Shrink(1).MaxWidthPercent(100).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
}

// generated:end controlsHelpText

// generated:begin controlsSlider by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSlider draws Slider: the range filled in rail up to the value with a round thumb, followed by the value box: a row of no element
// name, and children draws its items.
func (s *Shell) controlsSlider(c *ui.Context, label string, children func()) {
	ui.Row(c).FillWidth().MinWidth(0).AlignItems(ui.Center).Gap(s.metrics.setSliderGap).Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end controlsSlider

// generated:begin controlsSliderRange by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsSliderRange draws the range of a Slider: a track in edge filled in rail up to the value, with a round thumb, a range of value
// from min to max on a track in edge filled in rail up to the value, with a thumb in rail. It is the element name; the caller keeps value
// and reads the range that it returns.
func (s *Shell) controlsSliderRange(c *ui.Context, name string, value *float64, min, max, step float64, label string, disabled bool, change func(value float64, done bool)) ui.Element {
	height, radius, thumb, ring := s.metrics.setRangeH, s.metrics.setRangeR, s.metrics.setRangeThumb, s.metrics.setRangeThumbRing
	// The range is as tall as its track, and takes the pointer over the thumb that stands out of it.
	reach := (thumb - height) / 2
	slider := s.binder.Bound(ui.SliderBase(c, value, min, max), name).Step(step).Label(label).Grow(1).MinWidth(s.metrics.setRangeMinW).Height(height).HitOutset(reach).PaddingX(thumb / 2).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false)
	share := float32((*value - min) / (max - min))
	slider.Draw(func(p *ui.Painter, r ui.Rect) {
		// The track, and its part up to the value.
		p.Fill(r, s.palette.Edge, radius)
		p.Fill(ui.Rect{X: r.X, Y: r.Y, W: r.W * share, H: r.H}, s.palette.Rail, radius)
		// The thumb moves inside the track: its center runs from half its diameter after the start to half its diameter before the end.
		cx, cy := r.X+(r.W-thumb)*share+thumb/2, r.Y+r.H/2
		circle := func(d float32, color ui.Color) {
			p.Fill(ui.Rect{X: cx - d/2, Y: cy - d/2, W: d, H: d}, color, d/2)
		}
		circle(thumb+2*s.palette.BorderWidth, s.palette.Rail)
		circle(thumb, s.palette.Bg1)
		circle(thumb-2*ring, s.palette.Rail)
	})
	if disabled {
		slider.Opacity(s.step("alpha-4")).Cursor(ui.CursorNotAllowed)
	}
	s.partFocus(slider, slider.FocusVisible(), radius)
	if change != nil {
		pressed := ui.Local(slider, "pressed", func() bool { return false })
		switch {
		case slider.Pressed():
			*pressed = true
			if slider.Changed() {
				change(*value, false)
			}
		case *pressed:
			*pressed = false
			if !slider.PressCanceled() {
				change(*value, true)
			}
		case slider.Changed():
			change(*value, true)
		}
	}
	return slider
}

// generated:end controlsSliderRange

// generated:begin controlsActivityDot by scripts/generate-components.mjs from docs/spec/components/controls.json; edit the spec, not this block

// controlsActivityDot draws the activity dot of a layer tab chip, in the tone of activity, and returns it.
func (s *Shell) controlsActivityDot(c *ui.Context, activity string) ui.Element {
	fill := s.palette.Muted
	switch activity {
	case "attention":
		fill = s.palette.Focus
	case "running":
		fill = s.palette.Rail
	case "failed":
		fill = s.palette.Fail
	case "idle":
		fill = s.palette.Muted
	}
	diameter := float32(s.options.Declared.ChromeNumber("notice-dot-size", "px"))
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)
}

// generated:end controlsActivityDot
