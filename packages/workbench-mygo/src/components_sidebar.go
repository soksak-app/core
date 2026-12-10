// The components of the sidebars of the mygo workbench (F1290-14). Each name is the name of the web component in
// packages/workbench/components-sidebar.js, and each component draws one visible object with the builder chain.

package workbench

import (
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// cardSurface draws the surface of the card id in its rectangle: it clips its content and takes the input of the card.
func (s *Shell) cardSurface(c *ui.Context, id string, rect layout.Rect, inset float32, children func()) {
	ui.Box(s.binder.Name(c, "core.card", id)).Role(ui.RoleGroup).Label(id).Absolute().Left(float32(rect.X)+inset).Top(float32(rect.Y)+inset).
		Size(float32(rect.W), float32(rect.H)).Background(s.palette.Card).Border(s.palette.CardBorder(), s.palette.Edge).Radius(s.palette.CardRadius()).
		ObserveInput(s.placeInput(CardScope(id))).Clip().Column().Children(children)
}

// sidebarContent draws the box in which the frame of a sidebar is drawn.
func sidebarContent(c *ui.Context, box layout.Rect, children func()) {
	ui.Box(c).Size(float32(box.W), float32(box.H)).Children(children)
}

// sideToggleIcon draws the panel icon of a side in the header control of the side, in color.
func (s *Shell) sideToggleIcon(c *ui.Context, side layout.Side, color ui.Color) {
	ui.Icon(c, s.panelIcon(side)).Size(s.metrics.cardIcon, s.metrics.cardIcon).TextColor(color)
}

// sidebarEdgeButton draws the plus icon and the side name of the button of a hidden side's edge (design: .edge, docs/design/settings-projects-plugins.html,
// line 1311). A left or right edge stacks the characters of the name one per line (vertical-rl); a top or bottom edge reads across.
func (s *Shell) sidebarEdgeButton(c *ui.Context, button ui.Element, label string, vertical bool) {
	color := s.sidebarEdgeLabelColor(button.Hovered())
	icon := func() {
		ui.Icon(c, s.designIcon("plus")).Size(s.metrics.cardIcon, s.metrics.cardIcon).Shrink(0).TextColor(color)
	}
	font := s.frameFont(s.textCaption())
	if !vertical {
		ui.Row(c).AlignItems(ui.Center).Gap(s.frameLength(s.metrics.chromeGap)).Children(func() {
			icon()
			ui.Text(c, label).SingleLine().FontSize(font).TextColor(color)
		})
		return
	}
	ui.Column(c).AlignItems(ui.Center).Gap(s.frameLength(s.metrics.chromeGap)).Children(func() {
		icon()
		for _, r := range label {
			ui.Text(c, string(r)).SingleLine().FontSize(font).TextColor(color)
		}
	})
}

// sidebarEdgeLabelColor is the color of the label of the edge button: fg3 at rest and fg when the button is hovered, as the design's
// .edge draws it (docs/design/settings-projects-plugins.html, line 72 and its :hover rule).
func (s *Shell) sidebarEdgeLabelColor(hovered bool) ui.Color {
	if hovered {
		return s.palette.Fg
	}
	return s.palette.Fg3
}

// styleSidebarEdgeButton gives the button of a hidden sidebar edge its look as the design's .edge draws it (docs/design/settings-projects-plugins.html, lines
// 77 to 81): the card background and the line2 border while the content area is hovered, and the focus border with the accent-soft
// background while the button itself is hovered.
func (s *Shell) styleSidebarEdgeButton(button ui.Element) {
	border, background := s.palette.Line2, s.palette.Card
	if button.Hovered() {
		border, background = s.palette.Focus, s.palette.AccSoft
	}
	button.Border(s.palette.BorderWidth, border).Radius(s.radiusSmall()).Background(background).Padding(s.frameLength(s.metrics.chromeGap))
}

// sidebarWhole draws the whole of a sidebar at its size, clipped to it.
func sidebarWhole(c *ui.Context, width, height float32) ui.Element {
	return ui.Column(c).Size(width, height).Clip()
}

// sidebarNamedSet draws the set of a named sidebar in its size, with the insets of the set and the name of the sidebar.
func sidebarNamedSet(c *ui.Context, binder *Binder, frame SidebarFrame, width, room float32, inset struct{ Top, Right, Bottom, Left float32 }) ui.Element {
	return ui.Column(binder.Name(c, "core.sidebar", frame.Sidebar)).Size(width, room).
		Margin(inset.Top, inset.Right, inset.Bottom, inset.Left).Role(ui.RoleGroup).Label(frame.Sidebar)
}

// sidebarPlainSet draws the set of a sidebar that has no name, in its size.
func sidebarPlainSet(c *ui.Context, width, room float32) ui.Element {
	return ui.Column(c).Size(width, room)
}

// hiddenSet draws the set of a folded sidebar without a place, which keeps its children under display:none.
func hiddenSet(c *ui.Context, binder *Binder, frame SidebarFrame, children func()) {
	ui.Box(binder.Name(c, "core.sidebar", frame.Sidebar)).Size(0, 0).Role(ui.RoleGroup).Label(frame.Sidebar).Children(children)
}

// hiddenTabList draws the tab list of a folded sidebar without a place.
func hiddenTabList(c *ui.Context, binder *Binder, frame SidebarFrame, children func()) {
	ui.Box(binder.Name(c, "core.sidebar.tabs", frame.Sidebar)).Size(0, 0).Role(ui.RoleTabList).Children(children)
}

// hiddenSectionName draws the name of a section of a folded sidebar without a place, which the list item names.
func hiddenSectionName(c *ui.Context, binder *Binder, item, name string) {
	ui.Box(binder.Name(c, "core.sidebar.section.name", item)).Size(0, 0).Role(ui.RoleText).Label(name)
}

// hiddenStatus draws the status line of a folded card sidebar without a place.
func hiddenStatus(c *ui.Context, binder *Binder, frame SidebarFrame) {
	ui.Box(binder.Name(c, cardStatusName, frame.Sidebar)).Size(0, 0).Role(ui.RoleStatus).Label(frame.Status)
}

// absentSection is the element of a section that the window holds without a place, as the page holds a section under display:none.
func absentSection(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection) ui.Element {
	return ui.Box(binder.Name(c, "core.sidebar.section", sectionItem(frame, section))).Size(0, 0).Role(ui.RoleGroup).Label(section.Name)
}

// hiddenSection draws a section of a folded sidebar without a place, which the list item names, and its children.
func hiddenSection(c *ui.Context, binder *Binder, item, name string, children func()) {
	ui.Box(binder.Name(c, "core.sidebar.section.header", item)).Size(0, 0).Role(ui.RoleListItem).Label(name).Children(children)
}

// seatBox draws the box of the body of a section, which is the seat of its section surface, in box.
func seatBox(c *ui.Context, place SidebarSeat, box layout.Rect, children func()) {
	ui.Box(c).Key(place.SurfaceID).Role(ui.RoleGroup).Label(place.Title).Size(float32(box.W), float32(box.H)).Children(children)
}

// verticalScroll draws the scroll area of a vertical list in its size.
func verticalScroll(c *ui.Context, width, room float32, children func()) {
	ui.Scroll(c).Size(width, room).Children(children)
}

// listColumn draws the column of the sections of a vertical list at its width.
func listColumn(c *ui.Context, width float32, children func()) {
	ui.Column(c).Width(width).Children(children)
}

// sectionColumn draws the column of a section in a vertical list, which fills the width.
func sectionColumn(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection, children func()) {
	ui.Column(binder.Name(c, "core.sidebar.section", sectionItem(frame, section))).FillWidth().Role(ui.RoleGroup).Label(section.Name).Children(children)
}

// sectionRow draws the row of the sections of a horizontal list in its size.
func sectionRow(c *ui.Context, width, room float32, children func()) {
	ui.Row(c).Size(width, room).Children(children)
}

// sectionColumnWide draws the column of a section in a horizontal list at its width, which fills the height.
func sectionColumnWide(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection, wide float32, children func()) {
	ui.Column(binder.Name(c, "core.sidebar.section", sectionItem(frame, section))).Width(wide).FillHeight().Role(ui.RoleGroup).Label(section.Name).Children(children)
}

// setTabs draws the column that holds the tab strip and the body of the selected section.
func setTabs(c *ui.Context, width, room float32, children func()) {
	ui.Column(c).Size(width, room).Children(children)
}

// setSection draws the column of the selected section of a tab list, in which its body is drawn.
func setSection(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection, children func()) {
	ui.Column(binder.Name(c, "core.sidebar.section", sectionItem(frame, section))).Role(ui.RoleGroup).Label(section.Name).Children(children)
}

// generated:begin sidebarHeadOrder by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarHeadOrder draws the order badge of the head of a window sidebar, the place of its side in sidebarOrder counted from 1, in a box
// filled with acc-soft, showing text in the color fg. It is no element.
func (s *Shell) sidebarHeadOrder(c *ui.Context, text string) {
	height := s.metrics.orderBadgeMin
	pad := [4]float32{0, s.step("u-2"), 0, s.step("u-2")}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.step("r-3")).Background(s.palette.AccSoft).Height(height).MinWidth(s.metrics.orderBadgeMin).Center().Children(func() {
		ui.Text(c, text).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.step("size-caption")).FixedLineHeight(height).FontWeight(s.weight("weight-strong")).TextColor(s.palette.Fg)
	})
}

