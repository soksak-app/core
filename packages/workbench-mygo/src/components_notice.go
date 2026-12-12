package workbench

import (
	"time"

	"github.com/egoist/mygo/ui"
)

// The components of the notice center and of the notice mark of a tab (F1290-13). Each one draws one object of the center, and the page
// functions of notice_center_draw.go and tab_notifications.go compose them. The metrics and colors of the shell are read here.

// generated:begin noticeEntryBody by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryBody draws the body of an entry of the notice center: its title, its text, its progress, its meta line and its actions: a row
// of no element name, and children draws its items.
func (s *Shell) noticeEntryBody(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end noticeEntryBody

// generated:begin noticeHeading by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHeading draws the title of the head of the notice center in one line, showing text in the color fg. A nonempty name exposes the
// item as the element of that name, whose text the commands read.
func (s *Shell) noticeHeading(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.noticeTitleSize).FixedLineHeight(lineBox(s.metrics.noticeTitleSize, s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", ""))).LetterSpacing(s.metrics.noticeTitleSize * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end noticeHeading

// generated:begin noticeGroupName by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeGroupName draws the name of a group of the notice center in one line, showing text in the color fg3. A nonempty name exposes the
// item as the element of that name, whose text the commands read.
func (s *Shell) noticeGroupName(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", ""))).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg3)
}

// generated:end noticeGroupName

// generated:begin noticeEntryTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryTitle draws the title of an entry of the notice center, which wraps, showing text in the color fg. A nonempty name exposes the
// item as the element of that name, whose text the commands read.
func (s *Shell) noticeEntryTitle(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Wrap().Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end noticeEntryTitle

// generated:begin noticeEntryText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryText draws the text of an entry of the notice center, which wraps, showing text in the color fg2. A nonempty name exposes the
// item as the element of that name, whose text the commands read.
func (s *Shell) noticeEntryText(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Margin(float32(s.options.Declared.ChromeNumber("notice-meta-top", "px")), 0, 0, 0).Wrap().Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end noticeEntryText

// generated:begin noticeTime by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeTime draws the time of an entry of the notice center in one line of the mono font, showing text in the color fg3. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeTime(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.metrics.noticeSrcSize).FixedLineHeight(lineBox(s.metrics.noticeSrcSize, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.noticeSrcSize * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg3)
}

// generated:end noticeTime

// generated:begin noticeSource by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeSource draws the source chip of an entry of the notice center: its text in one line of the mono font on its fill, showing text in
// the color fg2. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeSource(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	pad := [4]float32{0, s.step("u-3"), 0, s.step("u-3")}
	ui.Box(at).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.metrics.noticeRadiusXs).Background(s.palette.Bg4).Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.metrics.noticeSrcSize).FixedLineHeight(lineBox(s.metrics.noticeSrcSize, s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.metrics.noticeSrcSize * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
	})
}

// generated:end noticeSource

// generated:begin noticeFootText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFootText draws the rule of the lifetime of the entries in the foot of the notice center, which wraps, showing text in the color
// muted. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeFootText(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).Wrap().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end noticeFootText

// generated:begin noticeClearAllButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeClearAllButton draws the clear-all control of the foot of the notice center, which runs core.notices.clear-all in one line, showing
// text in the color rail. It presses the command command with params under the element name name.
func (s *Shell) noticeClearAllButton(c *ui.Context, name, command, text string, params any) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption()).FontWeight(s.weight("weight-regular"))
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Rail)
	})
	return button
}

// generated:end noticeClearAllButton

// generated:begin noticeClearButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeClearButton draws the clear control of a group of the notice center, which runs core.notices.clear with its group in one line,
// showing text in the color fg3. It presses the command command with params under the element name name.
func (s *Shell) noticeClearButton(c *ui.Context, name, command, text, item string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption()).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", "")))
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", ""))).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg3)
	})
	return button
}

// generated:end noticeClearButton

// generated:begin noticeCardAction by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardAction draws the action of the status line of a card, in brackets, which runs its command in one line, showing text in the
// color focus. It presses the command command with params under the element name name.
func (s *Shell) noticeCardAction(c *ui.Context, name, command, text, item string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textSmall())
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Focus)
	})
	return button
}

// generated:end noticeCardAction

// generated:begin noticeCardText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardText draws the text of the status line of a card, in one line at the size of the line that ends in an ellipsis where the line
// cuts it, showing text in the color muted. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeCardText(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end noticeCardText

// generated:begin noticeEmptyText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEmptyText draws the text of the empty state of the notice center in one line, showing text in the color muted. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeEmptyText(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
}

