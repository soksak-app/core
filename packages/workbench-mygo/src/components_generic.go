package workbench

// The generic kinds of a spec surface (docs/spec/spec-renderer.md#generic-kinds): each draw method draws one kind from its
// component spec in docs/spec/components/generic.json.

import "github.com/egoist/mygo/ui"

// generated:begin genericText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericText draws one text run of a spec surface: its size, tone, weight and font from its props, ellipsis at its end, showing text in
// the color fg. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) genericText(c *ui.Context, name, text string, mono, accented bool, textSize, tone, textWeight string) {
	textSize = s.choiceOr("genericText", "textSize", textSize, "default", "default", "caption")
	tone = s.choiceOr("genericText", "tone", tone, "default", "default", "muted", "warn", "accent")
	textWeight = s.choiceOr("genericText", "textWeight", textWeight, "default", "default", "strong")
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
	if accented {
		color = s.palette.AccFg
	}
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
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
	if accented {
		color = s.palette.AccFg
	}
	ui.Text(at, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(font).FontSize(size).FixedLineHeight(s.step("line-small")).FontWeight(weight).LetterSpacing(size * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
}

// generated:end genericText

// generated:begin genericDivider by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericDivider draws a line across a spec surface with its label centered between two lines: a line of rule, the label in fg3 and a line,
// or one line for an empty label.
func (s *Shell) genericDivider(c *ui.Context, label string) {
	ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-3")).Children(func() {
		ui.Box(c).Grow(1).Height(s.palette.BorderWidth).Background(s.palette.Rule)
		if label != "" {
			ui.Text(c, label).SingleLine().FontSize(s.textCaption()).TextColor(s.palette.Fg3)
			ui.Box(c).Grow(1).Height(s.palette.BorderWidth).Background(s.palette.Rule)
		}
	})
}

// generated:end genericDivider

// generated:begin genericElapsedText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericElapsedText draws the time since a start in a spec surface after its prefix, which the host draws from its frame clock; of the
// form time, the clock time of the start after its first hour, showing label in the color fg. A nonempty name exposes the item as the
// element of that name, whose text the commands read.
func (s *Shell) genericElapsedText(c *ui.Context, name, label string, accented bool, tone string) {
	tone = s.choiceOr("genericElapsedText", "tone", tone, "default", "default", "muted", "warn", "accent")
	color := s.palette.Fg
	if tone == "muted" {
		color = s.palette.Fg3
	}
	if tone == "warn" {
		color = s.palette.Warn
	}
	if tone == "accent" {
		color = s.palette.Rail
	}
	if accented {
		color = s.palette.AccFg
	}
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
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
	if accented {
		color = s.palette.AccFg
	}
	ui.Text(at, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.step("size-small")).FixedLineHeight(s.step("line-small")).FontWeight(s.weight("weight-regular")).LetterSpacing(s.step("size-small") * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
}

// generated:end genericElapsedText

// generated:begin genericRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericRow draws a horizontal stack of a spec surface: its children centered across it with a small gap, broken into lines by its prop
// wrap; its band head, lines or foot pads it as a band of a view and draws the rule below the head and above the foot: a row of no element
// name, and children draws its items.
func (s *Shell) genericRow(c *ui.Context, children func(), wrap bool, band string) {
	band = s.choiceOr("genericRow", "band", band, "none", "none", "head", "lines", "foot")
	row := ui.Row(c).AlignItems(ui.Center).Gap(s.step("u-3"))
	if wrap {
		row.Wrap()
	}
	if band == "head" {
		row.BorderColor(s.palette.Rule).BorderWidth(0, 0, s.palette.BorderWidth, 0).Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6"))
	}
	if band == "lines" {
		row.Background(s.palette.Bg1).Padding(s.step("u-6"), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px")), s.step("u-6"), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px")))
	}
	if band == "foot" {
		row.BorderColor(s.palette.Rule).BorderWidth(s.palette.BorderWidth, 0, 0, 0).Padding(s.step("u-4"), s.metrics.setInputPad, s.step("u-4"), s.metrics.setInputPad)
	}
	row.Children(children)
}

// generated:end genericRow