// generated:end sidebarHeadOrder

// generated:begin sidebarHeadTitle by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarHeadTitle draws the title of the head of a window sidebar, the title of its set or the name of its side, in one line that ends in
// an ellipsis where the head cuts it, showing text in the color fg2. It is no element.
func (s *Shell) sidebarHeadTitle(c *ui.Context, text string) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontStack("mono-system")).FontSize(s.step("size-small")).FontWeight(s.weight("weight-strong")).TextColor(s.palette.Fg2)
}

// generated:end sidebarHeadTitle

// generated:begin sidebarHeadLayout by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarHeadLayout draws the layout word of the head of a window sidebar, the tab or the list word for the layout of its set, in one line,
// showing text in the color fg3. A nonempty name exposes the item as the element of that name, whose text the commands read.
func (s *Shell) sidebarHeadLayout(c *ui.Context, name, text string) {
	at := c
	if name != "" {
		at = s.binder.Name(c, name, "")
	}
	ui.Text(at, text).SingleLine().Font(s.fontStack("mono-system")).FontSize(s.step("size-control")).FontWeight(s.weight("weight-strong")).TextColor(s.palette.Fg3)
}

// generated:end sidebarHeadLayout
// generated:begin sidebarFoldHold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// hovered is the hover of the part cardFrame, which the caller passes; the row shows while it holds.
// sidebarFoldHold draws the holder of the fold control of the head of a window sidebar, which takes no place until the pointer is over the
// sidebar card or the keyboard focus is in it, keyed by its side: a row of no element name, and children draws its items.
func (s *Shell) sidebarFoldHold(c *ui.Context, item string, children func(), hovered bool) {
	row := ui.Row(c).Shrink(0).AlignItems(ui.Center)
	if !(hovered) {
		row.Hidden(true)
	}
	row.Children(children)
}

