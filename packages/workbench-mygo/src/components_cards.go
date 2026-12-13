// The group card components of the mygo workbench (F1290): the frame, the header and its parts of a group card. A draw function of
// group_cards.go composes them, and each draws its object with the builder chain of the draw function that it replaced.
package workbench

import (
	"fmt"
	"math"
	"strings"

	"github.com/egoist/mygo/ui"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// cardLook is the look of the frame of a content card, the .card of the design: its fill, the width and the color of its border,
// and its corner radius (docs/spec/example-model.md#example-model).
type cardLook struct {
	fill, border        ui.Color
	borderWidth, radius float32
}

// blurLayer draws the layer that clears the focus on a press, over the plane: draw paints under its content, drawOver paints over it.
func blurLayer(c *ui.Context, left, top, width, height float32, observe func(ui.InputEvent), draw, drawOver func(*ui.Painter, ui.Rect), children func()) {
	ui.Box(c).Absolute().Left(left).Top(top).Size(width, height).ObserveInput(observe).Draw(draw).DrawOver(drawOver).Children(children)
}

// cardSlot draws the slot of a card, the place of its active tab, at the given position inside its body.
func cardSlot(c *ui.Context, left, top, width, height float32, children func()) {
	ui.Box(c).Absolute().Left(left).Top(top).Size(width, height).Children(children)
}

// cardStatusColumn draws the status line of a card under its sides, at the given position inside its body.
func cardStatusColumn(c *ui.Context, left, top, width, height float32, children func()) {
	ui.Column(c).Absolute().Left(left).Top(top).Size(width, height).Children(children)
}

// cardTabRow draws the row of the tabs inside the strip of a card head. While spaced, the head shows every tab, and the row stands its
// tabs centered the strip gap apart over the height of the strip, as the row of cardTabStrip does; otherwise the head shows only the
// active tab, and the row adds no gap. Both fits draw the tabs in this one row, so a change of the fit keeps the element of a tab
// under the same parent and its press (F1982-3).
func (s *Shell) cardTabRow(c *ui.Context, spaced bool, children func()) {
	row := ui.Row(c)
	if spaced {
		row.AlignItems(ui.Center).Gap(s.metrics.cardTabsGap).FillHeight()
	}
	row.Children(children)
}

// growRow draws a row that takes the room that its parent leaves.
func growRow(c *ui.Context, children func()) {
	ui.Row(c).Grow(1).Children(children)
}

// nameSlot draws the zero-size element of a card part, such as its header or status, that names it in the element tree at no size.
func (s *Shell) nameSlot(c *ui.Context, name, id string) {
	ui.Box(s.binder.Name(c, name, id)).Size(0, 0).Role(ui.RoleGroup)
}

// generated:begin cardBody by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardBody draws the body of a content card, which holds the surface of its active tab: a box of width by height whose children draw what
// it holds.
func (s *Shell) cardBody(c *ui.Context, width, height float32, children func()) {
	ui.Box(c).Size(width, height).Children(children)
}

// generated:end cardBody
// generated:begin cardStatus by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardStatus draws the status line of a content card under its top line in edge, rule at the seam as the element name, which is also its
// label of the item item: a row, and children draws its items.
func (s *Shell) cardStatus(c *ui.Context, name, item string, height float32, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Height(height).Shrink(0).Padding(0, s.step("u-4"), 0, s.step("u-4")).FillWidth().AlignItems(ui.Center).BorderWidth(s.palette.BorderWidth, 0, 0, 0).BorderColor(s.palette.SeamColor(s.palette.Edge, s.palette.Rule)).Clip().Role(ui.RoleStatus).Label(name).Children(children)
}

// generated:end cardStatus
// generated:begin cardStatusText by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardStatusText draws the text of the status line of a card, in one line at the caption size that ends in an ellipsis where the line cuts
// it, showing text in the color color. It is no element.
func (s *Shell) cardStatusText(c *ui.Context, text string, color ui.Color) {
	ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).Font(s.fontToken("font")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
}

// generated:end cardStatusText
// generated:begin cardSurfaceStatus by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardSurfaceStatus draws the state of the shown surface at the start of the status line of a card: its mark, its label and, once it
// failed, its reload button: a row of no element name, and children draws its items.
func (s *Shell) cardSurfaceStatus(c *ui.Context, children func()) {
	ui.Row(c).Margin(0, s.metrics.surfaceStatusMargin, 0, 0).AlignItems(ui.Center).Gap(s.metrics.surfaceStatusGap).Clip().Children(children)
}

// generated:end cardSurfaceStatus
// generated:begin cardSurfaceMark by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardSurfaceMark draws the mark of the state of the shown surface: a ring with its top quarter clear that turns while the surface loads, a
// dot once it failed, drawing the declared icon icon in muted, which turns while turning is set and the motion is not reduced, and returns
// it.
func (s *Shell) cardSurfaceMark(c *ui.Context, icon string, turning bool) ui.Element {
	color := s.palette.Muted
	size := s.metrics.spinner
	mark := ui.Icon(c, s.declaredIcon(icon, "spinner")).Size(size, size).Shrink(0).TextColor(color)
	if turning && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {
		mark.Rotate(mark.Loop("cardSurfaceMark-turn", s.metrics.spinnerTurn, ui.Linear) * 360)
	}
	return mark
}

// generated:end cardSurfaceMark
// generated:begin tabRenameField by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// tabRenameField draws the rename field that replaces a space or project tab or a group name while it is renamed: the text input of value
// bound to the element name name, width wide or growing into the room of the name it replaces with grow, with the text size size, its
// border in focus and its selection in focus mixed into bg; Escape runs cancel.
func (s *Shell) tabRenameField(c *ui.Context, name string, value *string, width, size float32, grow bool, cancel func()) ui.Element {
	field := s.binder.Bound(ui.TextInputBase(c, value), name).Label(*value).AutoFocus().Height(s.frameLength(s.metrics.barTabRootH)).PaddingX(s.frameLength(s.metrics.barTabRootPad)).
		Border(s.palette.BorderWidth, s.palette.Focus).Radius(s.step("r-2")).Background(s.palette.Bg).TextColor(s.palette.Fg).
		FontSize(size).LineHeight(s.metrics.lineHeight).SelectionColor(mixed(s.palette.Focus, s.palette.Bg, s.chromePercent("rename-selection-mix"))).
		HandleInput(func(event ui.InputEvent) bool {
			if event.Kind != ui.InputKeyDown || event.Key != ui.KeyEscape {
				return false
			}
			cancel()
			return true
		})
	if grow {
		field.Grow(1).Shrink(1).MarginStart(s.metrics.tabPadX - s.palette.BorderWidth - s.frameLength(s.metrics.barTabRootPad))
	} else {
		field.Shrink(0).Width(width)
	}
	return field
}

// generated:end tabRenameField
// generated:begin spaceTab by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// spaceTab draws a space tab chip in the row of the spaces: its activity icon, its title and its close control: the chip of the key key
// whose button pick makes, space-tab-h high with the padding space-tab-pad and the radius bar-tab-radius, the title in one line cut with an
// ellipsis and at most bar-tab-max-w wide, in fg3 on nothing, in fg on acc-soft while on, and on the hover fill while the pointer stands on
// it. decorate adds the gestures of its caller to the chip; activity draws the icon of the activity before the title, and close makes the
// close button that spaceTabClose draws over the room that the chip keeps for it after the title.
func (s *Shell) spaceTab(c *ui.Context, key, title string, on bool, pick func() ui.Element, decorate func(ui.Element), activity func(text float32), close func() ui.Element) {
	size := s.frameFont(s.textControl())
	pad := s.frameLength(s.metrics.spaceTabPad)
	high := s.frameLength(s.metrics.spaceTabH)
	radius := s.metrics.barTabRadius
	holder := ui.Box(c.Key(key)).Shrink(0)
	color, fill := s.palette.Fg3, ui.Transparent
	switch {
	case on:
		color, fill = s.palette.Fg, s.palette.AccSoft
	case holder.Hovered():
		fill = faded(s.palette.Fg, s.metrics.chipHoverMix)
	}
	holder.Children(func() {
		// The whole chip is the button, so a press above its title picks it. A control does not hold a control, so the close button
		// stands over the room that the chip keeps for it.
		chip := pick().Height(high).AlignItems(ui.Center).Radius(radius, radius, radius, radius).Label(title).Tooltip(title).Background(fill)
		decorate(chip)
		room := pad
		if close != nil {
			mark := spanWidth(c, ui.Span{Text: "✕", Size: size, Font: s.fontFamily()})
			room = s.frameLength(s.metrics.barTabGap) + mark + 2*s.frameLength(float32(s.options.Declared.ChromeNumber("bar-tab-x-pad", "px"))) + pad
		}
		icon, gap := s.activityMark(size)
		start := pad
		if activity != nil {
			start += icon + gap
		}
		chip.Children(func() {
			ui.Row(c).Padding(0, room, 0, start).Children(func() {
				ui.Text(c, title).SingleLine().Ellipsis("…").FontSize(s.frameFont(s.barTabText())).Font(s.metrics.barTabFont).MaxWidth(s.frameLength(s.metrics.barTabMaxW)).TextColor(color)
			})
		})
		if activity != nil {
			ui.Box(c).Absolute().Left(pad).Top((high - icon) / 2).Children(func() { activity(size) })
		}
		if close != nil {
			s.spaceTabClose(c, close(), color, size, high, pad)
		}
	})
}

// generated:end spaceTab
// generated:begin spaceTabClose by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// spaceTabClose draws the close control of a space tab, shown while the project has more than one space: the button closing at the end of
// its chip, high high with the padding pad, its mark in color at the text size size, centered on the line of that size, with the padding
// bar-tab-x-pad on each side and the opacity bar-tab-x-opacity until the pointer stands on it.
func (s *Shell) spaceTabClose(c *ui.Context, closing ui.Element, color ui.Color, size, high, pad float32) {
	line := lineBox(size, s.metrics.lineHeight)
	closing.Absolute().Top((high - line) / 2).Right(pad).Height(line).PaddingX(s.frameLength(float32(s.options.Declared.ChromeNumber("bar-tab-x-pad", "px")))).AlignItems(ui.Center).Label("닫기").Tooltip("닫기")
	if !closing.Hovered() {
		closing.Opacity(float32(s.options.Declared.ChromeNumber("bar-tab-x-opacity", "")))
	}
	closing.Children(func() {
		ui.Text(c, "✕").SingleLine().FontSize(size).TextColor(color)
	})
}

// generated:end spaceTabClose
// generated:begin cardHead by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardHeader draws the head row of a content card of the card id, a band of width and height at the top of the card: the element
// core.card.header, a row with the padding card-head-pad and the gap card-head-gap, clipped, with its line under it in line, and the dot
// cardHeadDot first; children draw its buttons and tabs.
func (s *Shell) cardHeader(c *ui.Context, id string, width, height float32, children func()) {
	ui.Row(s.binder.Name(c, "core.card.header", id)).Size(width, height).PaddingX(s.metrics.cardHeadPad).AlignItems(ui.Center).Gap(s.metrics.cardHeadGap).Clip().
		Role(ui.RoleGroup).Label("core.card.header").BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Line).Children(func() {
		s.cardHeadDot(c)
		children()
	})
}