// generated:begin genericColumn by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericColumn draws a vertical stack of a spec surface: its items at the start, the center or the end across it, scrolled on y and
// filling the remaining height by its props; its band head, lines or foot pads it as a band of a view and draws the rule below the head and
// above the foot: a row of no element name, and children draws its items.
func (s *Shell) genericColumn(c *ui.Context, children func(), fill bool, align, scroll, band string) {
	align = s.choiceOr("genericColumn", "align", align, "stretch", "stretch", "start", "center", "end")
	scroll = s.choiceOr("genericColumn", "scroll", scroll, "none", "none", "y")
	band = s.choiceOr("genericColumn", "band", band, "none", "none", "head", "lines", "foot")
	var row ui.Element
	if scroll == "y" {
		row = ui.Scroll(c).Column().Gap(s.step("u-3"))
	} else {
		row = ui.Column(c).Gap(s.step("u-3"))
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
	if scroll == "y" {
		row.MinHeight(0)
	}
	if fill {
		row.Grow(1).Shrink(1).Basis(0).MinWidth(0).MinHeight(0)
	}
	if band == "head" {
		row.BorderColor(s.palette.Rule).BorderWidth(0, 0, s.palette.BorderWidth, 0).Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6"))
	}
	if band == "lines" {
		row.Background(s.palette.Bg1).Padding(s.step("u-6"), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px")), s.step("u-6"), float32(s.options.Declared.ChromeNumber("set-plugin-row-pad-x", "px")))
	}
	if band == "foot" {
		row.BorderColor(s.palette.Rule).BorderWidth(s.palette.BorderWidth, 0, 0, 0).Padding(s.step("u-4"), s.metrics.setInputPad, s.step("u-4"), s.metrics.setInputPad)
	}
	row.Children(children)
}

// generated:end genericColumn

// generated:begin genericButton by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericButton draws a push button of a spec surface: its label in an edged box, filled with the accent for the tone accent, showing label
// in the color fg. It presses the command command with params under the element name name.
func (s *Shell) genericButton(c *ui.Context, name, command, label string, params any, disabled bool, tone string) ui.Element {
	tone = s.choiceOr("genericButton", "tone", tone, "default", "default", "accent")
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
		ui.Text(c, label).SingleLine().Font(s.fontToken("font")).FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textControl() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
}

// generated:end genericButton

// generated:begin genericChoiceGroup by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericChoiceGroup draws a row of buttons of a spec surface, one per option, which runs its select with the pressed option: the box of
// the role radiogroup under the element name name and a radio under the element name choice per choice of options, the one of now checked;
// item tells the radios of one group apart, and press gives the params of the command of a radio with its value. The arrows, Home and End
// move the focus and choose (ui.RadioGroup). A now that is no value and an empty list are reported once, and the group is then disabled
// with no radio checked.
func (s *Shell) genericChoiceGroup(c *ui.Context, name, choice, label, item string, options []RadioChoice, now *string, disabled bool, command string, press func(value string) map[string]any) {
	known := false
	for _, option := range options {
		known = known || now != nil && option.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("genericChoiceGroup: the options are empty")
	} else if failed {
		s.partError("genericChoiceGroup: now " + *now + " is no value of the options")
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
				ring := faded(s.palette.Rail, s.chromePercent("set-seg-on-mix"))
				button.Background(s.palette.AccSoft).DrawOver(func(painter *ui.Painter, box ui.Rect) {
					painter.Stroke(box, ring, s.metrics.setRIn, s.palette.BorderWidth)
				})
			}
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

// generated:end genericChoiceGroup

// generated:begin genericSelect by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericSelect draws a drop-down of a spec surface: the chosen option and a chevron in one box, and the list of the options under it; it
// gives way to the room of its line by its prop shrink, its chosen text ending with an ellipsis: the box of the role combobox under the
// element name name that shows the chosen choice of options and its list of an option per choice (ui.SelectBase), option names each option
// by its value, as Item builds its row in the context of the select; item tells the selects of one name apart, and press gives the params
// of the command of a choice of a new value. A now that is no value and an empty list are reported once, and the box is then disabled and
// shows no text. It returns the box, which the caller sizes.
func (s *Shell) genericSelect(c *ui.Context, name, option, current, label, item string, options []RadioChoice, now *string, disabled, shrink bool, command string, press func(value string) map[string]any) ui.Element {
	known := false
	for _, choice := range options {
		known = known || now != nil && choice.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("genericSelect: the options are empty")
	} else if failed {
		s.partError("genericSelect: now " + *now + " is no value of the options")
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
	if shrink {
		trigger.Shrink(1).MinWidth(0)
	}
	return trigger
}

// generated:end genericSelect

// generated:begin genericTextArea by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericTextArea draws a text field of several lines of a spec surface, at least its rows high, which commits its draft, a text input of
// draft in the color fg. It is the element name; the caller keeps draft and reads the field that it returns.
func (s *Shell) genericTextArea(c *ui.Context, name string, draft *string, hint string, disabled bool, rows, maxRows int) ui.Element {
	base := ui.TextInputBase
	if rows >= 1 {
		base = ui.TextAreaBase
	}
	field := s.binder.Bound(base(c, draft), name)
	if rows >= 1 {
		field.Lines(rows, max(rows, maxRows))
	}
	edge, opacity := s.palette.Edge, float32(1)
	ring := s.palette.AccSoft
	if field.Focused() {
		edge = s.palette.Rail
	}
	if disabled {
		opacity = s.step("alpha-4")
	}
	field.Padding(0, s.metrics.setInputPad, 0, s.metrics.setInputPad).FillWidth().Font(s.options.Declared.ChromeValue("ui-font")).FontSize(s.metrics.setText).TextColor(s.palette.Fg).PlaceholderColor(s.palette.Muted).Background(s.palette.Bg).Border(s.palette.BorderWidth, edge).Radius(s.metrics.setR).Opacity(opacity).Placeholder(hint).Disabled(disabled).DimDisabled(false)
	if rows >= 1 {
		field.Padding(s.step("u-3"), s.metrics.setInputPad, s.step("u-3"), s.metrics.setInputPad).LineHeight(float32(s.options.Declared.ChromeNumber("line-height", "")))
	}
	if rows >= 1 && *draft == "" && hint != "" {
		s.fitHint(c, field, hint, s.options.Declared.ChromeValue("ui-font"), s.metrics.setText, rows, max(rows, maxRows), s.metrics.setInputPad+s.metrics.setInputPad+2*s.palette.BorderWidth)
	}
	s.edgeFocus(field, field.Focused(), s.metrics.setR, ring)
	return field
}

// generated:end genericTextArea

// generated:begin genericCard by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericCard draws a bordered, padded box of a spec surface that stacks its children: its tone end takes the accent fill, warn a border of
// warn, answering a border of the accent and none a dashed border: a row of no element name, and children draws its items.
func (s *Shell) genericCard(c *ui.Context, children func(), tone, color string) {
	tone = s.choiceOr("genericCard", "tone", tone, "default", "default", "start", "end", "warn", "answering", "none")
	color = s.choiceOr("genericCard", "color", color, "none", "none", "0", "1", "2", "3", "4", "5")
	row := ui.Column(c).Padding(s.step("u-3"), s.step("u-4"), s.step("u-3"), s.step("u-4")).Gap(s.step("u-2")).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.step("r-2"))
	if color == "0" {
		row.Background(s.palette.Member0).BorderColor(s.palette.Rail)
	}
	if color == "1" {
		row.Background(s.palette.Member1).BorderColor(s.palette.Ok)
	}
	if color == "2" {
		row.Background(s.palette.Member2).BorderColor(s.palette.Focus)
	}
	if color == "3" {
		row.Background(s.palette.Member3).BorderColor(s.palette.Fail)
	}
	if color == "4" {
		row.Background(s.palette.Member4).BorderColor(s.palette.Warn)
	}
	if color == "5" {
		row.Background(s.palette.Member5).BorderColor(s.palette.No)
	}
	if tone == "end" {
		row.Background(s.palette.Rail).BorderColor(s.palette.Rail)
	}
	if tone == "warn" {
		row.BorderColor(s.palette.Warn)
	}
	if tone == "answering" {
		row.BorderColor(s.palette.Rail)
	}
	if tone == "none" {
		row.BorderStyle(ui.BorderDashed)
	}
	row.Children(children)
}

// generated:end genericCard

// generated:begin genericAvatar by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericAvatar draws a round badge of a spec surface with its initials centered, showing text in the color fg. It is no element.
func (s *Shell) genericAvatar(c *ui.Context, text string) {
	height := s.metrics.setBadgeH
	pad := [4]float32{0, s.metrics.setBadgePad, 0, s.metrics.setBadgePad}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.setRPill).Background(s.palette.Bg4).Height(height).MinWidth(s.metrics.setBadgeH).Center().Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(height).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
	})
}