// generated:end sidebarFoldHold
// generated:begin sidebarFold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarFold draws the fold control of the head of a window sidebar, the × at the end of the head that turns its side off, keyed by its
// side: the declared icon icon at the named stroke icon in the color muted, and label is its name and its tooltip. It presses the command
// command with params under the element name name.
func (s *Shell) sidebarFold(c *ui.Context, name, command, label, icon, item string, params any) ui.Element {
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer)
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Size(float32(s.options.Declared.ChromeNumber("fold-button", "px")), float32(s.options.Declared.ChromeNumber("fold-button", "px"))).Shrink(0).Center().Radius(s.step("r-2"))
	color := s.palette.Muted
	// The hover draws the icon in the token fg and the background in inset (docs/design/settings-projects-plugins.html, .sb-h .x:hover).
	if button.Hovered() {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	button.Children(func() {
		size := s.metrics.cardIcon
		ui.Icon(c, s.declaredIcon(icon, "icon")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end sidebarFold

// generated:begin sidebarNoSet by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarNoSet draws the text that a window sidebar of no set shows in place of its sections, which names where a set is chosen, showing
// text in the color fg3. It is no element.
func (s *Shell) sidebarNoSet(c *ui.Context, text string) {
	ui.Text(c, text).Padding(s.step("u-3"), s.step("u-4"), s.step("u-3"), s.step("u-4")).Wrap().Font(s.fontStack("mono-system")).FontSize(s.step("size-small")).TextColor(s.palette.Fg3)
}

// generated:end sidebarNoSet

// generated:begin sidebarSectionHeader by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarSectionHeader draws the caption of a section in a list set, a list item named by its section: one line of its name between the
// margins of the caption, with no band and no rule as the element name labelled by label of the item item: a row, and children draws its
// items.
func (s *Shell) sidebarSectionHeader(c *ui.Context, name, label, item string, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Shrink(0).Padding(s.metrics.sidebarSectionMt, s.step("u-4"), s.metrics.sidebarSectionMb, s.step("u-4")).FillWidth().Height(s.sidebarSectionHeaderHeight()).AlignItems(ui.Center).Gap(s.step("u-3")).Role(ui.RoleListItem).Label(label).Children(children)
}

// sidebarSectionHeaderHeight is the height of the caption of a section in a list set, a list item named by its section: one line of its
// name between the margins of the caption, with no band and no rule: the line sidebar-section-line between the top and the bottom side of
// its padding, which a layout reads.
func (s *Shell) sidebarSectionHeaderHeight() float32 {
	return s.lineUp(s.textAt(s.metrics.sidebarSectionAtBase), s.metrics.sidebarSectionLine) + s.metrics.sidebarSectionMt + s.metrics.sidebarSectionMb
}

// generated:end sidebarSectionHeader

// generated:begin sidebarStatus by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarStatus draws the status line at the bottom of a card sidebar, a status named by its sidebar: one line foot-h high under its top
// line that holds the status text of the sidebar or, in place of it, the sidebar notice as the element name labelled by label of the item
// item: a row whose top line has the width topLine, and children draws its items.
func (s *Shell) sidebarStatus(c *ui.Context, name, label, item string, topLine float32, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.footH).Shrink(0).Padding(0, s.step("u-4"), 0, s.step("u-4")).FillWidth().AlignItems(ui.Center).Gap(s.step("u-3")).BorderWidth(topLine, 0, 0, 0).BorderColor(s.palette.Edge).Role(ui.RoleStatus).Label(label).Children(children)
}

// generated:end sidebarStatus

// generated:begin sidebarGrip by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarGrip draws the grip band on the inner edge of a card sidebar: a drag sizes the side and a press folds or opens it, and a folded
// side shows three dots at its center on the inner edge of the side rect, the edge of a card sidebar, in c: the element name of the role
// splitter that the press of command binds under key, named and tipped by title, divider thick, with the resize cursor of edge and the
// pointer while folded; input makes the handler of its gestures from the run of its binding. A folded seam draws three dots of grip-dot,
// grip-dot-spacing apart, at its center in muted at sp-grip-mix and in focus under the pointer. It returns the band.
func (s *Shell) sidebarGrip(c *ui.Context, side ui.Rect, name, command, key, edge, title string, folded bool, input func(run func(params any)) func(ui.InputEvent) bool) ui.Element {
	run := s.binder.Control(c, name, command, key)
	thick := float32(s.options.Declared.ChromeNumber("divider", "px"))
	band, cursor := ui.Rect{X: side.X, Y: side.Y, W: thick, H: side.H}, ui.CursorResizeEW
	switch edge {
	case "left":
		band.X = side.X + side.W - thick
	case "top":
		band, cursor = ui.Rect{X: side.X, Y: side.Y + side.H - thick, W: side.W, H: thick}, ui.CursorResizeNS
	case "bottom":
		band, cursor = ui.Rect{X: side.X, Y: side.Y, W: side.W, H: thick}, ui.CursorResizeNS
	}
	if folded {
		cursor = ui.CursorPointer
	}
	box := ui.Box(c).Role(ui.RoleSplitter).Label(title).Tooltip(title).Absolute().Left(band.X).Top(band.Y).Size(band.W, band.H).Cursor(cursor).HandleInput(input(run))
	if !folded {
		return box
	}
	color := faded(s.palette.Muted, s.chromePercent("sp-grip-mix"))
	if box.Hovered() || box.Pressed() {
		color = s.palette.Focus
	}
	color = box.AnimateColor("dots", color, ui.Animation{Duration: s.metrics.gripTransition})
	dot, spacing := s.metrics.gripDot, s.metrics.gripDotSpacing
	box.Draw(func(p *ui.Painter, r ui.Rect) {
		dx, dy := spacing, float32(0)
		if edge == "left" || edge == "right" {
			dx, dy = 0, spacing
		}
		for at := float32(-1); at <= 1; at++ {
			p.Fill(ui.Rect{X: r.X + (r.W-dot)/2 + at*dx, Y: r.Y + (r.H-dot)/2 + at*dy, W: dot, H: dot}, color, dot/2)
		}
	})
	return box
}

// generated:end sidebarGrip

// generated:begin sidebarCard by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarCard draws the body of a card sidebar, the side inside a content card that holds its set, its status line and its grip: a clipped
// column on the card color that fills the place of the side, with its line on the inner edge of its side: a row of no element name, and
// children draws its items. It returns the row, which its caller places.
func (s *Shell) sidebarCard(c *ui.Context, children func(), side string) ui.Element {
	row := ui.Column(c).FillHeight().FillWidth().Background(s.palette.Card).BorderWidth(0, s.palette.BorderWidth, 0, 0).BorderColor(s.palette.Edge).Clip()
	if side == "right" {
		row.BorderWidth(0, 0, 0, s.palette.BorderWidth)
	}
	if side == "top" {
		row.BorderWidth(0, 0, s.palette.BorderWidth, 0)
	}
	if side == "bottom" {
		row.BorderWidth(s.palette.BorderWidth, 0, 0, 0)
	}
	return row.Children(children)
}

// generated:end sidebarCard
// generated:begin sidebarEdge by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// hovered is the hover of the part planeStage, which the caller passes; the row shows while it holds.
// sidebarEdge draws the edge of a hidden window side with a choice: a strip 22 points wide, 2 points from its side and 30% short at each
// end, that holds the button of the side and is shown while the content area of the stage is hovered: a row of no element name, and
// children draws its items.
func (s *Shell) sidebarEdge(c *ui.Context, children func(), side string, hovered bool) {
	row := ui.Row(c).AlignItems(ui.Center).Justify(ui.Center).Absolute()
	if side == "left" {
		row.Left(s.metrics.sidebarEdgeInset).TopPercent(30).Width(s.metrics.sidebarEdgeW).BottomPercent(30)
	} else if side == "right" {
		row.TopPercent(30).Width(s.metrics.sidebarEdgeW).Right(s.metrics.sidebarEdgeInset).BottomPercent(30)
	} else if side == "top" {
		row.LeftPercent(30).Top(s.metrics.sidebarEdgeInset).Height(s.metrics.sidebarEdgeW).RightPercent(30)
	} else if side == "bottom" {
		row.LeftPercent(30).Height(s.metrics.sidebarEdgeW).RightPercent(30).Bottom(s.metrics.sidebarEdgeInset)
	} else {
	}
	if !(hovered) {
		row.Opacity(0)
	}
	row.Children(children)
}

// generated:end sidebarEdge
// generated:begin sidebarEdgeButton by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarEdgeButton draws the button of the edge of a hidden window side: the plus icon, then the side name, which runs the side switch on
// in one line and takes the focus; its name stands fg3 at rest and fg on hover, showing label in the color fg3. It presses the command
// command with params under the element name name.
func (s *Shell) sidebarEdgeButton(c *ui.Context, name, command, label, icon string, params any) ui.Element {
	color, background := s.palette.Fg3, ui.Color{}
	button := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer).AlignItems(ui.Center).Gap(s.step("u-2")).Padding(0, s.step("u-4"), 0, s.step("u-4")).Radius(s.step("r-2"))
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	// The hover draws the label in the token fg and the background in acc-soft (docs/design/settings-projects-plugins.html, .edge:hover and
	// .edge:focus-visible).
	hovered := button.Hovered()
	if hovered {
		color, background = s.palette.Fg, s.palette.AccSoft
	}
	button.Background(background)
	button.Children(func() {
		ui.Icon(c, s.declaredIcon(icon, "design")).Size(s.metrics.cardIcon, s.metrics.cardIcon).TextColor(color)
		ui.Text(c, label).SingleLine().FontSize(s.textCaption()).TextColor(color)
	})
	return button
}

// generated:end sidebarEdgeButton

// generated:begin sidebarSectionName by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarSectionName draws the name of a section in its caption, in one line that ends in an ellipsis where the caption cuts it, showing
// text in the color fg3. It is the element name.
func (s *Shell) sidebarSectionName(c *ui.Context, name, text, item string) {
	ui.Text(s.binder.Name(c, name, item), text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontStack("mono-system")).FontSize(s.textAt(s.metrics.sidebarSectionAtBase)).FixedLineHeight(s.lineUp(s.textAt(s.metrics.sidebarSectionAtBase), s.metrics.sidebarSectionLine)).FontWeight(int(s.options.Declared.ChromeNumber("sidebar-section-weight", ""))).TextColor(s.palette.Fg3)
}

// generated:end sidebarSectionName
// generated:begin sidebarTabStrip by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarTabStrip draws the strip of section chips of a tabs set, wrapping at the width as the element name, which is also its label of the
// item key: a row, and children draws its items.
func (s *Shell) sidebarTabStrip(c *ui.Context, name, key string, children func()) {
	ui.Row(s.binder.Name(c, name, key)).Wrap().AlignContent(ui.Stretch).Margin(0, 0, float32(s.options.Declared.ChromeNumber("sidebar-tabs-mb", "px")), 0).Gap(s.step("u-2")).Role(ui.RoleTabList).Label(name).FocusGroup(ui.Horizontal).Children(children)
}

// generated:end sidebarTabStrip
// generated:begin sidebarTab by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarTab draws a tab of a set of the tab layout (.sb-tab): the name of its section in mono on bg4, on chip-on in fg with the rail ring
// while it is selected, and dimmed and struck through while its plugin is missing, showing label in the color fg2. It presses the command
// command with params under the element name name.
func (s *Shell) sidebarTab(c *ui.Context, name, command, label, item string, params any, selected, missing bool) ui.Element {
	color, weight, background := s.palette.Fg2, s.weight("weight-regular"), s.palette.Bg4
	if selected {
		color, weight, background = s.palette.Fg, s.weight("weight-strong"), s.alpha(s.palette.Rail, "alpha-3")
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleTab).Label(label).Cursor(ui.CursorPointer).FontWeight(weight).AccessSelected(selected).Shrink(0).AlignItems(ui.Center).Padding(float32(s.options.Declared.ChromeNumber("sidebar-tab-pad-y", "px")), float32(s.options.Declared.ChromeNumber("sidebar-tab-pad-x", "px")), float32(s.options.Declared.ChromeNumber("sidebar-tab-pad-y", "px")), float32(s.options.Declared.ChromeNumber("sidebar-tab-pad-x", "px"))).Radius(float32(s.options.Declared.ChromeNumber("sidebar-tab-r", "px")))
	s.partFocus(button, button.FocusVisible(), float32(s.options.Declared.ChromeNumber("sidebar-tab-r", "px")))
	if selected {
		button.InsetShadow(0, 0, 0, s.palette.BorderWidth, faded(s.palette.Rail, s.chromePercent("set-tab-ring-mix")))
	}
	if missing {
		button.Opacity(float32(s.options.Declared.ChromeNumber("sidebar-tab-miss-opacity", "px"))).Strikethrough()
	}
	button.Background(background)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(float32(s.options.Declared.ChromeNumber("sidebar-tab-text", "px"))).FixedLineHeight(s.lineUp(float32(s.options.Declared.ChromeNumber("sidebar-tab-text", "px")), s.metrics.sidebarSectionLine)).FontWeight(weight).TextColor(color)
	})
	return button
}