// generated:end cardHead

// generated:begin groupCard by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// groupBodyStyle is the look of the body of a group card: its fill and its corner radius, which is the radius of a card.
type groupBodyStyle struct {
	fill   ui.Color
	radius float32
}

// groupBodyLook returns the look of the body of a group card at its level, the Body color of GroupLook (bg mixed into card) and the card radius.
func groupBodyLook(palette Palette, level int, fade float64) groupBodyStyle {
	return groupBodyStyle{fill: palette.GroupLook(level, fade, false).Body, radius: palette.CardRadius()}
}

// groupBody applies the look of a group card body to its element el.
func groupBody(el ui.Element, look groupBodyStyle) ui.Element {
	return el.Background(look.fill).Radius(look.radius)
}

// frameColor is the color of the frame line of the group card id: rail for an owned group, which the mark of the focus does not color;
// otherwise focus mixed into edge by group-focus-fade to the power of the levels up to the focused card while id holds it and focusInd is
// border, and the frame of GroupLook otherwise (docs/spec/groups.md#focus).
func (s *Shell) frameColor(id string) ui.Color {
	owned := s.groupOwned(id)
	frame := s.palette.GroupLook(s.planes.Level(id)+1, s.metrics.groupFillFade, owned).Frame
	d := s.groupFocus(id)
	if owned || d == nil || s.settings.Value("focusInd") == "corner" {
		return frame
	}
	return mixed(s.palette.Focus, s.palette.Edge, float32(math.Pow(float64(s.metrics.groupFocusFade), float64(*d))))
}