// generated:end genericAvatar

// generated:begin genericDot by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericDot draws the round state dot of a spec surface: its fill from its state, working in the rail color, waiting in the warn color and
// idle in the edge color, in the tone of state, and returns it.
func (s *Shell) genericDot(c *ui.Context, state string) ui.Element {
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

// generated:end genericDot

// generated:begin genericChip by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericChip draws a value chip of a spec surface: its text in a small bordered box on bg4, showing text in the color fg. It is no
// element.
func (s *Shell) genericChip(c *ui.Context, text string) {
	height := s.metrics.setChipH
	pad := [4]float32{0, s.step("u-4"), 0, s.step("u-4")}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.setRChip).Background(s.palette.Bg4).Border(s.palette.BorderWidth, s.palette.Rule).Height(height).Center().Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.setTextHelp).FixedLineHeight(height).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextHelp * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
	})
}

// generated:end genericChip

// generated:begin genericProgress by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericProgress draws a progress bar of a spec surface: its fraction filled in the rail color on the line2 track, filled by the share
// fraction of 0 to 1, or empty while fraction is nil, and returns it.
func (s *Shell) genericProgress(c *ui.Context, fraction *float64) ui.Element {
	height, radius := s.step("u-2"), s.step("u-1")
	bar := ui.Row(c).FillWidth().Height(height).Radius(radius).Background(s.palette.Line2).Role(ui.RoleProgress)
	share := float32(0)
	if fraction != nil {
		share = float32(min(max(*fraction, 0), 1))
		bar = bar.Range(0, 1, float64(share))
	}
	return bar.Children(func() {
		if share > 0 {
			ui.Box(c).Grow(share).Height(height).Radius(radius).Background(s.palette.Rail)
		}
		ui.Box(c).Grow(1 - share)
	})
}