// generated:end sidebarTab

// drawSidebarEdges draws the button of each hidden side that has a choice at the edge of that side, while the pointer is in the content
// area of the stage (docs/spec/external-sidebars.md#sidebar-head-and-edge). The edges stand over the stage rectangle stage, in window
// coordinates.
func (s *Shell) drawSidebarEdges(c *ui.Context, stage layout.Rect) {
	// The edge is a strip of sidebarEdgeW, sidebarEdgeInset from its side and sidebarEdgeOffset of the stage length short at each end.
	thick := float64(s.frameLength(s.metrics.sidebarEdgeW))
	inset := float64(s.frameLength(s.metrics.sidebarEdgeInset))
	offset := float64(s.metrics.sidebarEdgeOffset)
	alongW, alongH := stage.W*(1-2*offset), stage.H*(1-2*offset)
	choices := s.sidebars.Sides()
	// The edge buttons show while the pointer is in the content area of the stage (design: .area:hover .edge). The area is measured
	// with PassThrough, so it takes no press from the content under it.
	area := ui.Column(c).Absolute().Left(float32(stage.X)).Top(float32(stage.Y)).Size(float32(stage.W), float32(stage.H)).PassThrough()
	_, _, inArea := area.PointerPosition()
	for _, side := range layout.WindowSides {
		// silent: the settings store checks the type of the value of a side.
		if on, _ := s.settings.Value(side).(bool); on || !slices.Contains(choices, side) {
			continue
		}
		var edge layout.Rect
		switch side {
		case "left":
			edge = layout.Rect{X: stage.X + inset, Y: stage.Y + offset*stage.H, W: thick, H: alongH}
		case "right":
			edge = layout.Rect{X: stage.X + stage.W - inset - thick, Y: stage.Y + offset*stage.H, W: thick, H: alongH}
		case "top":
			edge = layout.Rect{X: stage.X + offset*stage.W, Y: stage.Y + inset, W: alongW, H: thick}
		default:
			edge = layout.Rect{X: stage.X + offset*stage.W, Y: stage.Y + stage.H - inset - thick, W: alongW, H: thick}
		}
		if !inArea {
			s.binder.Absent(c, "core.sidebar.edge", "core.settings.change", side, settingChange{Key: side, Value: true, Scope: s.settings.Source(side)})
			continue
		}
		button := s.binder.Press(c, "core.sidebar.edge", "core.settings.change", side, settingChange{Key: side, Value: true, Scope: s.settings.Source(side)})
		button = button.Absolute().Left(float32(edge.X)).Top(float32(edge.Y)).Size(float32(edge.W), float32(edge.H))
		s.styleSidebarEdgeButton(button)
		button.Children(func() {
			s.sidebarEdgeButton(c, button, sideNames[side], side == "left" || side == "right")
		})
	}
}

