package workbench

import "github.com/egoist/mygo/ui"

// The components of the notice center and of the notice mark of a tab (F1290-13). Each one draws one object of the center, and the page
// functions of notice_center_draw.go and tab_notifications.go compose them. The metrics and colors of the shell are read here.

// noticeScroll draws the scroll area of the center, which holds its head, filters, groups and foot.
func noticeScroll(c *ui.Context, s *Shell, children func()) {
	ui.Scroll(c).Fill().Column().Children(children)
}

// noticeEntryBox draws the box that holds an entry and its icon, which stands over the entry as its sibling.
func noticeEntryBox(c *ui.Context, children func()) {
	ui.Box(c).FillWidth().Children(children)
}

// noticeIconRoom draws the room of the icon of an entry, which the icon overlays.
func noticeIconRoom(c *ui.Context, s *Shell) {
	ui.Box(c).Size(s.metrics.noticeGlyph, 0).Shrink(0)
}

// generated:begin noticeHeading by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHeading draws the title of the head of the notice center in one line, showing text in the color fg. A nonempty name exposes the
// item as the element of that name, whose text the commands read.
func (s *Shell) noticeHeading(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().FontSize(s.metrics.noticeTitleSize).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", ""))).TextColor(s.palette.Fg)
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
	ui.Text(at, text).SingleLine().FontSize(s.textCaption()).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", ""))).TextColor(s.palette.Fg3)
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
	ui.Text(at, text).Wrap().FontSize(s.textSmall()).FontWeight(s.weight("weight-strong")).TextColor(s.palette.Fg)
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
	ui.Text(at, text).Wrap().FontSize(s.textSmall()).TextColor(s.palette.Fg2)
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
	ui.Text(at, text).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.metrics.noticeSrcSize).TextColor(s.palette.Fg3)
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
		ui.Text(c, text).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.metrics.noticeSrcSize).TextColor(s.palette.Fg2)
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
	ui.Text(at, text).Wrap().FontSize(s.textCaption()).TextColor(s.palette.Muted)
}

// generated:end noticeFootText

// generated:begin noticeEmptyText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEmptyText draws the text of the empty state of the notice center in one line, showing text in the color muted. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeEmptyText(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().FontSize(s.textCaption()).TextColor(s.palette.Muted)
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
	ui.Text(at, text).SingleLine().FontSize(s.textCaption()).TextColor(s.palette.Fg2)
}

// generated:end noticeQuietLabel

// generated:begin noticeFilters by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFilters draws the filter row of the notice center: the filters, a space, the label and the switch 조용히, over a rule: a row of no
// element name, and items draws its items. It returns the row, which its caller places.
func (s *Shell) noticeFilters(c *ui.Context, items func()) ui.Element {
	return ui.Row(c).Padding(0, s.step("u-6"), s.metrics.noticePadY, s.metrics.noticePadX).AlignItems(ui.Center).Gap(s.metrics.toastGap).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Rule).Children(items)
}

// generated:end noticeFilters

// generated:begin noticeFilterGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFilterGroup draws the filters of the notice center, a text radio per filter with its count: the box of the role radiogroup under
// the element name name and a radio under the element name choice per choice of options, the one of now checked; item tells the radios of
// one group apart, and press gives the params of the command of a radio with its value. The arrows, Home and End move the focus and choose
// (ui.RadioGroup). A now that is no value and an empty list are reported once, and the group is then disabled with no radio checked.
func (s *Shell) noticeFilterGroup(c *ui.Context, name, choice, label, item string, options []RadioChoice, now *string, command string, press func(value string) map[string]any) {
	known := false
	for _, option := range options {
		known = known || now != nil && option.Value == *now
	}
	failed := len(options) == 0 || now != nil && !known
	if len(options) == 0 {
		s.partError("noticeFilterGroup: the options are empty")
	} else if failed {
		s.partError("noticeFilterGroup: now " + *now + " is no value of the options")
	}
	off := failed
	group := ui.RadioGroup(s.binder.Name(c, name, item), func() {
		for _, option := range options {
			on := !failed && now != nil && option.Value == *now
			button := s.binder.Press(c, choice, command, item+":"+option.Value, press(option.Value)).Role(ui.RoleRadio).Checked(on).Label(option.Text).Cursor(ui.CursorPointer)
			button.Disabled(off)
			color := s.palette.Muted
			if on {
				color = s.palette.Fg
			}
			weight := s.weight("weight-regular")
			if on {
				weight = s.weight("weight-strong")
			}
			size := s.textCaption()
			button.Row().Padding(0, s.metrics.noticeFilterPadX, 0, s.metrics.noticeFilterPadX).AlignItems(ui.Center).FontSize(size).FontWeight(weight).Children(func() {
				if option.Icon != "" {
					ui.Icon(c, s.designIcon(option.Icon)).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(color)
				}
				text := ui.Text(c, option.Text).NoWrap().FontSize(size).TextColor(color)
				if on {
					text.FontWeight(s.weight("weight-strong"))
				}
			})
		}
	}).Row().Shrink(0).Height(s.metrics.noticeSegH).Gap(s.metrics.toastGap).Padding(0, 0, 0, 0).AlignItems(ui.Stretch)
	if label != "" {
		group.Label(label)
	}
}