// groupFrame draws the frame of the group card id on its drawn rectangle rect: the border and the radius of a card, drawn over the
// header so the line runs around the whole card and the header keeps its rounded corners (docs/spec/groups.md#drawing).
func (s *Shell) groupFrame(c *ui.Context, id string, rect layout.Rect, inset float32) {
	ui.Box(c).Absolute().Left(float32(rect.X)+inset).Top(float32(rect.Y)+inset).Size(float32(rect.W), float32(rect.H)).
		Border(s.palette.CardBorder(), s.frameColor(id)).Radius(s.palette.CardRadius()).PassThrough()
}

// groupHeadBox draws the clipped box of the header of a group card, whose header rectangle is head, with the rounded top corners of the
// card; children draw the header in it, across its width.
func (s *Shell) groupHeadBox(c *ui.Context, head layout.Rect, inset float32, children func()) {
	radius := s.palette.CardRadius()
	ui.Column(c).AlignItems(ui.Stretch).Absolute().Left(float32(head.X)+inset).Top(float32(head.Y)+inset).Size(float32(head.W), float32(head.H)).Radius(radius, radius, 0, 0).Clip().
		Children(children)
}

// groupSeamFrame draws the line of the group card id at the seam, where the frame has no border of its own: the mark of its focus colors
// that line (docs/spec/groups.md#drawing).
func (s *Shell) groupSeamFrame(c *ui.Context, id string, rect layout.Rect, inset float32) {
	line := s.palette.BorderWidth
	ui.Box(c).Absolute().Left(float32(rect.X)+inset-line).Top(float32(rect.Y)+inset-line).Size(float32(rect.W)+2*line, float32(rect.H)+2*line).
		Border(line, s.frameColor(id)).PassThrough()
}

// groupCardFrame draws the frame and the body of a group card id on its drawn rectangle rect: the element core.group, whose press clears
// the focus and which lets the pointer through to the plane, with its body in the fill of its level, its header in the header box, and its
// frame over them. At the seam the frame has no border, and the mark of the focus colors the line of the plane around it; a nested group
// card and the focused card draw later, so the innermost mark owns a line that several marked boxes end on (docs/spec/groups.md#drawing).
func (s *Shell) groupCardFrame(c *ui.Context, id string, rect layout.Rect, inset float32) {
	record, _ := s.planes.Group(id) // silent: drawWork draws a group card of the tree.
	head, _ := s.groupHeadRect(id)  // silent: a group card has a header.
	card := s.binder.Press(c, "core.group", "core.card.focus", id, focusParam{})
	s.anchored("core.group/"+id, card)
	groupBody(card.FocusRing(false).Role(ui.RoleGroup).Label(record.Name).Absolute().Left(float32(rect.X)+inset).Top(float32(rect.Y)+inset).
		Size(float32(rect.W), float32(rect.H)), groupBodyLook(s.palette, s.planes.Level(id)+1, s.metrics.groupFillFade)).PassThrough()
	s.groupHeadBox(c, head, inset, func() { s.drawGroupHead(c, id, record.Name, float32(head.W), float32(head.H)) })
	s.groupFrame(c, id, rect, inset)
	if s.palette.Seam() && s.frameColor(id) != s.palette.Edge {
		s.groupSeamFrame(c, id, rect, inset)
	}
}

// generated:end groupCard

// generated:begin cardTab by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardTabPillStyle is the look of the button of a tab of a card head: its corner radius, and its fill, bg, and its border, rule, when the
// tab is on. An off tab has no fill and no border.
type cardTabPillStyle struct {
	fill   ui.Color
	border ui.Color
	filled bool
	radius float32
}

// cardTabPillLook returns the look of the button of a card tab that is on or off, with the fill bg, the border rule and the radius r-2.
func (s *Shell) cardTabPillLook(on bool) cardTabPillStyle {
	radius := s.radiusSmall()
	if !on {
		return cardTabPillStyle{radius: radius}
	}
	return cardTabPillStyle{fill: s.palette.Bg, border: s.palette.Rule, filled: true, radius: radius}
}

// cardTabColor is the text color of a card tab: fg while the tab is on, fg while the pointer stands on it, and otherwise fg2.
func (s *Shell) cardTabColor(on, hovered bool) ui.Color {
	switch {
	case on:
		return s.palette.Fg
	case hovered:
		return s.palette.Fg
	}
	return s.palette.Fg2
}

// cardTab draws a tab of a card head of the card card: the whole tab is the button core.card.tab, which shows it and keeps the keyboard
// focus where it is, with the icon of its activity before its name, its name cut with an ellipsis at width, and the close mark cardTabClose
// over the room that it keeps after the name. The tab in front draws its border in rule over the tab, so it takes no room from the name, on
// every card: only the card shows the focus; a dragged tab stands at tab-dragging-opacity.
func (s *Shell) cardTab(c *ui.Context, card string, tab layout.Tab, on bool, size, width float32) {
	m := s.metrics
	name := s.tabName(tab)
	line := lineBox(size, m.lineHeight)
	family := s.metrics.cardTabFont
	mark := textWidth(c, tabCloseMark, size, family)
	padY, padX, gap, xPad := s.metrics.tabPadY, s.metrics.tabPadX, s.metrics.tabGap, m.tabXPad
	holder := ui.Box(c.Key("tab-" + tab.ID)).Shrink(0)
	color := s.cardTabColor(on, holder.Hovered())
	if s.dragging != nil && s.dragging.tab == tab.ID {
		holder.Opacity(s.metrics.tabDraggingOpacity)
	}
	look := s.cardTabPillLook(on)
	holder.Children(func() {
		// The whole tab is the button, so a press on its padding shows the tab. A control does not hold a control, so the close button
		// stands over the room it keeps for it.
		pill := s.binder.Press(c, "core.card.tab", "core.tab.select", tab.ID, tabParam{tab.ID})
		pill.KeepFocus()
		pill.PaddingY(padY).Label(name).Tooltip(s.tabTip(tab.ID, name)).AlignItems(ui.Center).Radius(look.radius)
		if look.filled {
			pill.Background(look.fill)
		}
		s.tabContextMenu(pill, tab.ID)
		pill.HandleInput(s.tabInput(card, tab.ID))
		s.tabBoxes[tab.ID] = pill.Bounds()
		s.anchored("core.card.tab/"+tab.ID, pill)
		start := padX
		// silent: shownActivities gives the activities of the tabs, the group cards, the projects and the spaces; a tab reads only those of the tabs.
		tabs, _, _, _ := s.shownActivities()
		activity, iconAt := tabs[tab.ID], start
		icon, iconGap := s.activityMark(size)
		if activity != "" {
			start += icon + iconGap
		}
		pill.Children(func() {
			if look.filled {
				ui.Box(c).Absolute().Left(0).Top(0).Fill().Radius(look.radius).Border(s.palette.BorderWidth, look.border).PassThrough()
			}
			ui.Row(c).Padding(0, gap+mark+2*xPad+padX, 0, start).Children(func() {
				drawCutText(c, name, size, m.lineHeight, family, color, width)
			})
		})
		if activity != "" {
			ui.Box(c).Absolute().Left(iconAt).Top(padY + (line-icon)/2).Children(func() {
				s.drawActivity(c, "core.activity.tab", tab.ID, activity, size)
			})
		}
		// owned-held: a tab of a card of an owned group shows its close button only when it is closable (docs/spec/example-model.md#card-tools).
		if !TabCloseShown(s.ownedOfCard(card) != nil, tabClosable(tab)) {
			return
		}
		closing := s.cardTabClose(c, "core.card.tab-close", "core.tab.close", "✕", tab.ID, "닫기", "닫기", tabParam{tab.ID}, color)
		closing.Absolute().Top(padY + (line-lineBox(size, m.lineHeightTight))/2).Right(padX)
	})
}