// SidebarMetrics are the chrome metrics of workbench.json that the frame reads, in points.
type SidebarMetrics struct {
	// The title and the layout word of a head are the generated sidebarHeadTitle and sidebarHeadLayout
	// (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	// SectionCapH is the height of the caption of a section in a list set, the generated sidebarSectionHeaderHeight, which DrawSidebar
	// sets and the layout of the set reads (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	SectionCapH float32
	// SectionTabText is the label color of an unselected section tab (fg2).
	SectionTabText ui.Color
	// The tabs of a tabs set are chips in a row that wraps, the design .sb-tabs and .sb-tab (docs/design/settings-projects-plugins.html): TabText is the size of the
	// text of a chip in the font stack TabFont, TabPadY and TabPadX its padding, TabRadius its radius and TabBg its background; TabGap
	// is the gap between the chips, TabsMb the margin below the row, and TabMissOpacity the opacity of the chip of a missing section.
	TabText, TabPadY, TabPadX, TabRadius, TabGap, TabsMb, TabMissOpacity float32
	// TabRingW and TabRingMix are the width and the accent share of the ring of the selected chip, an inset shadow that takes no room
	// (set-tab-ring-w and set-tab-ring-mix).
	TabRingW, TabRingMix float32
	TabFont              string
	TabBg                ui.Color
	HeadH                float32
	// SidebarHeadGap is the gap between the items of the head of a window sidebar, the design .sb-h metric sidebar-head-gap; the head is
	// HeadH high, the head of a card (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	SidebarHeadGap float32
	FootH          float32
	SectionMinH    float32
	// SectionHeadWeight and SectionHeadFont are the weight and the font stack of the name of a section, which the page draws in the font of
	// the system whatever font the settings choose.
	SectionHeadWeight float32
	SectionHeadFont   string
	// SectionHeadLine is the line height of the name of a section, the ratio of the chrome metrics that every text of the workbench has.
	SectionHeadLine float32
	// ChipOnMix is the share of the accent that the selected tab of a `tabs` set takes as its background (the design .c-seg-b.on).
	ChipOnMix float32
	// SectionHeadMix and SectionHeadHoverMix are the shares of the text color over the card in a section band, and in a band under
	// the pointer.
	SectionHeadMix      float32
	SectionHeadHoverMix float32
	// StatusPad is the side padding of a status line; its gap is the step u-3 of the generated sidebarStatus. BorderWidth and
	// StatusText follow the settings of the window: the width of a line and the size of a caption.
	StatusPad, BorderWidth, StatusText float32
	// CardHeadGap and CardHeadPad are the gap and the side padding of a card header, which the head of a window sidebar takes.
	CardHeadGap, CardHeadPad float32
	// Warn is the color of a warning in a status line, and Rail the color of the selected tab of a tabs set, its background at ChipOnMix
	// and its ring at TabRingMix.
	Warn, Rail ui.Color
}