// generated:end noticeFilterGroup

// generated:begin noticeUnreadDot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeUnreadDot draws the unread dot at the left of an unread entry, in the tone of kind, and returns it.
func (s *Shell) noticeUnreadDot(c *ui.Context, kind string) ui.Element {
	fill := s.palette.Rail
	switch kind {
	case "error":
		fill = s.palette.No
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)
}

// generated:end noticeUnreadDot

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

// generated:end noticeProgressBar

// generated:begin noticeHead by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHead draws the head of the notice center: its title, a space and its buttons: a row of no element name, and items draws its items.
// It returns the row, which its caller places.
func (s *Shell) noticeHead(c *ui.Context, items func()) ui.Element {
	return ui.Row(c).Padding(s.metrics.noticePadY, s.step("u-4"), s.step("u-4"), s.metrics.noticePadX).AlignItems(ui.Center).Gap(s.metrics.toastGap).Children(items)
}

// generated:end noticeHead

// generated:begin noticeSpacer by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeSpacer draws the flexible space that moves the items after it to the end of a row of the notice center.
func noticeSpacer(c *ui.Context) {
	ui.Row(c).Grow(1).Children(func() {})
}

// generated:end noticeSpacer

// generated:begin noticeGroupLabel by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeGroupLabel draws the label row of a group of the notice center: its name and its clear button at the two ends: a row of no element
// name, and items draws its items. It returns the row, which its caller places.
func (s *Shell) noticeGroupLabel(c *ui.Context, items func()) ui.Element {
	return ui.Row(c).Padding(s.metrics.noticePadY, s.metrics.noticePadX, s.step("u-2"), s.metrics.noticePadX).AlignItems(ui.Center).Justify(ui.SpaceBetween).Children(items)
}

// generated:end noticeGroupLabel

// generated:begin noticeMeta by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeMeta draws the row under the text of an entry that holds its source chip: a row of no element name, and items draws its items. It
// returns the row, which its caller places.
func (s *Shell) noticeMeta(c *ui.Context, items func()) ui.Element {
	return ui.Row(c).Padding(s.metrics.noticeMetaTop, 0, 0, 0).AlignItems(ui.Center).Gap(s.metrics.noticeMetaGap).Children(items)
}

// generated:end noticeMeta

// generated:begin noticeEntryActions by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryActions draws the row of the actions of an entry of the notice center: a row of no element name, and items draws its items. It
// returns the row, which its caller places.
func (s *Shell) noticeEntryActions(c *ui.Context, items func()) ui.Element {
	return ui.Row(c).Padding(s.metrics.noticeActTop, 0, 0, 0).Gap(s.metrics.noticeActGap).Children(items)
}

// generated:end noticeEntryActions

// generated:begin noticeSide by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeSide draws the side column of an entry: its time above its close control at its end: a row of no element name, and items draws its
// items.
func (s *Shell) noticeSide(c *ui.Context, items func()) {
	ui.Column(c).Shrink(0).AlignItems(ui.End).Gap(s.metrics.toastGap).Children(items)
}

// generated:end noticeSide

// generated:begin noticeEmpty by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEmpty draws the empty state of the list of the notice center: its mark above its text: a row of no element name, and items draws
// its items. It returns the row, which its caller places.
func (s *Shell) noticeEmpty(c *ui.Context, items func()) ui.Element {
	return ui.Column(c).Padding(s.metrics.noticeEmptyPadY, s.metrics.noticeEmptyPadX, s.metrics.noticeEmptyPadY, s.metrics.noticeEmptyPadX).AlignItems(ui.Center).Gap(s.metrics.toastGap).Children(items)
}