// generated:end noticeEmptyText

// generated:begin noticeQuietLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeQuietLabel draws the label of the quiet switch of the notice center in one line, showing text in the color fg2. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeQuietLabel(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg2)
}

// generated:end noticeQuietLabel

// generated:begin noticeUnreadDot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeUnreadDot draws the unread dot at the left of an unread entry, in the tone of kind, and returns it.
func (s *Shell) noticeUnreadDot(c *ui.Context, kind string) ui.Element {
	fill := s.palette.Rail
	switch kind {
	case "error":
		fill = s.palette.No
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill).Absolute().Top(s.metrics.noticeDotTop).Left(s.metrics.noticeDotLeft)
}

// generated:end noticeUnreadDot

// generated:begin noticeEntryMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryMark draws the mark of the kind of an entry of the notice center, whose ring turns while a progress entry runs, drawing the
// declared icon icon in the tone of kind, which turns while turning is set and the motion is not reduced, and returns it.
func (s *Shell) noticeEntryMark(c *ui.Context, name, item, icon, kind string, turning bool) ui.Element {
	color := s.palette.Rail
	switch kind {
	case "success":
		color = s.palette.Ok
	case "warning":
		color = s.palette.Warn
	case "error":
		color = s.palette.No
	}
	at := c
	if name != "" {
		at = s.binder.Name(c, name, item)
	}
	size := s.metrics.noticeGlyph
	mark := ui.Icon(at, s.declaredIcon(icon, "icon")).Size(size, size).Shrink(0).TextColor(color)
	if name != "" {
		mark.Role(ui.RoleImage)
	}
	if turning && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		mark.Rotate(mark.Loop("noticeEntryMark-turn", s.metrics.spinnerTurn, ui.Linear) * 360)
	}
	return mark
}

// generated:end noticeEntryMark

// generated:begin noticeEmpty by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEmpty draws the empty state of the list of the notice center: its bell above the text of the filter: a row of no element name, and
// children draws its items.
func (s *Shell) noticeEmpty(c *ui.Context, children func()) {
	ui.Column(c).Padding(float32(s.options.Declared.ChromeNumber("notice-empty-pad-y", "px")), float32(s.options.Declared.ChromeNumber("notice-empty-pad-x", "px")), float32(s.options.Declared.ChromeNumber("notice-empty-pad-y", "px")), float32(s.options.Declared.ChromeNumber("notice-empty-pad-x", "px"))).FillWidth().AlignItems(ui.Center).Gap(s.metrics.toastGap).Children(children)
}

// generated:end noticeEmpty

// generated:begin noticeEmptyBell by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEmptyBell draws the bell of the empty state of the notice center, and returns it.
func (s *Shell) noticeEmptyBell(c *ui.Context) ui.Element {
	return ui.Icon(c, s.declaredIcon("bell", "icon")).Size(s.metrics.noticeGlyph, s.metrics.noticeGlyph).Shrink(0).TextColor(s.palette.Muted)
}

// generated:end noticeEmptyBell

// generated:begin noticeFoot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFoot draws the foot of the notice center below a rule: its text and its clear-all button at the two ends: a row of no element name,
// and children draws its items.
func (s *Shell) noticeFoot(c *ui.Context, children func()) {
	ui.Row(c).Padding(float32(s.options.Declared.ChromeNumber("notice-foot-pad-y", "px")), float32(s.options.Declared.ChromeNumber("notice-foot-pad-x", "px")), float32(s.options.Declared.ChromeNumber("notice-foot-pad-y", "px")), float32(s.options.Declared.ChromeNumber("notice-foot-pad-x", "px"))).FillWidth().AlignItems(ui.Center).Justify(ui.SpaceBetween).Gap(s.metrics.toastGap).BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Rule).Children(children)
}

// generated:end noticeFoot

// generated:begin noticeHead by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHead draws the head of the notice center: its title, its quiet switch and its icon buttons: a row of no element name, and children
// draws its items.
func (s *Shell) noticeHead(c *ui.Context, children func()) {
	ui.Row(c).Padding(float32(s.options.Declared.ChromeNumber("notice-head-pad-top", "px")), float32(s.options.Declared.ChromeNumber("notice-head-pad-right", "px")), float32(s.options.Declared.ChromeNumber("notice-head-pad-bottom", "px")), float32(s.options.Declared.ChromeNumber("notice-head-pad-left", "px"))).FillWidth().AlignItems(ui.Center).Gap(s.metrics.toastGap).Children(children)
}

// generated:end noticeHead