// tabStripHeight is the height of the row of the chips of a tabs set of the width: the rows that the chips fill when they wrap at the
// width, the tab gap apart. The body of the selected section starts below it, so the height is computed before the row is drawn.
func tabStripHeight(c *ui.Context, frame SidebarFrame, metrics SidebarMetrics, width float32) float32 {
	rows, x := float32(1), float32(0)
	for _, id := range frame.Order {
		name, weight := id, int(metrics.SectionHeadWeight)
		if section, ok := sectionOf(frame, id); ok {
			name = section.Name
			if section.ID == frame.Tab {
				weight = 600
			}
		}
		chip := spanWidth(c, ui.Span{Text: name, Size: metrics.TabText, Font: metrics.TabFont, Weight: weight}) + 2*metrics.TabPadX
		switch {
		case x == 0:
			x = chip
		case x+metrics.TabGap+chip > width:
			rows, x = rows+1, chip
		default:
			x += metrics.TabGap + chip
		}
	}
	return rows*tabChipHeight(metrics) + (rows-1)*metrics.TabGap
}

// sidebarColors sets the colors of metrics from the tokens of palette: the caption of a section fg3, the label of an unselected tab fg2 on bg4, a warning the focus color, and the selected tab
// the rail (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func sidebarColors(metrics *SidebarMetrics, palette Palette) {
	metrics.SectionTabText, metrics.TabBg = palette.Fg2, palette.Bg4
	metrics.Warn, metrics.Rail = palette.Focus, palette.Rail
}