// generated:end noticeEmpty

// generated:begin noticeEmptyMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEmptyMark draws the mark of the empty state of the notice center, drawing the declared icon icon in muted, and returns it.
func (s *Shell) noticeEmptyMark(c *ui.Context, icon string) ui.Element {
	color := s.palette.Muted
	size := s.metrics.noticeGlyph
	mark := ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).Shrink(0).TextColor(color)
	return mark
}

// generated:end noticeEmptyMark

// generated:begin noticeFoot by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeFoot draws the foot of the notice center: its text and its clear-all button at the two ends, under a rule: a row of no element
// name, and items draws its items. It returns the row, which its caller places.
func (s *Shell) noticeFoot(c *ui.Context, items func()) ui.Element {
	return ui.Row(c).Padding(s.step("u-4"), s.metrics.noticePadX, s.step("u-4"), s.metrics.noticePadX).AlignItems(ui.Center).Justify(ui.SpaceBetween).Gap(s.metrics.toastGap).BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Rule).Children(items)
}

// generated:end noticeFoot

// generated:begin noticeClearButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeClearButton draws the button that clears a group of the notice center, in the caption of its label, showing text in the color fg3.
// It presses the command command with params under the element name name.
func (s *Shell) noticeClearButton(c *ui.Context, name, command, text, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption()).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", "")))
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().FontSize(s.textCaption()).FontWeight(int(s.options.Declared.ChromeNumber("notice-title-weight", ""))).TextColor(s.palette.Fg3)
	})
}

// generated:end noticeClearButton

// generated:begin noticeClearAllButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeClearAllButton draws the button of the foot of the notice center that clears every entry, showing text in the color rail. It
// presses the command command with params under the element name name.
func (s *Shell) noticeClearAllButton(c *ui.Context, name, command, text string, params any) {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption())
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().FontSize(s.textCaption()).TextColor(s.palette.Rail)
	})
}

// generated:end noticeClearAllButton

// generated:begin noticeHeadButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeHeadButton draws an icon button of the head of the notice center, read all or close: the declared icon icon at the named stroke
// icon in the color fg2, and text is its name and its tooltip. It presses the command command with params under the element name name.
func (s *Shell) noticeHeadButton(c *ui.Context, name, command, text, icon string, params any, disabled bool) {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false)
	s.partFocus(button, button.FocusVisible(), s.metrics.noticeRadiusSm)
	button.Size(s.metrics.noticeIconBox, s.metrics.noticeIconBox).Shrink(0).Center().Radius(s.metrics.noticeRadiusSm)
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html:181
	// .c-btn.ghost:hover).
	if button.Hovered() && !disabled {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	if disabled {
		button.Opacity(s.step("alpha-4")).Cursor(ui.CursorNotAllowed)
	}
	button.Children(func() {
		size := s.metrics.noticeGlyph
		ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).TextColor(color)
	})
}

// generated:end noticeHeadButton

// generated:begin noticeSettingsButton by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeSettingsButton draws the gear of the head of the notice center, the settings icon at the size and stroke of the title bar gear,
// which opens the settings of the notices: the declared icon icon at the named stroke act in the color fg2, and text is its name and its
// tooltip. It presses the command command with params under the element name name.
func (s *Shell) noticeSettingsButton(c *ui.Context, name, command, text, icon string, params any) {
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.metrics.noticeRadiusSm)
	button.Size(s.metrics.noticeIconBox, s.metrics.noticeIconBox).Shrink(0).Center().Radius(s.metrics.noticeRadiusSm)
	color := s.palette.Fg2
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html:181
	// .c-btn.ghost:hover).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.actIcon
		ui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)
	})
}

// generated:end noticeSettingsButton

// generated:begin noticeRemove by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeRemove draws the close control of an entry of the notice center, which runs core.notices.close: the declared icon icon at the named
// stroke icon in the color muted, and text is its name and its tooltip. It presses the command command with params under the element name
// name.
func (s *Shell) noticeRemove(c *ui.Context, name, command, text, icon, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Size(s.metrics.noticeGlyph, s.metrics.noticeGlyph).Shrink(0).Center()
	color := s.palette.Muted
	// The hover draws the icon in the token fg (docs/design/settings-projects-plugins.html:181 .c-btn.ghost:hover).
	if button.Hovered() {
		color = s.palette.Fg
	}
	button.Children(func() {
		size := s.metrics.noticeGlyph
		ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).TextColor(color)
	})
}