// generated:end cardTab

// generated:begin cardFrame by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardFrameLook returns the look of the frame of a content card whose border has the color border: the fill card, the border width and the
// corner radius of a card, which are square at the seam (Palette.CardBorder and Palette.CardRadius).
func cardFrameLook(palette Palette, border ui.Color) cardLook {
	return cardLook{fill: palette.Card, border: border, borderWidth: palette.CardBorder(), radius: palette.CardRadius()}
}

// cardFrame applies the look of the frame of a content card to its element el: the fill, the border and the radius, clipped to the card.
func cardFrame(el ui.Element, look cardLook) ui.Element {
	return el.Background(look.fill).Border(look.borderWidth, look.border).Radius(look.radius).Clip()
}

// cardFrameRing draws the focus ring of a card at the seam, where the card has no border of its own: a box one line outside the rectangle
// at left and top, width by height, with the line of the border width in focus, which takes no pointer. With a gap the border of the card
// is the ring, and it draws nothing.
func (s *Shell) cardFrameRing(c *ui.Context, left, top, width, height float32) {
	if !s.palette.Seam() {
		return
	}
	line := s.palette.BorderWidth
	ui.Box(c).Absolute().Left(left-line).Top(top-line).Size(width+2*line, height+2*line).Border(line, s.palette.Focus).PassThrough()
}

// generated:end cardFrame

// generated:begin cardMiddle by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardMiddle draws the room of a card under its head: the side at the left, the column of the content and the side at the right: a row of
// no element name, and children draws its items.
func (s *Shell) cardMiddle(c *ui.Context, children func()) {
	ui.Row(c).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).AlignItems(ui.Stretch).Children(children)
}

// generated:end cardMiddle

// generated:begin cardColumn by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardColumn draws the column of the content of a card between its sides: the side at the top, the body, the side at the bottom and the
// status line: a row of no element name, and children draws its items.
func (s *Shell) cardColumn(c *ui.Context, children func()) {
	ui.Column(c).Grow(1).Shrink(1).MinWidth(0).MinHeight(0).Children(children)
}

// generated:end cardColumn

// generated:begin cardSideColumn by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardSideColumn draws the place of a side at the left or the right of a card, in the width that the host gives: a row of no element name,
// and children draws its items.
func (s *Shell) cardSideColumn(c *ui.Context, children func(), width float32) {
	ui.Row(c).Shrink(0).AlignItems(ui.Stretch).Width(width).Children(children)
}

// generated:end cardSideColumn

// generated:begin cardSideRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardSideRow draws the place of a side at the top or the bottom of a card, in the height that the host gives: a row of no element name,
// and children draws its items.
func (s *Shell) cardSideRow(c *ui.Context, children func(), height float32) {
	ui.Row(c).Shrink(0).AlignItems(ui.Stretch).Height(height).Children(children)
}

// generated:end cardSideRow

// generated:begin planeGutter by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeGutter draws the stage of the gutter of the stage around the plane: a box width by height that observes the input with observe and
// holds what children draws.
func (s *Shell) planeGutter(c *ui.Context, width, height float32, observe func(ui.InputEvent), children func()) {
	ui.Box(c).Size(width, height).ObserveInput(observe).Children(children)
}

// planeGutterInset is the inset of the plane in its stage: the gap setting, which holds the line of the stage, and the line alone at the
// seam.
func (s *Shell) planeGutterInset() float32 {
	if s.palette.Seam() {
		return s.palette.BorderWidth
	}
	return s.palette.Gap
}

// planeGutterPlane draws the element of the plane at inset in its stage, width by height, of the role group and the element name name,
// which the window snapshot shows.
func (s *Shell) planeGutterPlane(c *ui.Context, name string, inset, width, height float32) {
	ui.Box(c).Absolute().Left(inset).Top(inset).Size(width, height).Role(ui.RoleGroup).Label(name)
}

// generated:end planeGutter

// generated:begin planeSeat by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeSeat draws the place of one part of the plane at the rect that the card grid gives: a card, a group card, a window sidebar, a rule,
// a divider, the rail or the drop preview, which fills it: a row of no element name, and children draws its items. It returns the row,
// which its caller places.
func (s *Shell) planeSeat(c *ui.Context, children func(), left, top, width, height float32) ui.Element {
	return ui.Row(c).AlignItems(ui.Stretch).Absolute().Left(left).Top(top).Width(width).Height(height).Children(children)
}

// generated:end planeSeat

// panelIcon returns the declared icon of a side of a card at the named stroke icon.
func (s *Shell) panelIcon(side layout.Side) *ui.SVG {
	return s.declaredIcon("panel-"+string(side), "icon")
}

// iconDocument returns the SVG document of the declared icon name with the elements elements: the box and the shape of the declaration,
// and for the shape stroke the lines at the width of the stroke stroke of iconStrokes, which the place that draws the icon names
// (F1987-6.9).
func (s *Shell) iconDocument(name, stroke, elements string) string {
	return iconDocument(s.options.Declared, name, stroke, elements)
}

