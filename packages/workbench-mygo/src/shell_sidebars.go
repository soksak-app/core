package workbench

import (
	"encoding/json"
	"fmt"
	"math"
	"slices"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// focusedSurface returns the active tab of the focused card, which a window sidebar of its plugin follows.
func (s *Shell) focusedSurface() FocusedSurface {
	card, ok := s.findCard(s.focused)
	if !ok || s.isGroup(s.focused) {
		return FocusedSurface{}
	}
	// silent: a card whose data cannot be read shows its error in its place, and has no tab to follow.
	data, _ := s.readCard(card)
	if data == nil || data.ActiveTab() == nil {
		return FocusedSurface{}
	}
	active := data.ActiveTab()
	return FocusedSurface{Card: s.focused, Tab: active.ID, Plugin: active.Plugin}
}

// drawSidebarCard draws a fixed sidebar of the window at its rectangle of the plane. It has no head row: the sections start at the
// top, and the frame of the sidebar ends in the status line that describes the slot. originX and originY are the origin of the plane in the window.
func (s *Shell) drawSidebarCard(c *ui.Context, id string, rect layout.Rect, inset, originX, originY float32) {
	frame, err := s.sidebars.Frame(id, s.opened().ActiveSpaceID, s.focusedSurface())
	if err != nil {
		s.errors.Show(id, err.Error(), "")
		return
	}
	frame.Scope = s.settings.Source(id)
	// The head shows the place of the side in sidebarOrder, counted from 1 (docs/spec/external-sidebars.md#sidebar-head-and-edge).
	frame.Number = slices.Index(s.sidebarOrder(), id) + 1
	// The border takes its width from every edge of the card, so the set with its status line stands in what lies inside it.
	edge := float64(s.palette.CardBorder())
	box := layout.Rect{X: rect.X + float64(originX) + edge, Y: rect.Y + float64(originY) + edge, W: rect.W - 2*edge, H: rect.H - 2*edge}
	// The frame of the window sidebar is sidebarWindow of the spec; the press on it sets the scope of the card (placeInput).
	s.sidebarWindow(c, "core.card", id, id, func(hovered bool) {
		sidebarContent(c, box, func() { s.sidebars.Draw(c, frame, box, hovered) })
	}, float32(rect.X)+inset, float32(rect.Y)+inset, float32(rect.W), float32(rect.H)).ObserveInput(s.placeInput(CardScope(id)))
}

// keepHiddenSidebars seats, not visible, the sections of each window sidebar of a side with a choice that the frame did not draw: its
// switch is off or a fullscreen card hides it. The frame then holds their section surfaces, so the host keeps their views hidden and a
// show places them again without a new view (docs/spec/plugins.md#sections).
func (s *Shell) keepHiddenSidebars(c *ui.Context) {
	space, focused := s.opened().ActiveSpaceID, s.focusedSurface()
	for _, side := range s.sidebars.Sides() {
		seats, err := s.sidebars.HiddenSeats(side, space, focused)
		if err != nil {
			s.fail(err)
			return
		}
		for _, seat := range seats {
			s.drawSectionSeat(c, seat)
		}
	}
}

// gripThreshold is the movement in points that tells a drag from a press.
const gripThreshold = 3

// panelShapes are the icons of the sides in the 16 point box of a picker item.
var panelShapes = map[layout.Side]string{
	"top":    `<rect width="12" height="12" x="2" y="2" rx="1.5"/><path d="M2 6h12"/>`,
	"bottom": `<rect width="12" height="12" x="2" y="2" rx="1.5"/><path d="M2 10h12"/>`,
	"left":   `<rect width="12" height="12" x="2" y="2" rx="1.5"/><path d="M6 2v12"/>`,
	"right":  `<rect width="12" height="12" x="2" y="2" rx="1.5"/><path d="M10 2v12"/>`,
}

// cardSideParam is the parameter of the card sidebar commands.
type cardSideParam struct {
	Card string  `json:"card"`
	Side string  `json:"side"`
	Set  string  `json:"set,omitempty"`
	Size float64 `json:"size,omitempty"`
	// Shown is the state that core.card.sidebar.show names; it stays raw, so a value that is no boolean is refused by its own text.
	Shown json.RawMessage `json:"shown,omitempty"`
}

// cardSide is a side that a card shows.
type cardSide struct {
	set   *SidebarSet
	shown layout.PresentedSidebar
}

// cardSides are the sides of a card in a build.
type cardSides struct {
	owner   FocusedSurface
	divider float32
	shown   map[layout.Side]cardSide
	// fold is the status line text of the sides folded for lack of space.
	fold string
}

// extent is what side takes of the card on its axis: its shown size, or the divider of a folded side.
func (sides cardSides) extent(side layout.Side) float32 {
	current, ok := sides.shown[side]
	switch {
	case !ok:
		return 0
	case current.shown.Collapsed || current.shown.ShownSize == nil:
		return sides.divider
	}
	return float32(*current.shown.ShownSize)
}

// heldGrip is a press on the grip of a side, in window coordinates.
type heldGrip struct {
	item    string
	x, y    float64
	base    float64
	folded  bool
	dragged bool
}

// sidebarSizes returns the sizes of a card sidebar that the settings hold.
func (s *Shell) sidebarSizes() layout.SidebarDefaults {
	number := func(key string) float64 {
		value, _ := s.settings.Value(key).(float64) // silent: the store checks that each of these settings is a number.
		return value
	}
	return layout.SidebarDefaults{Size: number("sidebarWidth"), Min: number("sidebarMinWidth"), Max: number("sidebarMaxWidth")}
}

// presentCard returns the sides that the card shows in rect.
func (s *Shell) presentCard(id string, data *layout.CardData, rect layout.Rect) (map[layout.Side]layout.PresentedSidebar, error) {
	requested := map[layout.Side]layout.SidebarRequest{}
	for _, side := range layout.SidebarSides {
		current, err := layout.EffectiveSidebar(id, data, side, s.sidebarSizes(), s.linkedSide(data, side), s.sidebars.holdsSet)
		if err != nil {
			return nil, err
		}
		if current != nil {
			requested[side] = layout.SidebarRequest{Set: &current.Set, Size: current.Size, Collapsed: current.Collapsed}
		}
	}
	sizes := s.sidebarSizes()
	return layout.PresentSidebars(requested, rect, layout.SidebarMetrics{Header: float64(s.metrics.headH), Footer: float64(s.metrics.footH),
		Border: float64(s.palette.BorderWidth), Divider: s.sidebars.divider, Minimum: layout.AxisSize{Width: s.plane.MinWidth(), Height: s.plane.MinHeight()}, SidebarMinimum: sizes.Min},
		s.operated[id])
}

// linkedSide returns the set that the plugin of the active tab links to side.
func (s *Shell) linkedSide(data *layout.CardData, side layout.Side) *string {
	active := data.ActiveTab()
	if active == nil {
		return nil
	}
	return s.sidebars.linkedCard(side, active.Plugin)
}

// cardSides returns the sides of the card in rect.
func (s *Shell) cardSides(id string, data *layout.CardData, rect layout.Rect) (cardSides, error) {
	presented, err := s.presentCard(id, data, rect)
	if err != nil {
		return cardSides{}, err
	}
	sides := cardSides{owner: FocusedSurface{Card: id}, divider: float32(s.sidebars.divider), shown: map[layout.Side]cardSide{},
		fold: layout.SpaceFoldText(presented)}
	if active := data.ActiveTab(); active != nil {
		sides.owner.Tab, sides.owner.Plugin = active.ID, active.Plugin
	}
	for side, shown := range presented {
		// presentCard presents only the sides whose set the settings hold (layout.EffectiveSidebar).
		sides.shown[side] = cardSide{set: s.sidebars.set(*shown.Set), shown: shown}
	}
	return sides, nil
}

// drawCardSide draws a side of a card at place, in the body of the card whose top left stands at originX and originY of the window.
func (s *Shell) drawCardSide(c *ui.Context, id string, sides cardSides, side layout.Side, originX, originY float32, place layout.Rect) {
	current, ok := sides.shown[side]
	if !ok {
		return
	}
	x, y := originX+float32(place.X), originY+float32(place.Y)
	width, height := float32(place.W), float32(place.H)
	frame := s.sidebars.CardFrame(current.set, s.opened().ActiveSpaceID, side, sides.owner)
	// The body of the side is the generated sidebarCard, which its place in the card holds (F1987-42.16).
	s.sidebarCard(c, func() {
		if current.shown.Collapsed {
			s.sidebars.Hide(c, frame)
		} else {
			// The frame is drawn in the box of the sidebarCard inside the line of its inner edge (F1987-42.16).
			body := sideContent(layout.Rect{X: float64(x), Y: float64(y), W: float64(width), H: float64(height)}, side, float64(s.palette.BorderWidth))
			sidebarContent(c, body, func() { s.sidebars.Draw(c, frame, body, false) })
		}
		// The grip stands in the same box, on the inner edge inside the line of the sidebarCard.
		inner := sideContent(layout.Rect{X: float64(x), Y: float64(y), W: float64(width), H: float64(height)}, side, float64(s.palette.BorderWidth))
		s.drawGrip(c, id, side, current.shown, float32(inner.X), float32(inner.Y), float32(inner.W), float32(inner.H), sides.extent(side))
	}, current.shown.Collapsed, string(side)).Absolute().Left(float32(place.X)).Top(float32(place.Y)).Size(float32(place.W), float32(place.H))
}

// drawGrip draws the grip on the inner edge of a side: a drag sizes the side and a press folds or opens it.
func (s *Shell) drawGrip(c *ui.Context, id string, side layout.Side, shown layout.PresentedSidebar, x, y, width, height, extent float32) {
	divider := float32(s.sidebars.divider)
	left, top := float32(0), float32(0)
	switch side {
	case "left":
		left = width - divider
	case "top":
		top = height - divider
	}
	name := layout.SideName(side)
	title := "끌어 크기 바꾸기 · 눌러 " + name + " 사이드바 접기"
	switch {
	case shown.AutoCollapsed:
		title = "공간 부족으로 " + name + " 사이드바 자동 접힘"
	case shown.Collapsed:
		title = "눌러 " + name + " 사이드바 펼치기"
	}
	// The grip is the generated sidebarGrip on the inner edge of the side (F1987-42.15).
	s.sidebarGrip(c, ui.Rect{W: width, H: height}, "core.card.sidebar.grip", "core.card.sidebar.size", id+":"+string(side), string(side), title, shown.Collapsed,
		func(run func(params any)) func(ui.InputEvent) bool {
			return s.gripInput(id, side, float64(x+left), float64(y+top), float64(extent), shown.Collapsed, run)
		})
}

// gripInput handles the pointer on the grip of a side that stands at x and y of the window. The position of an event is relative to
// the element, which the size of the side moves in the next frame, so adding them gives the window coordinate.
func (s *Shell) gripInput(id string, side layout.Side, x, y, base float64, folded bool, size func(any)) func(ui.InputEvent) bool {
	item := id + ":" + side
	return func(event ui.InputEvent) bool {
		atX, atY := float64(event.X)+x, float64(event.Y)+y
		held := s.grip
		switch event.Kind {
		case ui.InputPointerDown:
			if event.Button != 0 {
				return false
			}
			s.grip = &heldGrip{item: item, x: atX, y: atY, base: base, folded: folded}
			return true
		case ui.InputPointerMove:
			if held == nil || held.item != item {
				return false
			}
			if !held.dragged && math.Hypot(atX-held.x, atY-held.y) < gripThreshold {
				return true
			}
			held.dragged = true
			delta := map[layout.Side]float64{"left": atX - held.x, "right": held.x - atX, "top": atY - held.y, "bottom": held.y - atY}[side]
			limits := s.sidebarSizes()
			// A folded side opens when the pointer reaches the minimum size, so the boundary does not run ahead of the pointer.
			if held.folded && held.base+delta < limits.Min {
				return true
			}
			size(cardSideParam{Card: id, Side: side, Size: min(limits.Max, max(limits.Min, held.base+delta))})
			return true
		case ui.InputPointerUp:
			if held == nil || held.item != item {
				return false
			}
			s.grip = nil
			if !held.dragged {
				s.binder.run("core.card.sidebar.toggle", cardSideParam{Card: id, Side: side})
			}
			return true
		}
		return false
	}
}

// drawSideToggles draws the header control of each side that the card shows, in the order of the sides.
func (s *Shell) drawSideToggles(c *ui.Context, id string, sides cardSides) {
	for _, side := range layout.SidebarSides {
		current, ok := sides.shown[side]
		if !ok {
			continue
		}
		open := !current.shown.Collapsed
		title := sideTitle(side, open)
		s.cardHeadButton(c, "core.card.sidebar.fold", "core.card.sidebar.toggle", title, "", "panel-"+string(side), id+":"+side, cardSideParam{Card: id, Side: side}, open, false)
	}
}

// sideTitle is the title of the header control of side.
func sideTitle(side layout.Side, open bool) string {
	if open {
		return layout.SideName(side) + " 사이드바 접기"
	}
	return layout.SideName(side) + " 사이드바 펼치기"
}

// sideItems are the items of the tool menu of a card for the sides that it shows.
func (s *Shell) sideItems(card string) ([]pickerItem, error) {
	data, err := s.cardData(card)
	if err != nil {
		return nil, err
	}
	rect, _ := s.planes.Rect(card) // silent: paneCard found the card.
	presented, err := s.presentCard(card, data, rect)
	if err != nil {
		return nil, err
	}
	var items []pickerItem
	for _, side := range layout.SidebarSides {
		if shown, ok := presented[side]; ok {
			items = append(items, pickerItem{Key: "side-" + side, Name: sideTitle(side, !shown.Collapsed), Icon: panelShapes[side], Active: !shown.Collapsed})
		}
	}
	return items, nil
}

// operate records side as the side of its axis that was operated last on the card.
func (s *Shell) operate(id string, side layout.Side) {
	axis := "height"
	if side == "left" || side == "right" {
		axis = "width"
	}
	if s.operated[id] == nil {
		s.operated[id] = map[string]layout.Side{}
	}
	s.operated[id][axis] = side
}

// registerCardSidebars registers the commands of the card sidebars.
func (s *Shell) registerCardSidebars() {
	change := func(name string, run func(id string, data *layout.CardData, value cardSideParam) error) {
		act(s, name, func(value cardSideParam) error {
			if err := s.paneCard(value.Card); err != nil {
				return err
			}
			data, err := s.cardData(value.Card)
			if err != nil {
				return err
			}
			if err := run(value.Card, data, value); err != nil {
				return err
			}
			if err := s.storeCard(value.Card, data); err != nil {
				return err
			}
			s.settle()
			return nil
		})
	}
	change("core.card.sidebar.set", func(id string, data *layout.CardData, value cardSideParam) error {
		sets, err := s.sidebars.setDocuments()
		if err != nil {
			return err
		}
		return layout.SetSidebar(id, data, value.Side, value.Set, sets)
	})
	change("core.card.sidebar.toggle", func(id string, data *layout.CardData, value cardSideParam) error {
		rect, _ := s.planes.Rect(id) // silent: paneCard found the card.
		presented, err := s.presentCard(id, data, rect)
		if err != nil {
			return err
		}
		shown, ok := presented[value.Side]
		if !ok {
			return fmt.Errorf("card %s has no %s sidebar", id, value.Side)
		}
		s.operate(id, value.Side)
		return layout.ToggleSidebar(id, data, value.Side, s.sidebarSizes(), s.linkedSide(data, value.Side), shown.Collapsed, s.sidebars.holdsSet)
	})
	// core.card.sidebar.show sets the requested fold of the side to the state that shown names and stores it as the toggle does; a side
	// whose requested state already holds changes nothing (docs/spec/example-model.md#example-model).
	act(s, "core.card.sidebar.show", func(value cardSideParam) error {
		if err := s.paneCard(value.Card); err != nil {
			return err
		}
		data, err := s.cardData(value.Card)
		if err != nil {
			return err
		}
		rect, _ := s.planes.Rect(value.Card) // silent: paneCard found the card.
		presented, err := s.presentCard(value.Card, data, rect)
		if err != nil {
			return err
		}
		side, ok := presented[value.Side]
		if !ok {
			return fmt.Errorf("card %s has no %s sidebar", value.Card, value.Side)
		}
		var shown bool
		if err := json.Unmarshal(value.Shown, &shown); err != nil {
			return fmt.Errorf("shown must be true or false")
		}
		if side.RequestedCollapsed == !shown {
			return nil
		}
		s.operate(value.Card, value.Side)
		// The toggle stores the fold opposite to the state it is given, so the state given is the fold that shown leaves.
		if err := layout.ToggleSidebar(value.Card, data, value.Side, s.sidebarSizes(), s.linkedSide(data, value.Side), shown, s.sidebars.holdsSet); err != nil {
			return err
		}
		if err := s.storeCard(value.Card, data); err != nil {
			return err
		}
		s.settle()
		return nil
	})
	change("core.card.sidebar.size", func(id string, data *layout.CardData, value cardSideParam) error {
		s.operate(id, value.Side)
		return layout.SizeSidebar(id, data, value.Side, value.Size, s.sidebarSizes(), s.linkedSide(data, value.Side), s.sidebars.holdsSet)
	})
}

// sideContent returns the box inside the side rect of a card sidebar that the line of width border on the inner edge of the side leaves,
// the line that the sidebarCard draws (F1987-42.16).
func sideContent(rect layout.Rect, side layout.Side, border float64) layout.Rect {
	switch side {
	case "left":
		rect.W -= border
	case "right":
		rect.X, rect.W = rect.X+border, rect.W-border
	case "top":
		rect.H -= border
	case "bottom":
		rect.Y, rect.H = rect.Y+border, rect.H-border
	}
	return rect
}