// generated:end genericProgress

// generated:begin genericBadge by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericBadge draws a status pill of a spec surface: its text in a tone color on that tone at its mix, the tones ok, acc, warn, err and
// neutral, showing text in the color tone, in the tone of tone. It is no element.
func (s *Shell) genericBadge(c *ui.Context, text, tone string) {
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
	pad := [4]float32{0, s.metrics.setBadgePad, 0, s.metrics.setBadgePad}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.setRPill).Background(fill).Height(height).Center().Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.setTextXs).FixedLineHeight(height).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
}

// generated:end genericBadge

// generated:begin genericRichText by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericRichTextRun is a run of a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are bold,
// italic, code, a mention or a link: its text, and whether it is bold, italic, code or a mention, or the address it links to.
type genericRichTextRun struct {
	Text    string
	Bold    bool
	Italic  bool
	Code    bool
	Mention bool
	Href    string
}

// genericRichTextBlock is a block of a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are bold,
// italic, code, a mention or a link: a paragraph (the default), an item of a list or a block of code, of its runs.
type genericRichTextBlock struct {
	Block string
	Runs  []genericRichTextRun
}

// genericRichTextBlocks reads the blocks of a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs
// are bold, italic, code, a mention or a link from a value of a spec, a list of {block, runs}; a block or a run that is no object is left
// out.
func genericRichTextBlocks(value any) []genericRichTextBlock {
	list, _ := value.([]any) // default: a value that is no list holds no blocks.
	read := make([]genericRichTextBlock, 0, len(list))
	for _, each := range list {
		fields, ok := each.(map[string]any)
		if !ok {
			continue
		}
		kind, _ := fields["block"].(string) // default: a block without its kind is a paragraph, the empty kind.
		runs, _ := fields["runs"].([]any)   // default: a block without a list of runs shows no text.
		one := genericRichTextBlock{Block: kind}
		for _, piece := range runs {
			field, ok := piece.(map[string]any)
			if !ok {
				continue
			}
			text, _ := field["text"].(string) // default: a run without its text shows the empty text.
			href, _ := field["href"].(string) // default: a run without its address is no link.
			one.Runs = append(one.Runs, genericRichTextRun{Text: text, Bold: field["bold"] == true, Italic: field["italic"] == true, Code: field["code"] == true,
				Mention: field["mention"] == true, Href: href})
		}
		read = append(read, one)
	}
	return read
}