// iconDocument returns the SVG document of the declared icon name of declared with the elements elements: the box of the declaration,
// and the paint of its shape: lines in the current color at the width of the stroke stroke of iconStrokes, a figure filled in the current
// color, or an image of its own colors, for which stroke names nothing (F1987-6.9).
func iconDocument(declared *Declarations, name, stroke, elements string) string {
	icon, ok := declared.Icons[name]
	if !ok {
		panic(fmt.Sprintf("workbench.json declares no icon %s", name))
	}
	paint := ""
	switch icon.Shape {
	case "stroke":
		paint = ` fill="none" stroke="currentColor" stroke-width="` + declared.IconStroke(stroke) + `" stroke-linecap="round" stroke-linejoin="round"`
	case "fill":
		paint = ` fill="currentColor" stroke="none"`
	}
	return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="` + icon.Box + `"` + paint + `>` + elements + `</svg>`
}

// declaredIcon returns the declared icon name in the box and the shape of its declaration at the named stroke stroke of iconStrokes.
func (s *Shell) declaredIcon(name, stroke string) *ui.SVG {
	return s.parsedIcon(s.iconDocument(name, stroke, s.options.Declared.Icons[name].SVG))
}

// halfIcon returns the declared icon name at the named stroke stroke of iconStrokes, with the half of a split icon (its elements of the
// class half) filled in the current color at the chrome ratio half, as a button of a card head draws its tool (F1987-32.05).
func (s *Shell) halfIcon(name, stroke, half string) *ui.SVG {
	fill := fmt.Sprintf(`fill="currentColor" stroke="none" opacity="%g"`, s.options.Declared.ChromeNumber(half, ""))
	return s.parsedIcon(s.iconDocument(name, stroke, strings.ReplaceAll(s.options.Declared.Icons[name].SVG, `class="half"`, fill)))
}

// svgIcon returns the icon of the SVG elements elements of a plugin in the view box box, lines in the current color at the width of the
// stroke stroke of iconStrokes, or nil for no elements: the child of the kind svg of a button of children draws it, an empty slot while it
// is nil (docs/spec/host-parity.md#structure-fields).
func (s *Shell) svgIcon(elements, box, stroke string) *ui.SVG {
	if elements == "" {
		return nil
	}
	return s.parsedIcon(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="` + box + `" fill="none" stroke="currentColor" stroke-width="` +
		s.options.Declared.IconStroke(stroke) + `" stroke-linecap="round" stroke-linejoin="round">` + elements + `</svg>`)
}

// parsedIcon parses the SVG document of an icon once.
func (s *Shell) parsedIcon(document string) *ui.SVG {
	if icon, ok := s.icons[document]; ok {
		return icon
	}
	icon, err := ui.ParseSVG([]byte(document))
	if err != nil {
		s.fail(fmt.Errorf("icon %s: %w", document, err))
	}
	s.icons[document] = icon
	return icon
}

// glideStrip scrolls the tab strip of a card to the left offset to in a smooth glide.
func glideStrip(state *ui.ScrollState, to float32) {
	state.ScrollTo(to, 0, ui.Smooth)
}

// badgeWidth is the width of the badge of the card id on its head, 0 without one: the text at set-text-xs in weight 600 and set-badge-pad
// at each side, as controlsBadge draws it.
func (s *Shell) badgeWidth(c *ui.Context, id string) float32 {
	badge := s.CardBadgeOf(id)
	if badge == nil {
		return 0
	}
	pane := s.readSettingsPane()
	return spanWidth(c, ui.Span{Text: badge.Text, Size: pane.textXs, Weight: 600}) + 2*pane.badgePadX
}

// drawCardBadge draws the badge of the card id at the end of its head, after the tabs and before the tools.
func (s *Shell) drawCardBadge(c *ui.Context, id string) {
	badge := s.CardBadgeOf(id)
	if badge == nil {
		return
	}
	s.controlsBadge(c.Key("card-badge-"+id), "", "", badge.Text, "", badge.Tone, "", false)
}

// generated:begin cardHeadDot by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardHeadDot draws the accent dot at the start of a card head, and returns it.
func (s *Shell) cardHeadDot(c *ui.Context) ui.Element {
	fill := s.palette.Rail
	diameter := s.step("u-3")
	return ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)
}

// generated:end cardHeadDot

// generated:begin cardButton by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardButton draws the workbench button of a card body, of the status of a surface and of the debug view, its label in an edged box,
// showing label in the color fg. It presses the command command with params under the element name name.
func (s *Shell) cardButton(c *ui.Context, name, command, label, item, title, accessible string, params any, disabled, fill, indebugtimelinerow bool) ui.Element {
	background, edge := s.palette.Bg, s.palette.Edge
	spoken := label
	if accessible != "" {
		spoken = accessible
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(spoken).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false).Justify(ui.Center).AlignItems(ui.Center).Padding(s.metrics.fieldPadY, s.step("u-6"), s.metrics.fieldPadY, s.step("u-6")).Radius(s.step("r-2"))
	if title != "" {
		button.Tooltip(title)
	}
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	if disabled {
		button.Opacity(s.step("alpha-4")).Cursor(ui.CursorNotAllowed)
	}
	if fill {
		button.FillWidth()
	}
	if indebugtimelinerow {
		button.Shrink(0)
	}
	// The hover draws the border in rail (packages/workbench/app.css .ui-button:hover).
	hovered := button.Hovered()
	if hovered {
		edge = s.palette.Rail
	}
	button.Background(background).Border(s.palette.BorderWidth, edge)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.fontToken("font")).FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textControl() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
	})
	return button
}

// generated:end cardButton

// generated:begin cardToolPair by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardToolPair draws the rounded frame around the two group split buttons inside the tool row of a card or group head: a row of no element
// name, and children draws its items.
func (s *Shell) cardToolPair(c *ui.Context, label string, children func()) {
	ui.Row(c).Shrink(0).Padding(s.metrics.cardGroupFramePad, s.metrics.cardGroupFramePad, s.metrics.cardGroupFramePad, s.metrics.cardGroupFramePad).AlignItems(ui.Center).Gap(s.metrics.cardActsGap).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.cardGroupFrameRadius).Role(ui.RoleGroup).Label(label).Children(children)
}

// generated:end cardToolPair

// generated:begin cardOverlayRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardOverlayRow draws the row of the toggles of the tab overlays in a card head, between the tab strip and the tools, which keeps its
// width and takes the free room of the head before it: a row of no element name, and children draws its items.
func (s *Shell) cardOverlayRow(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Margin(0, 0, 0, ui.Auto).AlignItems(ui.Center).Gap(s.metrics.cardActsGap).Children(children)
}

