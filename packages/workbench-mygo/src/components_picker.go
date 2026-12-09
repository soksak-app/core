package workbench

import (
	"fmt"
	"strings"

	"github.com/egoist/mygo/ui"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// drawPickerLayer draws the popover of the open layer of width by height at its anchor, or at its position when the anchor is not drawn,
// and returns whether the popover stays open: a press outside it and each key of a workbench row of core.picker.close in the shortcut
// table, Escape, Tab and Shift+Tab, close it (docs/spec/exposure.md#keyboard-shortcuts).
func (s *Shell) drawPickerLayer(c *ui.Context, width, height float32, metrics pickerMetrics) bool {
	layer := &s.picker
	anchor, attached := layer.drawn[layer.anchor]
	open := true
	ui.PopoverBase(c, anchor, &open, func(panel ui.Element) {
		s.binder.Watched(panel)
		switch {
		case attached && layer.start:
			panel.AttachTo(anchor, ui.AnchorBottomStart, ui.AnchorTopStart)
		case attached:
			panel.AttachTo(anchor, ui.AnchorBottomEnd, ui.AnchorTopEnd)
		default:
			panel.Absolute().Left(min(layer.x, max(0, width-metrics.maxW))).Top(min(layer.y, max(0, height-metrics.maxH)))
		}
		maxW, maxH := metrics.maxW, metrics.maxH
		if len(layer.groups) > 0 {
			maxW, maxH = metrics.groupedMaxW, min(metrics.groupedMaxH, height-metrics.groupedMargin)
		}
		lineHeight := s.options.Declared.ChromeNumber("line-height", "px")
		panel.Margin(metrics.anchorGap, 0, 0, 0).KeepAll().MinWidth(metrics.minW).MaxWidth(maxW).MaxHeight(maxH).Column().Padding(metrics.outerPad).LineHeight(float32(lineHeight)).
			Background(s.palette.Card).Border(s.palette.BorderWidth, s.palette.Edge).Radius(s.radiusMiddle()).Label(layer.title).
			Shadow(0, metrics.shadowY, metrics.shadowBlur, 0, ui.RGBA(0, 0, 0, metrics.shadowAlpha)).Children(func() {
			// A layer without a question, such as the menu of a tab without a title, draws no head, so it opens with no empty first row.
			if layer.title != "" {
				s.drawPickerHead(c, layer.title, metrics)
			}
			s.drawPickerList(c, metrics)
		})
		// The focus stands in the layer, so the panel takes each key of a row of core.picker.close ahead of the move of the focus by Tab.
		for _, row := range s.keys.rowsOf("core.picker.close") {
			if panel.Shortcut(row.mods, row.key) {
				open = false
			}
		}
	})
	return open
}

// drawPickerHead draws the question of the layer over its items, in the caption style with the section tracking.
func (s *Shell) drawPickerHead(c *ui.Context, title string, metrics pickerMetrics) {
	ui.Box(c).Padding(metrics.headTop, metrics.headX, metrics.headBottom, metrics.headX).Children(func() {
		ui.Text(c, title).FontSize(metrics.caption).LetterSpacing(metrics.caption * s.sectionTracking()).TextColor(s.palette.Muted)
	})
}

// drawPickerList draws the items of the layer in a scroll area, with the heading of each group before its first item.
func (s *Shell) drawPickerList(c *ui.Context, metrics pickerMetrics) {
	layer := &s.picker
	layer.focusedItem = nil
	ui.Scroll(c).Grow(1).Column().ThinScrollbars(true).Children(func() {
		heading := ""
		for index, item := range layer.items {
			if item.Group != heading {
				heading = item.Group
				s.drawPickerGroup(c, heading, metrics)
			}
			s.drawPickerItem(c, index, item, metrics)
		}
	})
}

// drawPickerGroup draws the heading of a group, the row pickerGroup of the spec: the map of the plane and the name, in the text of the
// heading (docs/spec/host-parity.md#structure-fields). It does not receive presses.
func (s *Shell) drawPickerGroup(c *ui.Context, id string, metrics pickerMetrics) {
	group := s.pickerGroupOf(id)
	s.pickerGroup(c, func() {
		slot := ui.Box(s.binder.Name(c, "core.picker.group-icon", id)).Size(metrics.groupedIcon, metrics.iconH).Role(ui.RoleGroup).Label(group.Name).Center().AlignItems(ui.Center)
		slot.Children(func() {
			ui.Icon(c, group.Map).Size(metrics.groupedIcon, metrics.groupedIcon*pickerMapHeight/pickerMapWidth).TextColor(s.palette.Muted)
		})
		ui.Text(s.binder.Name(c, "core.picker.group-name", id), group.Name).FontSize(s.frameLength(s.step("size-small"))).SingleLine().Ellipsis("…").TextColor(s.palette.Muted)
	}, group.Depth)
}

// drawPickerItem draws an item of the layer.
func (s *Shell) drawPickerItem(c *ui.Context, index int, item pickerItem, metrics pickerMetrics) {
	name := item.Expose
	if name == "" {
		name = "core.picker.item"
	}
	ui.Box(c).FillWidth().Children(func() {
		row := ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(metrics.gap).
			Padding(metrics.itemPadY, metrics.pad, metrics.itemPadY, metrics.pad+float32(s.pickerDepth(item))*metrics.indent).Radius(s.radiusSmall())
		// The press lies over the row, since the element tree holds no element inside a button and the icon and the name are elements.
		button := s.binder.Press(c, name, "core.picker.pick", item.Key, map[string]int{"index": index})
		// .picker__item:focus-visible: the look of a hovered item, without an outline.
		button.Absolute().Left(0).Top(0).Right(0).Bottom(0).Label(item.Name).FocusRing(false)
		if index == s.pickerTakesFocus() {
			button.AutoFocus()
		}
		if s.picker.focusItem != nil && *s.picker.focusItem == index {
			button.Focus()
			s.picker.focusItem = nil
			s.picker.keyedItem = &index
		}
		if button.Focused() {
			s.picker.focusedItem = &index
		}
		keyed := s.picker.keyedItem != nil && *s.picker.keyedItem == index && button.Focused()
		switch {
		case button.Hovered() || button.FocusVisible() || keyed:
			row.Background(faded(s.palette.Fg, s.metrics.chipHoverMix))
		case item.Active:
			// The active item draws acc-soft of the quick pick of the design (docs/spec/host-parity.md#structure-fields).
			row.Background(s.palette.AccSoft)
		}
		row.Children(func() {
			slot := ui.Box(s.binder.Name(c, "core.picker.item-icon", item.Key)).Size(s.pickerCell(metrics), metrics.iconH).Role(ui.RoleGroup).Label(item.Name).Center().AlignItems(ui.Center)
			slot.Children(func() {
				if icon := s.pickerIcon(item.Icon); icon != nil {
					ui.Icon(c, icon).Size(metrics.icon, metrics.iconH)
				}
			})
			ui.Text(s.binder.Name(c, "core.picker.item-name", item.Key), item.Name).FontSize(metrics.control).SingleLine().Ellipsis("…")
			// The exposed name is intrinsic. The note stands as .picker__item small of app.css: one gap after the name, its own
			// note gap, and the spare row space before the mark (margin-left:auto), also when the item has no mark.
			ui.Row(c).Grow(1).Justify(ui.End).AlignItems(ui.Center).PaddingStart(metrics.noteGap).Children(func() {
				if item.Mark != "" {
					ui.Text(c, item.Mark).FontSize(metrics.caption).TextColor(s.palette.Muted)
				}
			})
		})
	})
}

// pickerGroup is a heading of a grouped layer: its name, its tree depth, and its map of the plane.
type pickerGroup struct {
	ID, Name string
	Depth    int
	Map      *ui.SVG
}

// planeMap is the icon of a group heading: the cards of the plane, with the card own filled.
func (s *Shell) planeMap(cards []layout.SlicedCard, own string, metrics pickerMetrics) *ui.SVG {
	var elements strings.Builder
	sx, sy := pickerMapWidth/s.plane.Width(), pickerMapHeight/s.plane.Height()
	for _, card := range cards {
		rect, _ := s.plane.Rect(card.ID) // silent: the card comes from the slices of this plane.
		fill := "none"
		if card.ID == own {
			fill = "currentColor"
		}
		fmt.Fprintf(&elements, `<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" rx=".6" fill="%s"/>`, rect.X*sx, rect.Y*sy, rect.W*sx, rect.H*sy, fill)
	}
	// The map is no declared icon: its box is the box of the map of the page (fillPicker of packages/workbench/picker-layer.js) and its lines
	// stroke at picker-group-stroke.
	return s.parsedIcon(fmt.Sprintf(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" fill="none" stroke="currentColor" stroke-width="%g" stroke-linecap="round" stroke-linejoin="round">%s</svg>`,
		pickerMapWidth, pickerMapHeight, metrics.groupStroke, elements.String()))
}

func (s *Shell) dialogScrim() ui.Color {
	return ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("scrim-alpha", "px")))
}

// pickerIcon returns the icon of the SVG elements of an item, or nil for an item without one. An icon that does not parse shows
// its error, since the manifest reader of the plugin holds the form of these elements.
func (s *Shell) pickerIcon(elements string) *ui.SVG {
	if elements == "" {
		return nil
	}
	if icon, ok := s.icons[elements]; ok {
		return icon
	}
	icon, err := ui.ParseSVG([]byte(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round">` + elements + `</svg>`))
	if err != nil {
		s.fail(fmt.Errorf("icon %s: %w", elements, err))
	}
	s.icons[elements] = icon
	return icon
}

// iconCache holds each parsed icon by the text that it was parsed from, so a frame parses an icon once.
type iconCache map[string]*ui.SVG