// generated:begin noticeGroupLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeGroupLabel draws the label row of a group of the notice center: its name and its clear control at the two ends: a row of no element
// name, and children draws its items.
func (s *Shell) noticeGroupLabel(c *ui.Context, children func()) {
	ui.Row(c).Padding(float32(s.options.Declared.ChromeNumber("notice-group-pad-top", "px")), float32(s.options.Declared.ChromeNumber("notice-group-pad-x", "px")), float32(s.options.Declared.ChromeNumber("notice-group-pad-bottom", "px")), float32(s.options.Declared.ChromeNumber("notice-group-pad-x", "px"))).FillWidth().AlignItems(ui.Center).Justify(ui.SpaceBetween).Children(children)
}

// generated:end noticeGroupLabel

// generated:begin noticeCardTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardTitle draws the title or the tab name of a card status line in one line, showing text in the color fg. It is no element.
func (s *Shell) noticeCardTitle(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(lineBox(s.textSmall(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
}

// generated:end noticeCardTitle

// generated:begin noticeSpacer by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeSpacer draws the empty space that takes the free width of a row of the notice center.
func noticeSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}

// generated:end noticeSpacer

// generated:begin noticeGroups by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeGroups draws the column of groups of entries in the notice center: a row of no element name, and children draws its items.
func (s *Shell) noticeGroups(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().Children(children)
}

// generated:end noticeGroups

// generated:begin noticeGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeGroup draws a group of the notice center: its label row above its entries: a row of no element name, and children draws its items.
func (s *Shell) noticeGroup(c *ui.Context, children func()) {
	ui.Column(c).FillWidth().Children(children)
}

// generated:end noticeGroup

// generated:begin noticeCardMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardMark draws the dot of the kind of a card status line, in the tone of kind, and returns it.
func (s *Shell) noticeCardMark(c *ui.Context, kind string) ui.Element {
	fill := s.palette.Focus
	switch kind {
	case "success":
		fill = s.palette.Ok
	case "warning":
		fill = s.palette.Warn
	case "error":
		fill = s.palette.No
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)
}

// generated:end noticeCardMark

// generated:begin noticeHeadButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHeadButton draws an icon button of the head of the notice center, named by its label: the declared icon icon at the named stroke
// icon in the color fg2, and text is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) noticeHeadButton(c *ui.Context, name, command, text, icon string, params any, disabled bool) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false)
	s.partFocus(button, button.FocusVisible(), s.metrics.noticeRadiusSm)
	button.Size(s.metrics.noticeIconBox, s.metrics.noticeIconBox).Shrink(0).Center().Radius(s.metrics.noticeRadiusSm)
	color := s.palette.Fg2
	if disabled {
		button.Opacity(float32(s.options.Declared.ChromeNumber("button-disabled-opacity", ""))).Cursor(ui.CursorNotAllowed)
	}
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html:181
	// .c-btn.ghost:hover).
	if button.Hovered() && !disabled {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.noticeGlyph
		ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end noticeHeadButton

// generated:begin noticeHeadGear by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHeadGear draws the settings gear of the head of the notice center, on the metrics of the title bar gear chromeAct: the declared
// icon icon at the named stroke act in the color fg2, and text is its name and its tooltip. It presses the command command with params
// under the element name name.
func (s *Shell) noticeHeadGear(c *ui.Context, name, command, text, icon string, params any) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Size(s.metrics.actW, s.metrics.actH).Shrink(0).Center().Radius(s.step("r-2"))
	color := s.palette.Fg2
	button.Children(func() {
		size := s.metrics.actIcon
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end noticeHeadGear

// generated:begin noticeFilters by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFilters draws the filter row of the notice center above a rule: its filters, a space, the quiet label and switch: a row of no
// element name, and children draws its items.
func (s *Shell) noticeFilters(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Padding(0, float32(s.options.Declared.ChromeNumber("notice-bar-pad-right", "px")), float32(s.options.Declared.ChromeNumber("notice-bar-pad-bottom", "px")), float32(s.options.Declared.ChromeNumber("notice-bar-pad-left", "px"))).FillWidth().AlignItems(ui.Center).Gap(s.metrics.toastGap).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Rule).Children(children)
}

// generated:end noticeFilters

// generated:begin noticeFilter by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFilter draws the filters of the notice center, a radio for each filter with the count of its entries: the box of the role
// radiogroup under the element name name and a radio under the element name choice per choice of options, the one of now checked; item
// tells the radios of one group apart, and press gives the params of the command of a radio with its value. The arrows, Home and End move
// the focus and choose (ui.RadioGroup). A now that is no value and an empty list are reported once, and the group is then disabled with no
// radio checked.
func (s *Shell) noticeFilter(c *ui.Context, name, choice, label, item string, options []RadioChoice, now *string, command string, press func(value string) map[string]any) {
	known := false
	for _, option := range options {
		known = known || now != nil && option.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("noticeFilter: the options are empty")
	} else if failed {
		s.partError("noticeFilter: now " + *now + " is no value of the options")
	}
	off := failed
	group := ui.RadioGroup(s.binder.Name(c, name, item), func() {
		for _, option := range options {
			on := !failed && now != nil && option.Value == *now
			button := s.binder.Press(c, choice, command, item+":"+option.Value, press(option.Value)).Role(ui.RoleRadio).Checked(on).Label(option.Text).Cursor(ui.CursorPointer)
			// A choice of its own field Disabled is drawn disabled as the group is (F1987-17.01).
			dead := off || option.Disabled
			button.Disabled(dead)
			color := s.palette.Muted
			if on {
				button.FontWeight(s.weight("weight-strong"))
				color = s.palette.Fg
			}
			size := s.textCaption()
			button.Row().Height(s.metrics.noticeSegH).Padding(0, float32(s.options.Declared.ChromeNumber("notice-filter-pad-x", "px")), 0, float32(s.options.Declared.ChromeNumber("notice-filter-pad-x", "px"))).AlignItems(ui.Center).FontSize(size).Children(func() {
				if option.Icon != "" {
					ui.Icon(c, s.designIcon(option.Icon)).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(color)
				}
				text := ui.Text(c, option.Text).NoWrap().FontSize(size).TextColor(color)
				if on {
					text.FontWeight(s.weight("weight-strong"))
				}
			})
		}
	}).Row().Shrink(0).Gap(s.metrics.toastGap).AlignItems(ui.Stretch)
	if label != "" {
		group.Label(label)
	}
}

// generated:end noticeFilter

// generated:begin noticeCardLine by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardLine draws the status line of a card that shows its newest notice: its mark, its title, its text, its first action and its
// close control, tinted in the tone of a warning or an error as the element name labelled by label of the item item: a row, and children
// draws its items. It returns the row, which its caller places.
func (s *Shell) noticeCardLine(c *ui.Context, name, item, label string, children func(), tone string) ui.Element {
	tone = s.choiceOr("noticeCardLine", "tone", tone, "plain", "plain", "warning", "error")
	row := ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.noticeLineH).Shrink(0).Padding(0, s.metrics.noticeLineGap, 0, s.metrics.noticeLineGap).FillWidth().AlignItems(ui.Center).Gap(s.metrics.noticeLineGap).Clip().Role(ui.RoleStatus).Label(label)
	if tone == "warning" {
		row.Background(faded(s.palette.Warn, s.chromePercent("notice-tone-mix")))
	}
	if tone == "error" {
		row.Background(faded(s.palette.No, s.chromePercent("notice-tone-mix")))
	}
	return row.Children(children)
}

// generated:end noticeCardLine

// fontStack is the stack of the font id of the font catalog, which the build holds: the font mono-system of a spec look is the
// --font-mono of the page, whatever font the settings choose.
func (s *Shell) fontStack(id string) string {
	stack, ok := s.settings.Catalog.FontStack(id)
	if !ok {
		panic("the font " + id + " has no stack in the catalog")
	}
	return stack
}

// generated:begin noticeProgressBar by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeProgressBar draws the progress bar of a progress entry, filled by the share fraction of 0 to 1, or empty while fraction is nil, and
// returns it.
func (s *Shell) noticeProgressBar(c *ui.Context, fraction *float64) ui.Element {
	height, radius := s.step("u-2"), s.step("u-1")
	bar := ui.Row(c).FillWidth().Margin(float32(s.options.Declared.ChromeNumber("notice-act-top", "px")), 0, 0, 0).Height(height).Radius(radius).Background(s.palette.Line2).Role(ui.RoleProgress)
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

// generated:end noticeProgressBar
// generated:begin noticeMeta by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeMeta draws meta row of an entry under its text: the source chip (gpuikit also the actions): a row of no element name, and children
// draws its items.
func (s *Shell) noticeMeta(c *ui.Context, children func()) {
	ui.Row(c).Margin(float32(s.options.Declared.ChromeNumber("notice-meta-top", "px")), 0, 0, 0).AlignItems(ui.Center).Gap(float32(s.options.Declared.ChromeNumber("notice-meta-gap", "px"))).Children(children)
}

// generated:end noticeMeta
// generated:begin noticeEntryActions by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryActions draws row of the action buttons of an entry: a row of no element name, and children draws its items.
func (s *Shell) noticeEntryActions(c *ui.Context, children func()) {
	ui.Row(c).Margin(float32(s.options.Declared.ChromeNumber("notice-act-top", "px")), 0, 0, 0).Gap(float32(s.options.Declared.ChromeNumber("notice-act-gap", "px"))).Children(children)
}

// generated:end noticeEntryActions
// generated:begin noticeSide by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeSide draws side column of an entry: time above the close control: a row of no element name, and children draws its items.
func (s *Shell) noticeSide(c *ui.Context, children func()) {
	ui.Column(c).AlignItems(ui.End).Gap(s.metrics.toastGap).Children(children)
}

// generated:end noticeSide
// generated:begin noticeCardClose by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardClose draws close control of a card notice line, showing text in the color muted. It presses the command command with params
// under the element name name.
func (s *Shell) noticeCardClose(c *ui.Context, name, command, text string, params any) ui.Element {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).Padding(0, 0, 0, 0).Font(s.fontToken("font")).FontSize(float32(s.settings.Value("size").(float64))).FixedLineHeight(lineBox(float32(s.settings.Value("size").(float64)), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(float32(s.settings.Value("size").(float64)) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Muted)
	})
	return button
}

// generated:end noticeCardClose

// generated:begin noticePanel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticePanel draws the panel of the notice center: a popover under the bell or a drawer at the right edge below the title bar, which
// scrolls its head, filters, groups and foot as the element name labelled by label: a row, and children draws its items. It returns the
// row, which its caller places.
func (s *Shell) noticePanel(c *ui.Context, name, label string, children func(), below, room float32, style string) ui.Element {
	style = s.choiceOr("noticePanel", "style", style, "popover", "popover", "drawer")
	row := ui.Scroll(s.binder.Name(c, name, "")).Width(s.metrics.noticeCenterW).Background(s.palette.Card).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Line2).Radius(s.metrics.noticeRadius).Shadow(0, s.metrics.noticeShadowY, s.metrics.noticeShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("notice-shadow-alpha", "")))).Absolute().Top(below).ZIndex(191).Role(ui.RoleGroup).Label(label)
	if style == "drawer" {
		row.Radius(0).Shadow(s.metrics.noticeDrawerShadowX, s.metrics.noticeDrawerShadowY, s.metrics.noticeDrawerShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("notice-drawer-shadow-alpha", ""))))
	}
	if style == "drawer" {
		row.Height(room).Right(0)
	} else {
		row.Right(s.metrics.toastRight).MaxHeight(min(s.metrics.noticeCenterMaxH, room))
	}
	return row.Children(children)
}

