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
		// The panel places the card, the generated pickerLayer of docs/spec/components/menu.json, one anchor gap below its anchor; a layer
		// whose items stand in groups is the grouped card.
		panel.Margin(metrics.anchorGap, 0, 0, 0).KeepAll().Children(func() {
			s.pickerLayer(c, "core.picker.layer", layer.title, func() {
				// A layer without a question, such as the menu of a tab without a title, draws no head, so it opens with no empty first row.
				if layer.title != "" {
					s.pickerHead(c, layer.title)
				}
				s.drawPickerList(c)
			}, len(layer.groups) > 0, false)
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

// drawPickerList draws the items of the layer in a scroll area, with the heading of each group before its first item.
func (s *Shell) drawPickerList(c *ui.Context) {
	layer := &s.picker
	layer.focusedItem = nil
	ui.Scroll(c).Grow(1).Column().ThinScrollbars(true).Children(func() {
		heading := ""
		for index, item := range layer.items {
			if item.Group != heading {
				heading = item.Group
				s.drawPickerGroup(c, heading)
			}
			s.drawPickerItem(c, index, item)
		}
	})
}

// drawPickerGroup draws the heading of a group, pickerGroup of the spec: the map of the plane and the name, keyed by the group
// (docs/spec/host-parity.md#structure-fields). It does not receive presses.
func (s *Shell) drawPickerGroup(c *ui.Context, id string) {
	group := s.pickerGroupOf(id)
	s.pickerGroup(c, id, group.Map, pickerMapBox, group.Name, func() {}, group.Depth)
}

// drawPickerItem draws an item of the layer, the item pickerItem of the spec at the depth of its heading, its icon slot as wide as the
// map of a heading in a grouped layer (docs/spec/host-parity.md#structure-fields). The item that the layer opens on takes the keys, the
// item of core.picker.focus takes the focus in the next frame, and the item that a key focused draws the highlighted look while it holds
// the focus, as Element.Focus of mygo leaves the focus-visible state as the last input left it.
func (s *Shell) drawPickerItem(c *ui.Context, index int, item pickerItem) {
	name := item.Expose
	if name == "" {
		name = "core.picker.item"
	}
	s.pickerItem(c, name, "core.picker.pick", item.Key, item.Name, item.Icon, item.iconBox(), item.Mark, map[string]int{"index": index}, item.Active,
		len(s.picker.groups) > 0, s.pickerDepth(item), func(button ui.Element) bool {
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
			return s.picker.keyedItem != nil && *s.picker.keyedItem == index && button.Focused()
		})
}

// pickerGroup is a heading of a grouped layer: its name, its tree depth, and its map of the plane.
type pickerGroup struct {
	ID, Name string
	Depth    int
	// Map is the SVG elements of the map of the plane in the box pickerMapBox.
	Map string
}

// pickerMapBox is the view box of the map of a plane, the box of the map of the page (fillPicker of packages/workbench/picker-layer.js).
var pickerMapBox = fmt.Sprintf("0 0 %d %d", pickerMapWidth, pickerMapHeight)

// planeMap is the map of a group heading, the SVG elements of the cards of the plane in pickerMapBox, with the card own filled.
func (s *Shell) planeMap(cards []layout.SlicedCard, own string) string {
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
	return elements.String()
}

// iconCache holds each parsed icon by the text that it was parsed from, so a frame parses an icon once.
type iconCache map[string]*ui.SVG