// genericRichTextLinked reports whether href is an address of a scheme that a link run opens.
func genericRichTextLinked(href string) bool {
	for _, scheme := range []string{"https://", "http://", "mailto:"} {
		if len(href) > len(scheme) && href[:len(scheme)] == scheme {
			return true
		}
	}
	return false
}

// genericRichText draws a text of runs of a spec surface: paragraphs, items of a list and blocks of code, whose runs are bold, italic,
// code, a mention or a link: the blocks of blocks, in the colors of onAccent while set, and returns it.
func (s *Shell) genericRichText(c *ui.Context, blocks []genericRichTextBlock, onAccent bool) ui.Element {
	ink := s.palette.Fg
	if onAccent {
		ink = s.palette.AccFg
	}
	mention := s.palette.Rail
	if onAccent {
		mention = s.palette.AccFg
	}
	link := s.palette.Rail
	if onAccent {
		link = s.palette.AccFg
	}
	code := s.palette.Bg4
	if onAccent {
		code = s.alpha(s.palette.AccFg, "alpha-2")
	}
	size := s.textSmall()
	mono := s.options.Declared.ChromeValue("ui-mono-font")
	paragraph := func(runs []genericRichTextRun) {
		ui.RichText(c).Wrap().MinWidth(0).Shrink(1).FontSize(size).TextColor(ink).Children(func() {
			for _, run := range runs {
				if genericRichTextLinked(run.Href) {
					ui.Link(c, run.Text, run.Href).TextColor(link)
					continue
				}
				span := ui.Span{Text: run.Text, Italic: run.Italic}
				if run.Bold {
					span.Weight = s.weight("weight-strong")
				}
				if run.Code {
					span.Font = mono
					span.Background = code
					span.Radius = s.step("r-1")
				}
				if run.Mention {
					span.Color = mention
					span.Weight = s.weight("weight-strong")
				}
				ui.RichText(c, span)
			}
		})
	}
	return ui.Column(c).MinWidth(0).Shrink(1).Gap(s.step("u-2")).Children(func() {
		for _, block := range blocks {
			switch block.Block {
			case "code":
				text := ""
				for _, run := range block.Runs {
					text += run.Text
				}
				ui.Column(c).MinWidth(0).Background(code).Radius(s.step("r-1")).Padding(s.step("u-2")).Children(func() {
					ui.RichText(c).Wrap().MinWidth(0).FontSize(size).TextColor(ink).Children(func() {
						ui.RichText(c, ui.Span{Text: text, Font: mono})
					})
				})
			case "item":
				ui.Row(c).MinWidth(0).Gap(s.step("u-2")).Children(func() {
					ui.RichText(c).FontSize(size).TextColor(ink).Children(func() {
						ui.RichText(c, ui.Span{Text: "•"})
					})
					paragraph(block.Runs)
				})
			default:
				paragraph(block.Runs)
			}
		}
	})
}

// generated:end genericRichText

// generated:begin genericList by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericList draws the rows of a list of a spec surface: stacked from the top, or wrapped into responsive lines of cards for the layout
// grid: a row of no element name, and children draws its items.
func (s *Shell) genericList(c *ui.Context, children func(), layout string) {
	layout = s.choiceOr("genericList", "layout", layout, "column", "column", "grid")
	var row ui.Element
	if layout == "grid" {
		row = ui.Row(c)
	} else {
		row = ui.Column(c)
	}
	if layout == "grid" {
		row.Row().Wrap()
	}
	row.Children(children)
}

// generated:end genericList

// generated:begin genericListRow by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericListRow draws a row of a list of a spec surface: the item of the row with the space to the next row after it and at its end: a row
// of no element name, and children draws its items. It returns the row, which its caller places.
func (s *Shell) genericListRow(c *ui.Context, children func()) ui.Element {
	return ui.Column(c).Padding(0, s.step("u-3"), s.step("u-3"), 0).Children(children)
}

// generated:end genericListRow