// generated:end noticePanel

// generated:begin noticeEntry by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntry draws one entry of the notice center, one press target: its mark, its body and its side column under a rule, on bg while it
// is shown as the element name labelled by label of the item item: a row, and children draws its items.
func (s *Shell) noticeEntry(c *ui.Context, name, item, label string, steps []PressStep, children func(), shown, reveal bool) {
	row := s.binder.PressAll(c, name, item, steps...).Grid().ColumnTracks(ui.Fixed(float32(s.options.Declared.ChromeNumber("notice-item-grid", "px"))), ui.Fr(1), ui.FitContent()).Padding(float32(s.options.Declared.ChromeNumber("notice-item-pad-top", "px")), float32(s.options.Declared.ChromeNumber("notice-item-pad-right", "px")), float32(s.options.Declared.ChromeNumber("notice-item-pad-bottom", "px")), float32(s.options.Declared.ChromeNumber("notice-item-pad-left", "px"))).FillWidth().AlignItems(ui.Start).Gap(s.metrics.toastGap).BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Rule).Clip().Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).ShowChildren()
	if shown {
		row.Background(s.palette.Bg)
	}
	s.partFocus(row, row.FocusVisible(), 0)
	if reveal {
		row.ScrollIntoView()
	}
	row.Children(children)
}

// generated:end noticeEntry

// noticeRingPeriod is the time of one turn of the notice ring, the chrome metric spinner-turn, as on the page and in gpuikit.
func (s *Shell) noticeRingPeriod() time.Duration {
	return s.metrics.spinnerTurn
}

// noticeKindColor is the color of a kind's icon: the error token for an error, the rail accent for info and progress
// (docs/spec/notifications.md#notices).
func (s *Shell) noticeKindColor(kind string) ui.Color {
	switch kind {
	case "error":
		return s.palette.No
	case "success":
		return s.palette.Ok
	case "warning":
		return s.palette.Warn
	case "info", "progress":
		return s.palette.Rail
	}
	return s.palette.Muted
}
