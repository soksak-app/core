// The components of the sidebars of the mygo workbench (F1290-14). Each name is the name of the web component in
// packages/workbench/components-sidebar.js, and each component draws one visible object with the builder chain.

package workbench

import (
	"slices"
	"strconv"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// missingLine draws the warning line of a missing plugin at the top of its sidebar as the side form of the missing note, with its
// sidebar note and the action of its state (docs/spec/plugins.md#missing-plugins).
func missingLine(c *ui.Context, binder *Binder, frame SidebarFrame, line MissingLine, metrics SidebarMetrics) {
	item := frame.Sidebar + ":" + line.Plugin
	drawMissingNote(c, binder, "core.sidebar.missing", item, item, line.Note, line, metrics.Missing, true)
}

// drawMissingNote draws the warning of a missing plugin with the text label as the missing note of the design (.miss-note) under the
// element name with the item, and its button with the button item (docs/spec/plugins.md#missing-plugins). A set card draws the card form, the warn icon,
// the text and the button in one wrapping line; a sidebar draws the side form, the icon column beside the text, the button under the
// text and the margin SideMargin under the note.
func drawMissingNote(c *ui.Context, binder *Binder, name, item, buttonItem, label string, line MissingLine, look MissingLook, side bool) {
	icon := func() { ui.Icon(c, look.Glyph).Size(look.Icon, look.Icon).Shrink(0).TextColor(look.Warn) }
	button := func() {
		if line.Action == nil || !binder.Declares(line.Action.Command) {
			return
		}
		action := line.Action
		press := binder.Press(c, name, action.Command, buttonItem, action.Params).Role(ui.RoleButton).Shrink(0)
		ink := paintButton(press, look.Button)
		press.Label(action.Label).Children(func() {
			ui.Text(c, action.Label).NoWrap().FontSize(look.Button.Text).FontWeight(int(look.Button.Weight)).TextColor(ink)
		})
	}
	if !side {
		ui.Row(binder.Name(c, name, item)).FillWidth().Wrap().Gap(look.Gap).AlignItems(ui.Center).Role(ui.RoleStatus).Label(label).Children(func() {
			icon()
			ui.Text(c, label).FontSize(look.Text).TextColor(look.Warn).MinWidth(0).Shrink(1)
			button()
		})
		return
	}
	// The side form is the grid .missing-line--sidebar of the web host: the icon column SideCol wide and the text column, with the gap Gap
	// between the columns and between the text row and the button row.
	ui.Column(binder.Name(c, name, item)).FillWidth().Shrink(0).Gap(look.Gap).Margin(0, 0, look.SideMargin, 0).Role(ui.RoleStatus).Label(label).Children(func() {
		ui.Row(c).FillWidth().Gap(look.Gap).AlignItems(ui.Start).Children(func() {
			ui.Box(c).Width(look.SideCol).Shrink(0).Children(icon)
			ui.Text(c, label).FontSize(look.SideText).LineHeight(look.SideLine).TextColor(look.Warn).MinWidth(0).Grow(1).Basis(0)
		})
		if line.Action != nil && binder.Declares(line.Action.Command) {
			ui.Row(c).FillWidth().Gap(look.Gap).Children(func() {
				ui.Box(c).Width(look.SideCol).Shrink(0)
				button()
			})
		}
	})
}

// sidebarNoticeLine draws the notice of a sidebar in its status line: the title and the text, the first action and the close control, as
// the card notice line draws them (docs/spec/notifications.md#sidebar-notice).
func sidebarNoticeLine(c *ui.Context, binder *Binder, notice *errorToast, metrics SidebarMetrics) {
	theme := c.Theme()
	label := notice.title
	if notice.text != "" {
		label += " · " + notice.text
	}
	ui.Text(c, "●").SingleLine().FontSize(metrics.StatusText).TextColor(metrics.Warn)
	ui.Text(c, label).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Grow(1).FontSize(metrics.StatusText).TextColor(metrics.Warn)
	if len(notice.actions) > 0 && binder.Declares(notice.actions[0].Command) {
		action := notice.actions[0]
		binder.Press(c, "core.notices.action", action.Command, notice.id, action.Params).Role(ui.RoleButton).Children(func() {
			ui.Text(c, action.Label).NoWrap().FontSize(metrics.StatusText).TextColor(theme.Text)
		})
	}
	binder.Press(c, "core.notices.close", "core.notices.close", notice.id, map[string]any{"id": notice.id}).Role(ui.RoleButton).Label("닫기").Children(func() {
		ui.Text(c, "×").NoWrap().FontSize(metrics.StatusText).TextColor(theme.Text)
	})
}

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

// sideSurface draws the surface of a side of a card in its place, with the card background.
func (s *Shell) sideSurface(c *ui.Context, place layout.Rect, children func()) {
	ui.Box(c).Absolute().Left(float32(place.X)).Top(float32(place.Y)).Size(float32(place.W), float32(place.H)).Background(s.palette.Card).Children(children)
}

// gripBox draws the grip of a side: the splitter that sizes the side and folds it, with the edge of the side and its cursor.
func (s *Shell) gripBox(c *ui.Context, title string, cursor ui.Cursor, left, top, w, h float32, edges [4]float32, input func(ui.InputEvent) bool) ui.Element {
	return ui.Box(c).Role(ui.RoleSplitter).Label(title).Tooltip(title).Absolute().Left(left).Top(top).Size(w, h).Cursor(cursor).
		BorderWidth(edges[0], edges[1], edges[2], edges[3]).BorderColor(s.palette.Edge).HandleInput(input)
}

// sideToggleIcon draws the panel icon of a side in the header control of the side, in color.
func (s *Shell) sideToggleIcon(c *ui.Context, side layout.Side, color ui.Color) {
	ui.Icon(c, s.panelIcon(side)).Size(s.metrics.cardIcon, s.metrics.cardIcon).TextColor(color)
}

// sidebarEdgeButton draws the plus icon and the side name of the button of a hidden side's edge (design: .edge, settings-36 11.html,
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
// .edge draws it (settings-36 11.html, line 72 and its :hover rule).
func (s *Shell) sidebarEdgeLabelColor(hovered bool) ui.Color {
	if hovered {
		return s.palette.Fg
	}
	return s.palette.Fg3
}

// styleSidebarEdgeButton gives the button of a hidden sidebar edge its look as the design's .edge draws it (settings-36 11.html, lines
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

// sectionHeader draws the caption row of a section, the design text line .sb-sec: its margins around one line, with no band and
// no rule, which holds children.
func sectionHeader(c *ui.Context, binder *Binder, item, name string, metrics SidebarMetrics, children func()) {
	ui.Row(binder.Name(c, "core.sidebar.section.header", item)).Role(ui.RoleListItem).Label(name).Height(metrics.SectionCapH()).FillWidth().
		Justify(ui.Start).AlignItems(ui.Center).Gap(metrics.SectionHeadGap).
		Padding(metrics.SectionCapTop, metrics.SectionHeadPad, metrics.SectionCapBottom, metrics.SectionHeadPad).Children(children)
}

// sectionTitle draws the name of a section in its header.
func sectionTitle(c *ui.Context, binder *Binder, item, name string, metrics SidebarMetrics) {
	ui.Text(binder.Name(c, "core.sidebar.section.name", item), name).Label(name).SingleLine().Ellipsis("…").FontSize(metrics.SectionCapText).
		LineHeight(metrics.SectionCapLine).Font(metrics.SectionCapFont).FontWeight(metrics.SectionCapWeight).TextColor(metrics.SectionCapColor)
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

// setTabStrip draws the strip of the section tabs at the width, on the background.
func setTabStrip(c *ui.Context, binder *Binder, frame SidebarFrame, width float32, metrics SidebarMetrics, background ui.Color, children func()) {
	ui.ScrollHorizontal(binder.Name(c, "core.sidebar.tabs", frame.Sidebar)).Size(width, metrics.HeadH).Role(ui.RoleTabList).Background(background).Children(children)
}

// setTabRow draws the row of the tabs in the strip.
func setTabRow(c *ui.Context, children func()) {
	ui.Row(c).FillHeight().Children(children)
}

// setTabMissing draws the tab of a section id that the frame does not load, with its name struck through.
func setTabMissing(c *ui.Context, id string, metrics SidebarMetrics, color ui.Color) {
	ui.Box(c).FillHeight().Padding(metrics.SectionHeadPad, 0).Children(func() {
		ui.Text(c, id).NoWrap().Strikethrough().FontSize(metrics.SectionHeadText).Font(metrics.SectionHeadFont).TextColor(color)
	})
}

// setSection draws the column of the selected section of a tab list, in which its body is drawn.
func setSection(c *ui.Context, binder *Binder, frame SidebarFrame, section SidebarSection, children func()) {
	ui.Column(binder.Name(c, "core.sidebar.section", sectionItem(frame, section))).Role(ui.RoleGroup).Label(section.Name).Children(children)
}

// setTabLabel draws the name of a section tab in color.
func setTabLabel(c *ui.Context, name string, color ui.Color, weight int, metrics SidebarMetrics) {
	ui.Text(c, name).NoWrap().FontSize(metrics.SectionHeadText).LineHeight(metrics.SectionHeadLine).Font(metrics.SectionHeadFont).
		FontWeight(weight).TextColor(color).Padding(0, metrics.SectionHeadPad)
}

// sidebarStatusRow draws the status line of a sidebar with its label, above the border color.
func sidebarStatusRow(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, border ui.Color, label string, children func()) {
	ui.Row(binder.Name(c, cardStatusName, frame.Sidebar)).FillWidth().Height(metrics.FootH).AlignItems(ui.Center).Gap(metrics.StatusGap).PaddingX(metrics.StatusPad).
		BorderWidth(metrics.BorderWidth, 0, 0, 0).BorderColor(border).Role(ui.RoleStatus).Label(label).Children(children)
}

// statusText draws the text of the status line in color.
func statusText(c *ui.Context, text string, metrics SidebarMetrics, color ui.Color) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Grow(1).FontSize(metrics.StatusText).TextColor(color)
}

// setHeader draws the head row of a window sidebar, the design .sb-h, and the space below it.
func setHeader(c *ui.Context, metrics SidebarMetrics, children func()) {
	// The row holds the head and the space below it, so the set that follows starts where the top band of the window sidebar ends. It
	// draws no line below it, as the design .sb-h has no border.
	ui.Row(c).FillWidth().Height(metrics.SidebarHeadH+metrics.SidebarHeadSpace).AlignItems(ui.Center).Gap(metrics.SidebarHeadGap).Padding(0, metrics.CardHeadPad, metrics.SidebarHeadSpace, metrics.CardHeadPad).
		Children(children)
}

// headNumber draws the place of a sidebar in the set of the window, counted from 1, as the order badge of the design: the text in color
// on the accent-soft box of the declared minimum size, padding and radius (docs/spec/external-sidebars.md#sidebar-head-and-edge).
func headNumber(c *ui.Context, binder *Binder, frame SidebarFrame, metrics SidebarMetrics, color ui.Color) {
	ui.Row(binder.Name(c, "core.sidebar.head", frame.Sidebar)).AlignItems(ui.Center).Role(ui.RoleStatus).Label(frame.Label).
		Background(metrics.OrderBg).Radius(metrics.OrderRadius).MinWidth(metrics.OrderMin).Height(metrics.OrderMin).Padding(0, metrics.OrderPad).Children(func() {
		ui.Text(c, strconv.Itoa(frame.Number)).SingleLine().FontSize(metrics.OrderText).FontWeight(metrics.OrderWeight).Font(metrics.OrderFont).TextColor(color)
	})
}

// headTitle draws the title of a sidebar in its head at its text width. It shrinks with an ellipsis only when the head is too narrow,
// and it does not grow, so the free space of the head stays for the spacer after the layout word.
func headTitle(c *ui.Context, name string, metrics SidebarMetrics, color ui.Color) {
	ui.Text(c, name).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(metrics.HeadText).FontWeight(metrics.HeadWeight).Font(metrics.HeadFont).TextColor(color)
}

// headBadge draws the badge that tells the kind of the sidebar's content in its head.
func headBadge(c *ui.Context, badge string, metrics SidebarMetrics, color ui.Color) {
	ui.Text(c, badge).SingleLine().FontSize(metrics.HeadDesc).FontWeight(metrics.HeadWeight).Font(metrics.HeadFont).TextColor(color)
}

// headFoldIcon draws the icon of the fold control of a sidebar head at its size, in color.
func headFoldIcon(c *ui.Context, icon *ui.SVG, metrics SidebarMetrics, color ui.Color) {
	ui.Icon(c, icon).Size(metrics.FoldIcon, metrics.FoldIcon).TextColor(color)
}

// styleSectionTab gives a section tab its look and returns the weight of its label. A tab has the transparent background of its band.
// The selected tab takes the look of the selected segment of the design: the chip background, weight 600 and an inset ring of the accent
// at half of its strength (.c-seg-b.on). A hovered tab adds what the band under the pointer has over it.
func styleSectionTab(tab ui.Element, selected bool, frame SidebarFrame, metrics SidebarMetrics, theme *ui.Theme) int {
	tab.Background(ui.Transparent)
	weight := int(metrics.SectionHeadWeight)
	if selected {
		tab.Background(faded(frame.Rail, metrics.ChipOnMix)).Border(metrics.BorderWidth, faded(frame.Rail, 0.5))
		weight = 600
	}
	if tab.Hovered() {
		tab.Background(faded(theme.Text, metrics.SectionHeadHoverMix-metrics.SectionHeadMix))
	}
	return weight
}

// styleFoldHover gives the fold button of a window sidebar its hover look and returns the color of its icon: the text color while the
// pointer is over the button, with the hover fill of the fold, and the muted text color otherwise.
func styleFoldHover(fold ui.Element, theme *ui.Theme, metrics SidebarMetrics) ui.Color {
	if !fold.Hovered() {
		return theme.TextMuted
	}
	fold.Background(faded(theme.Text, metrics.FoldHoverMix))
	return theme.Text
}

// paintButton gives the element of a button the look and returns the color of its label, which the pointer over it changes.
func paintButton(button ui.Element, look ButtonLook) ui.Color {
	fill, ink := look.Fill, look.Ink
	if button.Hovered() {
		if look.Hover.A > 0 {
			fill = over(fill, look.Hover)
		}
		if look.HoverInk.A > 0 {
			ink = look.HoverInk
		}
	}
	button.Padding(look.PadY, look.PadX).Border(look.Border, look.Edge).Radius(look.Radius).Background(fill).AlignItems(ui.Center)
	if look.Height > 0 {
		button.Height(look.Height)
	}
	return ink
}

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