// generated:end cardOverlayRow

// generated:begin planeRail by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeRail paints the rail outline that joins the focused card with its window sidebars with p: the path of its caller in a line of the
// theme border width in the color rail.
func (s *Shell) planeRail(p *ui.Painter, path *ui.Path) {
	p.StrokePath(path, s.palette.BorderWidth, s.palette.Rail)
}

// generated:end planeRail
// generated:begin planeRailBox by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeRailBox draws the box that places the rail of the plane at its inset, in its size: its children at the inset inset from the top left
// of its parent, in the size size.
func (s *Shell) planeRailBox(c *ui.Context, inset, sizeW, sizeH float32, children func()) {
	ui.Column(c).Absolute().Left(inset).Top(inset).Width(sizeW).Height(sizeH).Children(children)
}

// generated:end planeRailBox
// generated:begin planeFocusMark by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeFocusMark paints the focus mark at the four corners of the focused card body around rect with p: at each corner an arm along the top
// or bottom edge and one along the side, focus-mark-len long and focus-mark-t thick, in the color focus.
func (s *Shell) planeFocusMark(p *ui.Painter, rect ui.Rect) {
	length, thick := s.metrics.focusMarkLen, s.metrics.focusMarkT
	left, top, right, bottom := rect.X, rect.Y, rect.X+rect.W, rect.Y+rect.H
	for _, arm := range []ui.Rect{
		{X: left, Y: top, W: length, H: thick},
		{X: left, Y: top, W: thick, H: length},
		{X: right - length, Y: top, W: length, H: thick},
		{X: right - thick, Y: top, W: thick, H: length},
		{X: left, Y: bottom - thick, W: length, H: thick},
		{X: left, Y: bottom - length, W: thick, H: length},
		{X: right - length, Y: bottom - thick, W: length, H: thick},
		{X: right - thick, Y: bottom - length, W: thick, H: length},
	} {
		p.Fill(arm, s.palette.Focus, 0)
	}
}

// generated:end planeFocusMark

// generated:begin planeRule by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeRule paints a stretch of a boundary line of the plane, solid where cards meet and faded where a card crosses the line in rect with
// p.
func (s *Shell) planeRule(p *ui.Painter, rect ui.Rect, virtual bool) {
	fill := s.palette.Rule
	if virtual {
		fill = faded(s.palette.Rule, s.chromePercent("sp-line-crossing-mix"))
	}
	p.Fill(rect, fill, 0)
}

// generated:end planeRule

// generated:begin planeDropPreview by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeDropPreview draws the drop preview where a dragged tab or group card lands, which takes no pointer so the drag goes on over it at
// rect in c, the element name of the role group and the label label.
func (s *Shell) planeDropPreview(c *ui.Context, rect ui.Rect, name, label string) {
	fill := faded(s.palette.Focus, s.chromePercent("drop-mix"))
	border, radius := s.metrics.dropBorder, s.palette.Radius
	if s.palette.Seam() {
		border, radius = s.palette.BorderWidth, 0
	}
	ui.Box(s.binder.Name(c, name, "")).Role(ui.RoleGroup).Label(label).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).ZIndex(40).IgnoreInput(true).
		Radius(radius).Background(fill).Border(border, s.palette.Focus)
}

// generated:end planeDropPreview

// generated:begin layerDropTarget by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// layerDropTarget draws the drop target of a drag of the chip of a layer: a dashed line of rail around the body of the card under the point
// on acc-soft, which holds the label at its centre and takes no pointer as the element name labelled by label: a row, and children draws
// its items. It returns the row, which its caller places.
func (s *Shell) layerDropTarget(c *ui.Context, name, label string, children func(), left, top, width, height float32) ui.Element {
	var row ui.Element
	ui.Overlay(c, func() {
		row = ui.Row(s.binder.Name(c, name, "")).IgnoreInput(true).AlignItems(ui.Center).Justify(ui.Center).Background(s.palette.AccSoft).BorderWidth(s.metrics.dropBorder, s.metrics.dropBorder, s.metrics.dropBorder, s.metrics.dropBorder).BorderColor(s.palette.Rail).BorderStyle(ui.BorderDashed).Radius(s.step("r-1")).Absolute().Left(left).Top(top).Width(width).Height(height).ZIndex(40).Role(ui.RoleGroup).Label(label).Children(children)
	})
	return row
}

// generated:end layerDropTarget

// generated:begin planeDropLabel by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeDropLabel draws the label at the centre of the drop target of a drag of the chip of a layer: its text in rail on bg in a box of a
// line of rail, showing text in the color rail. It is no element.
func (s *Shell) planeDropLabel(c *ui.Context, text string) {
	pad := [4]float32{s.step("u-2"), float32(s.options.Declared.ChromeNumber("drop-label-pad-x", "px")), s.step("u-2"), float32(s.options.Declared.ChromeNumber("drop-label-pad-x", "px"))}
	ui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.step("r-2")).Background(s.palette.Bg).Border(s.palette.BorderWidth, s.palette.Rail).Children(func() {
		ui.Text(c, text).IgnoreInput(true).SingleLine().Font(s.fontToken("font")).FontSize(s.textBody()).FixedLineHeight(lineBox(s.textBody(), s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.textBody() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Rail)
	})
}

// generated:end planeDropLabel

// generated:begin layerChipGhost by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// layerChipGhost draws the chip ghost of a drag of the chip of a layer: a copy of the chip, its grip and the title of the layer, at the
// point of the drag, which takes no pointer as the element name labelled by label: a row, and each nested part draws its items. It returns
// the row, which its caller places.
func (s *Shell) layerChipGhost(c *ui.Context, name, label, title, grip string, children func(), left, top float32, lifted bool) ui.Element {
	var row ui.Element
	ui.Overlay(c, func() {
		row = ui.Row(s.binder.Name(c, name, "")).Padding(s.step("u-1"), s.step("u-4"), s.step("u-1"), s.step("u-3")).IgnoreInput(true).AlignItems(ui.Center).Gap(s.metrics.setChipGap).Background(s.palette.Bg).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.metrics.setRChip).Shadow(0, float32(s.options.Declared.ChromeNumber("ghost-shadow-y", "px")), float32(s.options.Declared.ChromeNumber("ghost-shadow-blur", "px")), 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("ghost-shadow-opacity", "")))).Absolute().Left(left).Top(top).ZIndex(40).Role(ui.RoleGroup).Label(label)
		if lifted {
			row.Opacity(float32(s.options.Declared.ChromeNumber("ghost-opacity", "")))
		}
		row.Children(func() {
			ui.Icon(c, s.declaredIcon(grip, "design")).Size(s.metrics.setTextHelp, s.metrics.setTextHelp).TextColor(s.palette.Muted)
			ui.Text(c, title).SingleLine().Font(s.fontToken("font")).FontSize(s.metrics.setTextXs).FixedLineHeight(lineBox(s.metrics.setTextXs, s.metrics.lineHeight)).FontWeight(s.weight("weight-strong")).LetterSpacing(s.metrics.setTextXs * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(s.palette.Fg)
			children()
		})
	})
	return row
}