// generated:end noticeRemove

// generated:begin noticeEntryMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryMark draws the mark of the kind of an entry of the notice center, in the column before its body, drawing the declared icon
// icon in the tone of kind, which turns while turning is set and the motion is not reduced, and returns it.
func (s *Shell) noticeEntryMark(c *ui.Context, icon, kind string, turning bool) ui.Element {
	color := s.palette.Focus
	switch kind {
	case "success":
		color = s.palette.Ok
	case "warning":
		color = s.palette.Warn
	case "error":
		color = s.palette.No
	}
	size := s.metrics.noticeGlyph
	mark := ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).Shrink(0).TextColor(color)
	if turning && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		mark.Rotate(mark.Loop("noticeEntryMark-turn", s.metrics.spinnerTurn, ui.Linear) * 360)
	}
	return mark
}

// generated:end noticeEntryMark

// generated:begin noticeGroup by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeGroup draws a group of the notice center: its label row above its entries: a row of no element name, and items draws its items. It
// returns the row, which its caller places.
func (s *Shell) noticeGroup(c *ui.Context, items func()) ui.Element {
	return ui.Column(c).Children(items)
}

// generated:end noticeGroup

// generated:begin noticeEntryBody by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeEntryBody draws the body of an entry of the notice center: its title, text, progress, meta row and actions, in the free width of
// the entry: a row of no element name, and items draws its items.
func (s *Shell) noticeEntryBody(c *ui.Context, items func()) {
	ui.Column(c).Grow(1).Shrink(1).MinWidth(0).Children(items)
}

// generated:end noticeEntryBody

// generated:begin noticeCardMark by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardMark draws the mark of the kind of the status line of a card notice, the icon of the kind at its start, drawing the declared
// icon icon in the tone of kind, which turns while turning is set and the motion is not reduced, and returns it.
func (s *Shell) noticeCardMark(c *ui.Context, icon, kind string, turning bool) ui.Element {
	color := s.palette.Focus
	switch kind {
	case "success":
		color = s.palette.Ok
	case "warning":
		color = s.palette.Warn
	case "error":
		color = s.palette.No
	}
	size := s.metrics.noticeGlyph
	mark := ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).Shrink(0).TextColor(color)
	if turning && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		mark.Rotate(mark.Loop("noticeCardMark-turn", s.metrics.spinnerTurn, ui.Linear) * 360)
	}
	return mark
}

// generated:end noticeCardMark

// generated:begin noticeCardTitle by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardTitle draws the tab name and the title of the status line of a card notice, cut with an ellipsis, showing text in the color fg.
// A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeCardTitle(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.textCaption()).TextColor(s.palette.Fg)
}

// generated:end noticeCardTitle

// generated:begin noticeCardText by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardText draws the text of the status line of a card notice, cut with an ellipsis, showing text in the color muted. A nonempty name
// exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeCardText(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.textCaption()).TextColor(s.palette.Muted)
}

// generated:end noticeCardText

// generated:begin noticeCardSeparator by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardSeparator draws the middot between two parts of the status line of a card notice, showing text in the color muted. A nonempty
// name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) noticeCardSeparator(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().FontSize(s.textCaption()).TextColor(s.palette.Muted)
}

// generated:end noticeCardSeparator

// generated:begin noticeCardAction by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardAction draws the first action of the status line of a card notice, in brackets, showing text in the color focus. It presses the
// command command with params under the element name name.
func (s *Shell) noticeCardAction(c *ui.Context, name, command, text, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption())
	s.partFocus(button, button.FocusVisible(), 0)
	button.Children(func() {
		ui.Text(c, text).SingleLine().FontSize(s.textCaption()).TextColor(s.palette.Focus)
	})
}

// generated:end noticeCardAction

// generated:begin noticeCardClose by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardClose draws the close control of the status line of a card notice, which runs core.notices.close: the declared icon icon at the
// named stroke icon in the color muted, and text is its name and its tooltip. It presses the command command with params under the element
// name name.
func (s *Shell) noticeCardClose(c *ui.Context, name, command, text, icon, item string, params any) {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), 0)
	button.Size(s.metrics.noticeGlyph, s.metrics.noticeGlyph).Shrink(0).Center()
	color := s.palette.Muted
	// The hover draws the icon in the token fg (docs/design/settings-projects-plugins.html:181 .c-btn.ghost:hover).
	if button.Hovered() {
		color = s.palette.Fg
	}
	button.Children(func() {
		size := s.metrics.noticeGlyph
		ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).TextColor(color)
	})
}