// generated:begin genericListScroll by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericListScroll draws the scroll of a list of a spec surface: the rows of its window between the space of the rows before and after it,
// in one column that takes the room of its container and scrolls them: a row of no element name, and children draws its items.
func (s *Shell) genericListScroll(c *ui.Context, children func(), position *ui.ScrollState) {
	ui.Scroll(c).TrackScroll(position).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end genericListScroll

// generated:begin genericListSpace by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericListSpace draws the space of the rows of a list of a spec surface before or after the rows of its window, as high as those rows: a
// row of no element name, and children draws its items.
func (s *Shell) genericListSpace(c *ui.Context, height float32, children func()) {
	ui.Row(c).Shrink(0).AlignItems(ui.Stretch).Height(height).Children(children)
}

// generated:end genericListSpace

// generated:begin genericCaretMirror by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericCaretMirror draws a box out of sight in the box and the font of a text field at its place, which holds the text before the caret
// and the mark of the caret, so the place of the mark is the place of the caret: a row of no element name, and each nested part draws its
// items.
func (s *Shell) genericCaretMirror(c *ui.Context, left, top float32, text, mark string, children func()) {
	ui.Row(c).AlignItems(ui.Stretch).Absolute().Left(left).Top(top).Children(func() {
		ui.Text(c, text).Font(s.fontToken("font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
		ui.Text(c, mark).Font(s.fontToken("font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
		children()
	})
}

// generated:end genericCaretMirror

// generated:begin genericSuggest by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericSuggest draws the suggestion list of a text area of a spec surface: a row per suggestion, drawn by the item of its suggest, the
// marked row highlighted, above the field where it fits and else below: in the top layer, attached above anchor, the text area, or below it
// where above overflows more, at no distance from the window edge, a row of the role option per key of keys, the row of mark highlighted,
// whose content row(index) draws. A press of a row runs pick(key) and keeps the focus in the text area; the pointer over another row runs
// hover(key).
func (s *Shell) genericSuggest(c *ui.Context, anchor ui.Element, name string, keys []string, mark string, row func(index int), pick, hover func(key string)) {
	ui.Overlay(c, func() {
		list := ui.Column(c).AttachTo(anchor, ui.AnchorTopLeft, ui.AnchorBottomLeft).AttachEdgeMargin(0).Margin(0, 0, s.metrics.setPopGap, 0).KeepFocus().Role(ui.RoleListBox)
		list.Padding(s.step("u-2"), s.step("u-2"), s.step("u-2"), s.step("u-2")).Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.metrics.setPopR).Shadow(0, s.metrics.setPopShadowY, s.metrics.setPopShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-pop-shadow-opacity", ""))))
		list.Children(func() {
			// The rows past the most height of the list scroll.
			ui.Scroll(c).FillWidth().MaxHeight(s.metrics.setPopMaxH - s.step("u-2") - s.step("u-2") - 2*s.palette.BorderWidth).Children(func() {
				for index, key := range keys {
					// Each row is the element name of the list, the item of its row key, which a press of the element picks.
					at := c
					if name != "" {
						at = s.binder.Name(c, name, key)
					}
					option := ui.ButtonBase(at).Role(ui.RoleOption).Justify(ui.Start).AlignItems(ui.Center).Padding(s.step("u-2"), s.metrics.setInputPad, s.step("u-2"), s.metrics.setInputPad).Gap(s.metrics.setBtnGap).Radius(s.metrics.setRChip).TextColor(s.palette.Fg).Cursor(ui.CursorPointer)
					if key == mark {
						option.Background(s.palette.AccSoft)
					} else if option.Hovered() {
						hover(key)
					}
					option.OnClick(func() { pick(key) })
					option.Children(func() { row(index) })
				}
			})
		})
	})
}

// generated:end genericSuggest

// generated:begin genericSuggestAnchor by scripts/generate-components.mjs from docs/spec/components/generic.json; edit the spec, not this block

// genericSuggestAnchor draws the box that the suggestion list of a text area stands at, the caret as high as the caret and as wide as the
// field from it, in the top layer of the window: a row of no element name, and children draws its items. It returns the row, which its
// caller places.
func (s *Shell) genericSuggestAnchor(c *ui.Context, left, top, width, height float32, children func()) ui.Element {
	var row ui.Element
	ui.Overlay(c, func() {
		row = ui.Row(c).AlignItems(ui.Stretch).Absolute().Left(left).Top(top).Width(width).Height(height).Children(children)
	})
	return row
}

// generated:end genericSuggestAnchor
