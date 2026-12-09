// The room components of the mygo workbench (F1987-6.82): the parts of the room of the clubhouse plugin, which is a bundled plugin, so the
// workbench draws them from code that scripts/generate-components.mjs writes from docs/spec/components/room.json, as the page does.
package workbench

import "github.com/egoist/mygo/ui"

// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomStateDot draws the state dot of a member row: work while the room waits for its answer, wait while its program asks, idle while its
// session is open, none without an open session, in the tone of state, and returns it.
func (s *Shell) roomStateDot(c *ui.Context, state string) ui.Element {
	fill, ring := s.palette.Edge, ui.Transparent
	switch state {
	case "work":
		fill, ring = s.palette.Rail, ui.Transparent
	case "wait":
		fill, ring = s.palette.Warn, ui.Transparent
	case "idle":
		fill, ring = s.palette.Edge, ui.Transparent
	case "none":
		fill, ring = ui.Transparent, s.palette.Muted
	}
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter/2).Shrink(0).Background(fill).Border(s.palette.BorderWidth, ring)
}

// generated:end roomStateDot
// generated:begin roomBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomBubble draws a line of a member in the conversation: the sender, the body and the meta line in a column at most the bubble ratio of
// the lines wide, at the start: a row of no element name, and items draws its items.
func (s *Shell) roomBubble(c *ui.Context, items func()) {
	ui.Column(c).MaxWidthPercent(100 * s.step("ratio-bubble")).AlignSelf(ui.Start).Children(items)
}

// generated:end roomBubble

// generated:begin roomOwnerBubble by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomOwnerBubble draws a line of the owner in the conversation: the sender, the body and the meta line in a column at most the bubble
// ratio of the lines wide, at the end: a row of no element name, and items draws its items.
func (s *Shell) roomOwnerBubble(c *ui.Context, items func()) {
	ui.Column(c).MaxWidthPercent(100 * s.step("ratio-bubble")).AlignSelf(ui.End).Children(items)
}

// generated:end roomOwnerBubble

// generated:begin roomMention by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// owner is the flag of its holder, which the caller passes; nothing is inherited.
// roomMention draws an @name inside a bubble body, in the rail color, and in the text color of the owner bubble that holds it, showing text
// in the color rail. It is no element.
func (s *Shell) roomMention(c *ui.Context, text string, owner bool) {
	color := s.palette.Rail
	if owner {
		color = s.palette.AccFg
	}
	ui.Text(c, text).FontWeight(s.weight("weight-strong")).TextColor(color)
}

// generated:end roomMention

// generated:begin roomHead by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomHead draws the head band of the room view: the group name, the summary Badges, then resume and stop at the end; below the room head
// width it stacks them as the element name, which is also its label: a row of the size width by height whose top line has the width
// undefined, and items draws its items.
func (s *Shell) roomHead(c *ui.Context, name string, items func()) {
	row := ui.Row(s.binder.Name(c, name, "")).Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6")).AlignItems(ui.Center).Gap(s.step("u-4")).Role(ui.RoleGroup).Label(name)
	width := row.LayoutBounds().W
	if width > 0 && width < s.step("bp-room-head") {
		row.Column().Gap(s.step("u-3"))
	}
	row.Draw(func(_ *ui.Painter, box ui.Rect) {
		for _, step := range []float32{s.step("bp-room-head")} {
			if (width > 0 && width < step) != (box.W > 0 && box.W < step) {
				c.Invalidate()
				return
			}
		}
	})
	row.Children(items)
}

// generated:end roomHead

// generated:begin roomUnseenPill by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomUnseenPill draws the row of the pill over the bottom of the lines that counts the lines unseen while the person reads above: a row of
// no element name, and items draws its items.
func (s *Shell) roomUnseenPill(c *ui.Context, items func()) {
	ui.Row(c).Absolute().Left(s.step("u-4")).Right(s.step("u-4")).Bottom(s.step("u-4")).Justify(ui.Center).PassThrough().Children(items)
}

// generated:end roomUnseenPill

// generated:begin roomComposer by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block

// roomComposer draws the multi-line input of the room composer, which lists the names to mention above itself while the person types @, a
// text input of value in the color fg. It is the element name; the caller keeps value and reads the field that it returns.
func (s *Shell) roomComposer(c *ui.Context, name string, value *string, people []RadioChoice, person string, choose func(value string), hint string) ui.Element {
	field := s.binder.Bound(ui.TextAreaBase(c, value).Lines(1, 6), name)
	field.FontSize(s.step("size-base")).TextColor(s.palette.Fg).PlaceholderColor(s.palette.Muted).Background(s.palette.Bg).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.step("r-2")).Placeholder(hint)
	s.partFocus(field, field.Focused(), s.step("r-2"))
	// The choices of people show above the field while it holds the focus; Escape or a press outside hides them until they change, and a
	// choice runs choose.
	at := ui.Local(field, "suggestAt", func() int { return 0 })
	hidden := ui.Local(field, "suggestHidden", func() string { return "" })
	key := ""
	for _, choice := range people {
		key += choice.Value + "\x00"
	}
	if *hidden != key {
		*hidden = ""
	}
	if *at >= len(people) {
		*at = 0
	}
	shown := field.Focused() && len(people) > 0 && *hidden == ""
	open := shown
	chosen := -1
	if shown {
		if field.Shortcut(0, ui.KeyDown) {
			*at = (*at + 1) % len(people)
		} else if field.Shortcut(0, ui.KeyUp) {
			*at = (*at + len(people) - 1) % len(people)
		} else if field.Shortcut(0, ui.KeyEnter) {
			chosen = *at
		} else if field.Shortcut(0, ui.KeyEscape) {
			open = false
		}
	}
	ui.PopoverBase(c, field, &open, func(panel ui.Element) {
		panel.AttachTo(field, ui.AnchorTopStart, ui.AnchorBottomStart).AttachEdgeMargin(0).Margin(0, 0, s.step("u-2"), 0).Padding(s.step("u-2"), s.step("u-2"), s.step("u-2"), s.step("u-2")).Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.step("r-2"))
		// The choices past the most height of the list scroll.
		ui.Scroll(c).FillWidth().MaxHeight(s.step("u-32") - s.step("u-2") - s.step("u-2") - 2*s.palette.BorderWidth).Children(func() {
			for index, choice := range people {
				row := s.binder.Bound(ui.Row(c), person).Role(ui.RoleOption).Height(s.step("u-12")).Padding(0, s.step("u-4"), 0, s.step("u-4")).Radius(s.step("r-1")).AlignItems(ui.Center).Cursor(ui.CursorPointer)
				if row.Hovered() {
					*at = index
				}
				if index == *at {
					row.Background(s.palette.Bg4)
				}
				if row.Clicked() {
					chosen = index
				}
				row.Children(func() {
					ui.Text(c, choice.Text).SingleLine().FontSize(s.step("size-base")).TextColor(s.palette.Fg)
				})
			}
		})
	})
	// A choice, Escape and a press outside hide the list until the choices change.
	if chosen >= 0 || shown && !open {
		*hidden = key
	}
	if chosen >= 0 {
		choose(people[chosen].Value)
	}
	return field
}

// generated:end roomComposer