// generated:end layerChipGhost

// generated:begin planeDivider by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeDivider draws the grab area of a boundary of the plane over the edges of the cards beside it, with its grip at its center at rect in
// c, the element name of the role splitter that the press of command binds under key, with the resize cursor of axis; input takes its
// gestures, the double press and the drag. It returns its grip, sp-grip-thickness across and sp-grip-length along the line at the center of
// rect, in muted at sp-grip-mix and in focus under the pointer, the focus of the keys or while held, and grip.
func (s *Shell) planeDivider(c *ui.Context, rect ui.Rect, name, command, key, axis string, grip, held bool, input func(ui.InputEvent) bool) (ui.Rect, ui.Color, bool) {
	axis = s.choiceOr("planeDivider", "axis", axis, "x", "x", "y")
	s.binder.Control(c, name, command, key)
	cursor, across, along := ui.CursorResizeEW, s.metrics.spGripThickness, s.metrics.spGripLength
	if axis == "y" {
		cursor, across, along = ui.CursorResizeNS, along, across
	}
	// The focus stays where it is under a press, as a press on a divider is a drag and not a move of the keys.
	box := ui.Box(c).Role(ui.RoleSplitter).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).ZIndex(4).Cursor(cursor).Focusable().KeepFocus().FocusRing(false).
		HandleInput(input)
	color := faded(s.palette.Muted, s.chromePercent("sp-grip-mix"))
	if box.Hovered() || box.FocusVisible() || held {
		color = s.palette.Focus
	}
	color = box.AnimateColor("grip", color, ui.Animation{Duration: s.metrics.gripTransition})
	return ui.Rect{X: rect.X + (rect.W-across)/2, Y: rect.Y + (rect.H-along)/2, W: across, H: along}, color, grip
}

// planeDividerGrip paints the grip that planeDivider returned, moved by dx and dy, with p, round at its ends.
func planeDividerGrip(p *ui.Painter, grip ui.Rect, color ui.Color, dx, dy float32) {
	grip.X += dx
	grip.Y += dy
	p.Fill(grip, color, min(grip.W, grip.H)/2)
}

// generated:end planeDivider

// generated:begin planeStage by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// planeStage draws the edge of the stage around the plane along the edge of rect in c: a line of the border width in rule with the radius
// r-rail, none at the seam. It takes no pointer.
func (s *Shell) planeStage(c *ui.Context, rect ui.Rect) {
	border, radius := s.palette.BorderWidth, s.palette.Radius+s.palette.HalfGap()
	if s.palette.Seam() {
		radius = 0
	}
	ui.Box(c).Absolute().Left(rect.X).Top(rect.Y).Size(rect.W, rect.H).BorderWidth(border, border, border, border).
		BorderColor(s.palette.Rule).Radius(radius).PassThrough()
}

// planeStageShare is how far the edge of the stage around the plane lies on the line of its neighbour on each side while the cards share
// one line: the border width on top, left while inworkscreenafterprojectcolumn, and none with a gap.
func (s *Shell) planeStageShare(inworkscreenafterprojectcolumn bool) (top, right, bottom, left float32) {
	if !s.palette.Seam() {
		return 0, 0, 0, 0
	}
	top = s.palette.BorderWidth
	if inworkscreenafterprojectcolumn {
		left = s.palette.BorderWidth
	}
	return top, right, bottom, left
}

// generated:end planeStage

// generated:begin groupHead by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// groupHead draws the header band of a group card in the head color of its group with the line under it as the element name, which is also
// its label of the item item: a row, and children draws its items.
func (s *Shell) groupHead(c *ui.Context, name, item string, height float32, head, line ui.Color, children func()) {
	ui.Row(s.binder.Name(c, name, item)).Height(height).Shrink(0).Padding(0, s.metrics.cardHeadPad+s.palette.CardBorder(), 0, s.metrics.cardHeadPad+s.palette.CardBorder()).AlignItems(ui.Center).Gap(s.metrics.cardHeadGap).Background(head).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(line).Clip().Role(ui.RoleGroup).Label(name).Children(children)
}

// generated:end groupHead
// generated:begin groupName by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// groupName draws the name of a group card in its header, which fills the room of the header outside its controls: a press clears the
// focus, a double press renames the group card and a drag moves it. It is the button name that runs command with params under key, which
// keeps the focus where it is, grows over the room of its holder and shows text at its start, in one line of text-small-at-base in fg2 cut
// with an ellipsis, tab-pad-x inside each end and none at the start while lead is set, with the grab cursor. double takes its double press
// and input its drag.
func (s *Shell) groupName(c *ui.Context, name, command, key string, params any, text string, lead bool, fold bool, double func(ui.Element), input func(ui.InputEvent) bool) {
	pad := s.metrics.tabPadX
	start := pad
	if lead {
		start = 0
	}
	if fold {
		pad, start = 0, 0
	}
	handle := s.binder.Press(c, name, command, key, params).Role(ui.RoleButton).Label(text).Tooltip(text).Cursor(ui.CursorGrab).KeepFocus().
		Grow(1).Shrink(1).Row().Justify(ui.Start).AlignItems(ui.Center).Padding(0, pad, 0, start)
	double(handle)
	handle.HandleInput(input)
	handle.Children(func() {
		ui.Text(c, text).SingleLine().Ellipsis("…").MinWidth(0).Shrink(1).FontSize(s.textSmall()).TextColor(s.palette.Fg2)
	})
}

// generated:end groupName