// generated:begin sidebarHead by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarHead draws the head row of a window sidebar card, a row of head-h that holds the order badge, the title and the layout word of its
// set and the fold control in one line that is cut at its end, named by its side as <side> 창 사이드바 in every host as the element name
// labelled by label of the item item: a row, and children draws its items.
func (s *Shell) sidebarHead(c *ui.Context, name, label, item string, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Height(s.metrics.headH).Shrink(0).Padding(0, s.metrics.cardHeadPad, 0, s.metrics.cardHeadPad).FillWidth().AlignItems(ui.Center).Gap(s.metrics.sidebarHeadGap).Clip().Role(ui.RoleStatus).Label(label).Children(children)
}

// generated:end sidebarHead

// generated:begin sidebarLineHold by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarLineHold draws the holder of the notice line of a sidebar, which grows across the free width and which the pointer or the keyboard
// focus holds: a row of no element name, and children draws its items.
func (s *Shell) sidebarLineHold(c *ui.Context, children func()) {
	ui.Row(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end sidebarLineHold

// generated:begin sidebarTabsBox by scripts/generate-components.mjs from docs/spec/components/sidebar.json; edit the spec, not this block

// sidebarTabsBox draws the box of the tab strip of a sidebar and the margin below it, at the measured height of the strip: a row of no
// element name, and children draws its items.
func (s *Shell) sidebarTabsBox(c *ui.Context, width, height float32, children func()) {
	ui.Column(c).Size(width, height).Children(children)
}

// generated:end sidebarTabsBox