// generated:end noticeCardClose

// generated:begin noticeCardLine by scripts/generate-components.mjs from docs/spec/components/notice.json; edit the spec, not this block

// noticeCardLine draws the status line of a card that shows its newest notice, `● <title> · <text> · [<action>] · ×`, keyed by its card, in
// the free width of the status row of the card, cut at its end, in the light tone of a warning or an error as the element name keyed by
// card of the role alert while kind is error and status otherwise, labelled by label: a row in the tone of kind, no fill for another value,
// and items draws its items.
func (s *Shell) noticeCardLine(c *ui.Context, name, card, label, kind string, items func()) {
	row := ui.Row(s.binder.Name(c, name, card)).Height(s.metrics.noticeLineH).Grow(1).Shrink(1).MinWidth(0).Padding(0, s.metrics.noticeLineGap, 0, s.metrics.noticeLineGap).AlignItems(ui.Center).Gap(s.metrics.noticeLineGap).Clip().Role(ui.RoleStatus).Label(label)
	switch kind {
	case "warning":
		row.Background(faded(s.palette.Warn, s.chromePercent("notice-tone-mix")))
	case "error":
		row.Background(faded(s.palette.No, s.chromePercent("notice-tone-mix")))
	}
	if kind == "error" {
		row.Role(ui.RoleAlert)
	}
	row.Children(items)
}

// generated:end noticeCardLine

// noticePanel draws the panel of the center, which holds its children: a drawer at the right edge with the full body height, or a
// popover over the toasts with at most notice-center-max-h. top is the height of the title bar and body the height below it.
func noticePanel(c *ui.Context, s *Shell, drawer bool, top, body float32, children func()) {
	m := s.metrics
	panel := s.exposedBox(c, "core.notices.panel", "", "").Absolute().Top(top).Background(s.palette.Card).Radius(m.noticeRadius)
	if drawer {
		panel.Right(0).Size(m.noticeCenterW, body).Shadow(m.noticeDrawerShadowX, m.noticeDrawerShadowY, m.noticeDrawerShadowBlur, 0, ui.RGBA(0, 0, 0, m.noticeDrawerShadowAlpha))
	} else {
		panel.Right(m.toastRight).Size(m.noticeCenterW, min(m.noticeCenterMaxH, body)).Shadow(0, m.noticeShadowY, m.noticeShadowBlur, 0, ui.RGBA(0, 0, 0, m.noticeShadowAlpha))
	}
	// The panel draws its border of the border width in line2 inside its box (.notice-center).
	panel.Border(s.palette.BorderWidth, s.palette.Line2).Role(ui.RoleGroup).Label("알림").Children(children)
}

// noticeEntry draws the press target of an entry as a row with the padding of an entry, and marks the shown entry with the background.
func noticeEntry(c *ui.Context, s *Shell, entry ui.Element, shown bool, children func()) {
	m := s.metrics
	if shown {
		entry.Background(s.palette.Bg)
	}
	pad := m.noticeItemPad
	// An entry stands below a line of the border width in rule (.notice-center__entry).
	entry.FillWidth().Row().AlignItems(ui.Start).Gap(m.toastGap).Padding(pad[0], pad[1], pad[2], pad[3]).
		BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.Rule).Children(children)
}

// noticeGlyph is the declared icon of a kind at the named stroke icon. A kind without a declared icon is reported as an error and draws
// no icon: the box of the info icon without its elements.
func (s *Shell) noticeGlyph(kind string) *ui.SVG {
	name, err := noticeGlyphName(kind, s.options.Declared.Icons)
	if err != nil {
		s.fail(err)
		return s.parsedIcon(s.iconDocument("notice-info", "icon", ""))
	}
	return s.declaredIcon(name, "icon")
}

// noticeKindColor is the color of a kind's icon: the error token for an error, the accent for info and progress.
func (s *Shell) noticeKindColor(kind string) ui.Color {
	switch kind {
	case "error":
		return s.palette.No
	case "success":
		return s.palette.Ok
	case "warning":
		return s.palette.Warn
	case "info", "progress":
		return s.palette.Focus
	}
	return s.palette.Muted
}