// generated:begin cardToolRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardToolRow draws the framed row of the tools of a card or group head, which keeps its width at the end of the head: a row of no element
// name, and children draws its items.
func (s *Shell) cardToolRow(c *ui.Context, children func(), aftercardoverlayrow bool) {
	row := ui.Row(c).Shrink(0).Margin(0, 0, 0, ui.Auto).Padding(s.metrics.cardActsPad, s.metrics.cardActsPad, s.metrics.cardActsPad, s.metrics.cardActsPad).AlignItems(ui.Center).Gap(s.metrics.cardActsGap).BorderWidth(s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth, s.palette.BorderWidth).BorderColor(s.palette.Edge).Radius(s.step("r-2"))
	if aftercardoverlayrow {
		row.Margin(0, 0, 0, 0)
	}
	row.Children(children)
}

// generated:end cardToolRow

// generated:begin cardTabStrip by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardTabStrip draws the strip of the tabs of a card head, which takes the room that the head leaves and scrolls its tabs along its line
// with no bar: a row of no element name, and children draws its items.
func (s *Shell) cardTabStrip(c *ui.Context, children func(), strip *ui.ScrollState) {
	ui.ScrollHorizontal(c).Scrollbars(false).TrackScroll(strip).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Children(func() {
		ui.Row(c).AlignItems(ui.Center).Gap(s.metrics.cardTabsGap).FillHeight().Children(children)
	})
}

// generated:end cardTabStrip

// generated:begin spaceRow by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// spaceRow draws the row of the space tabs above the plane, a band of bg1 with the line under it: a row of no element name, and children
// draws its items.
func (s *Shell) spaceRow(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).Padding(s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-pad-y", "px"))), s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-pad-x", "px"))), s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-pad-y", "px"))), s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-pad-x", "px")))).Height(s.spaceRowHeight()).AlignItems(ui.Center).Gap(s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-gap", "px")))).Background(s.palette.Bg1).BorderWidth(0, 0, s.palette.BorderWidth, 0).BorderColor(s.palette.Line).Clip().Children(children)
}

// spaceRowHeight is the height of the row of the space tabs above the plane, a band of bg1 with the line under it: the chrome height
// space-tab-h and the line bw between the top and the bottom side of its padding, which a layout reads.
func (s *Shell) spaceRowHeight() float32 {
	return s.frameLength(s.metrics.spaceTabH) + s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-pad-y", "px"))) + s.frameLength(float32(s.options.Declared.ChromeNumber("space-tabs-pad-y", "px"))) + s.palette.BorderWidth
}

// generated:end spaceRow

// generated:begin cardHeadButton by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardHeadButton draws a button of a card or group head, the declared icon in the box of card-button: the declared icon icon at the named
// stroke icon in the color muted, and label is its name and its tooltip. It presses the command command with params under the element name
// name.
func (s *Shell) cardHeadButton(c *ui.Context, name, command, label, tip, icon, item string, params any, pressed, disabled bool) ui.Element {
	tooltip := label
	if tip != "" {
		tooltip = tip
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(label).Tooltip(tooltip).Cursor(ui.CursorPointer).Checked(pressed).Disabled(disabled).DimDisabled(false)
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	button.Size(s.metrics.cardButton, s.metrics.cardButton).Shrink(0).Center().Radius(s.step("r-2"))
	color := s.palette.Muted
	if disabled {
		button.Opacity(float32(s.options.Declared.ChromeNumber("disabled-opacity", ""))).Cursor(ui.CursorNotAllowed)
	}
	if pressed {
		color = s.palette.Focus
	}
	// The hover draws the icon in the token fg and the background in inset.
	if button.Hovered() && !disabled {
		color = s.palette.Fg
		button.Background(faded(s.palette.Fg, s.metrics.insetMix))
	}
	if pressed {
		color = s.palette.Focus
	}
	button.Children(func() {
		size := s.metrics.cardIcon
		ui.Icon(c, s.halfIcon(icon, "icon", "card-act-half-opacity")).Size(size, size).TextColor(color)
	})
	return button
}

// generated:end cardHeadButton

// generated:begin cardTabClose by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardTabClose draws the ✕ close mark of a card tab: a button of the small text in the color of the tab, faint at rest and opaque under the
// pointer, showing label in the color color. It presses the command command with params under the element name name.
func (s *Shell) cardTabClose(c *ui.Context, name, command, label, item, title, accessible string, params any, color ui.Color) ui.Element {
	background := ui.Color{}
	spoken := label
	if accessible != "" {
		spoken = accessible
	}
	button := s.binder.Press(c, name, command, item, params).Role(ui.RoleButton).Label(spoken).Tooltip(title).Cursor(ui.CursorPointer).AlignItems(ui.Center).Padding(0, s.metrics.tabXPad, 0, s.metrics.tabXPad).Opacity(float32(s.options.Declared.ChromeNumber("tab-x-opacity", ""))).Radius(s.step("r-2"))
	s.partFocus(button, button.FocusVisible(), s.step("r-2"))
	// The hover draws the background in no at tab-x-hover-mix (packages/workbench/app.css .tab__x:hover).
	hovered := button.Hovered()
	if hovered {
		button.Opacity(float32(s.options.Declared.ChromeNumber("opaque", "")))
		background = faded(s.palette.No, s.chromePercent("tab-x-hover-mix"))
	}
	button.Background(background)
	button.Children(func() {
		ui.Text(c, label).SingleLine().Font(s.fontToken("font")).FontSize(s.textSmall()).FixedLineHeight(s.lineUp(s.textSmall(), s.metrics.lineHeightTight)).FontWeight(s.weight("weight-regular")).LetterSpacing(s.textSmall() * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)
	})
	return button
}

// generated:end cardTabClose

// generated:begin cardLineHold by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardLineHold draws the holder of the notice line of a card status line across its width, which the pointer or the keyboard focus holds: a
// row of no element name, and children draws its items.
func (s *Shell) cardLineHold(c *ui.Context, children func()) {
	ui.Row(c).Shrink(0).FillWidth().AlignItems(ui.Stretch).Children(children)
}

// generated:end cardLineHold

// generated:begin cardSpecSurface by scripts/generate-components.mjs from docs/spec/components/card.json; edit the spec, not this block

// cardSpecSurface draws the root of a spec surface of a plugin in its slot, which fills the slot and holds the tree that the renderer
// draws, so a Column of fill in it takes the height left by its siblings: a row of no element name, and children draws its items.
func (s *Shell) cardSpecSurface(c *ui.Context, children func()) {
	ui.Column(c).FillHeight().FillWidth().Children(children)
}

// generated:end cardSpecSurface
