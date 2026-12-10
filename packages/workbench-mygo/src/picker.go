package workbench

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/egoist/mygo/ui"

	host "github.com/soksak-app/core/packages/host/go/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The picker layer: the add, split, tool, tab and context menus of the workbench, as plane.js opens them and picker-layer.js fills
// them. It is native UI, drawn over the window (docs/spec/hosts.md#native-views).

// pickerAsk are the questions of the add menu by its tool.
var pickerAsk = map[string]string{"add": "새 탭에 무엇을 띄울까", "x": "새 위치에 무엇을 띄울까", "y": "새 위치에 무엇을 띄울까",
	"gx": "새 위치에 무엇을 띄울까", "gy": "새 위치에 무엇을 띄울까"}

// The view box of the map of a group heading (fillPicker of packages/workbench/picker-layer.js).
const pickerMapWidth, pickerMapHeight = 16, 10

// menuTools are the menus of the card head, with the tool of each and the side that its split takes.
var menuTools = map[string]struct{ tool, side string }{"add": {tool: "add"}, "split-x": {"x", "right"}, "split-y": {"y", "bottom"},
	"group-x": {"gx", "right"}, "group-y": {"gy", "bottom"}}

// toolSides are the sides of the tools that split: the splits and the group splits.
var toolSides = map[string]string{"x": "right", "y": "bottom", "gx": "right", "gy": "bottom"}

// pickerItem is an item of the layer. Expose is the element name of an item that has its own, and Icon the SVG elements of a
// 16-unit view box.
type pickerItem struct {
	Key, Name, Mark, Icon, Expose string
	// ViewBox is the view box of the elements of Icon, the box of its declared icon; "" is the 16-unit box of a plugin mark.
	ViewBox string
	Active  bool
	// Group is the id of the group heading of the item in a grouped layer.
	Group string
}

// iconBox is the view box in which the item draws its icon: the box of its icon, or the 16-unit box of a plugin mark, the default bounds
// of pickerItemElement of the page.
func (item pickerItem) iconBox() string {
	if item.ViewBox == "" {
		return "0 0 16 16"
	}
	return item.ViewBox
}

// picker is the open layer. An anchored layer stands below the element of anchor, on its start with start and on its end
// otherwise, and a layer without an anchor stands at x and y of the window.
type picker struct {
	open    bool
	title   string
	items   []pickerItem
	groups  []pickerGroup
	anchor  string
	start   bool
	x, y    float32
	pick    func(key string) error
	dismiss func()
	// drawn holds the anchors of the current frame.
	drawn map[string]ui.Element
	// focusedItem is the index of the item that held the keyboard focus in the last frame, and focusItem the index of the item that
	// core.picker.focus gives the focus in the next frame; each is nil for none.
	focusedItem, focusItem *int
	// keyedItem is the index of the item that core.picker.focus gave the focus, or nil. Element.Focus of mygo leaves the focus-visible
	// state as the last input left it, so an item that a key focused through the command draws the look of a focused item by this
	// index while it holds the focus.
	keyedItem *int
}

// pickerMetrics are the lengths of the layer, the texts of its question, its headings and its items, and the opacity of its shadow and
// the stroke of its maps.
type pickerMetrics struct {
	anchorGap, minW, maxW, maxH, outerPad, pad, icon, iconH, gap, itemPadY, headTop, headX, headBottom, noteGap, shadowY, shadowBlur, shadowAlpha float32
	indent, groupedMaxW, groupedMaxH, groupedMargin, groupedIcon, groupTop, groupBottom                                                           float32
	caption, control                                                                                                                              float32
}

// pickerSteps names the step of the scale of each length of the layer by its name in the case docs/spec/cases/picker-lengths.json, and
// pickerHeights the chrome metric of each height limit, which stays a metric until the scale has height roles.
var (
	pickerSteps = map[string]string{"minW": "w-picker-min", "maxW": "w-picker", "groupedMaxW": "w-picker-grouped", "groupedMargin": "u-12",
		"anchorGap": "u-3", "outerPad": "u-2", "shadowY": "u-6", "shadowBlur": "u-16", "headTop": "u-2", "headX": "u-4", "headBottom": "u-3",
		"gap": "u-4", "groupTop": "u-3", "groupBottom": "u-2", "pad": "u-4", "indent": "u-6", "icon": "size-lead", "iconH": "size-lead",
		"groupedIcon": "u-12", "itemPadY": "u-3", "noteGap": "u-4"}
	pickerHeights = map[string]string{"maxH": "picker-max-h", "groupedMaxH": "picker-grouped-max-h"}
)

// pickerLengths returns the lengths and the texts of the layer by their names in the case docs/spec/cases/picker-lengths.json at the
// text size size, the radius radius and the frame factor frame: the picker is chrome in no card, so each is its step of the scale, its
// chrome metric or the size setting times the chrome ratio of its text, times the frame factor (docs/spec/text-size.md#rendering).
func pickerLengths(declared *Declarations, size, radius, frame float64) map[string]float32 {
	steps := declared.Scale.Steps(size, radius)
	out := map[string]float32{}
	for name, step := range pickerSteps {
		value, ok := steps[step]
		if !ok {
			panic(fmt.Sprintf("the scale has no step %s of the picker length %s", step, name))
		}
		out[name] = float32(value * frame)
	}
	for name, metric := range pickerHeights {
		out[name] = float32(declared.ChromeNumber(metric, "px") * frame)
	}
	base := declared.ChromeNumber("text-base", "")
	out["caption"] = float32(size * declared.ChromeNumber("text-caption-at-base", "") / base * frame)
	out["control"] = float32(size * declared.ChromeNumber("text-control-at-base", "") / base * frame)
	return out
}

func (s *Shell) readPickerMetrics() pickerMetrics {
	declared := s.options.Declared
	l := pickerLengths(declared, s.settings.Value("size").(float64), s.settings.Value("radius").(float64), s.text.Frame())
	return pickerMetrics{anchorGap: l["anchorGap"], minW: l["minW"], maxW: l["maxW"], maxH: l["maxH"], outerPad: l["outerPad"], pad: l["pad"],
		icon: l["icon"], iconH: l["iconH"], gap: l["gap"], itemPadY: l["itemPadY"], headTop: l["headTop"], headX: l["headX"],
		headBottom: l["headBottom"], noteGap: l["noteGap"], shadowY: l["shadowY"], shadowBlur: l["shadowBlur"],
		shadowAlpha: float32(declared.ChromeNumber("picker-shadow-alpha", "")), indent: l["indent"], groupedMaxW: l["groupedMaxW"],
		groupedMaxH: l["groupedMaxH"], groupedMargin: l["groupedMargin"], groupedIcon: l["groupedIcon"], groupTop: l["groupTop"],
		groupBottom: l["groupBottom"], caption: l["caption"],
		control: l["control"]}
}

// anchored records element as the anchor key of this frame.
func (s *Shell) anchored(key string, element ui.Element) {
	s.picker.drawn[key] = element
}

// toggled closes the layer of anchor when it is open.
func (s *Shell) toggled(anchor string) bool {
	if !s.picker.open || s.picker.anchor != anchor {
		return false
	}
	s.closePicker()
	return true
}

// openPicker replaces the layer with a new one and returns it for what the placement adds.
func (s *Shell) openPicker(title string, items []pickerItem, pick func(key string) error) (*picker, error) {
	// A dialog surface and a modal of the workbench are never open together (docs/spec/native-modals.md).
	if err := s.dialogRefusal(); err != nil {
		return nil, err
	}
	s.closePicker()
	s.picker = picker{open: true, title: title, items: items, pick: pick, drawn: s.picker.drawn}
	s.options.Invalidate()
	return &s.picker, nil
}

// closePicker closes the layer. A question that waits for its answer learns that the layer closed without a pick.
func (s *Shell) closePicker() {
	if !s.picker.open {
		return
	}
	dismiss := s.picker.dismiss
	s.picker = picker{drawn: s.picker.drawn}
	s.options.Invalidate()
	if dismiss != nil {
		dismiss()
	}
}

// focusPickerItem moves the keyboard focus of the open layer to the next item with step 1 and to the previous item with step -1,
// wrapping at the ends of the list, as the WAI-ARIA menu pattern defines Down Arrow and Up Arrow
// (docs/spec/exposure.md#keyboard-shortcuts). With no focused item, step 1 focuses the first item and step -1 the last.
func (s *Shell) focusPickerItem(step int) error {
	if step != -1 && step != 1 {
		return fmt.Errorf("the focus step is %d, not -1 or 1", step)
	}
	if !s.picker.open {
		return errors.New("no menu is open")
	}
	count := len(s.picker.items)
	next := 0
	switch {
	case s.picker.focusedItem != nil:
		next = (*s.picker.focusedItem + step + count) % count
	case step < 0:
		next = count - 1
	}
	s.picker.focusItem = &next
	s.options.Invalidate()
	return nil
}

// pickItem chooses one item of the open layer.
func (s *Shell) pickItem(index int) error {
	if !s.picker.open {
		return errors.New("no menu is open")
	}
	if index < 0 || index >= len(s.picker.items) {
		return fmt.Errorf("the menu has no item %d", index)
	}
	key, pick := s.picker.items[index].Key, s.picker.pick
	s.picker.dismiss = nil
	s.closePicker()
	return pick(key)
}

// openAddMenu asks which plugin a new tab of the card takes, for the tool add or a split tool, under the anchor.
func (s *Shell) openAddMenu(anchor, tool, card string) error {
	items := []pickerItem{}
	for _, plugin := range s.plugins {
		if plugin.Surface {
			items = append(items, pickerItem{Key: plugin.ID, Name: plugin.Name, Mark: plugin.Mark, Icon: plugin.Icon})
		}
	}
	layer, err := s.openPicker(pickerAsk[tool], items, func(plugin string) error {
		if tool == "add" {
			_, err := s.addTab(card, plugin, nil)
			return err
		}
		if tool == "gx" || tool == "gy" {
			// Each press sends a new request, so it groups the card again where its group stands (docs/spec/groups.md#idempotency).
			s.binder.run("core.group.create", groupCreateParam{Card: card, Side: toolSides[tool], Plugin: plugin, Request: s.newGroupRequest()})
			return nil
		}
		_, err := s.splitCard(card, toolSides[tool], plugin)
		return err
	})
	if err != nil {
		return err
	}
	layer.anchor = anchor
	return nil
}

// openCardMenu opens the add or split menu of a card, and closes it when it is open.
func (s *Shell) openCardMenu(card, menu string) error {
	if err := s.paneCard(card); err != nil {
		return err
	}
	if err := s.layoutChangeable(card); err != nil {
		return err
	}
	tool, known := menuTools[menu]
	if !known {
		return fmt.Errorf("unknown menu %s", menu)
	}
	// A group header holds no add button: a group card holds no tab (docs/spec/groups.md#headers).
	if menu == "add" && s.isGroup(card) {
		return fmt.Errorf("card %s is a group; a group header has no add menu", card)
	}
	anchor := s.cardMenuElement(card, menu) + "/" + card
	if _, drawn := s.picker.drawn[anchor]; !drawn {
		return fmt.Errorf("card %s has no %s button", card, menu)
	}
	// The command is the press of the button, and a disabled button takes no press (docs/spec/groups.md#headers).
	tools := s.headTools(card)
	if s.isGroup(card) {
		tools = s.groupHeadTools(card)
	}
	for _, head := range tools {
		if head.Do == tool.tool && !head.Enabled {
			return fmt.Errorf("card %s cannot %s", card, menu)
		}
	}
	if s.toggled(anchor) {
		return nil
	}
	s.focusCard(s.planes.Focusable(card))
	s.settle()
	return s.openAddMenu(anchor, tool.tool, card)
}

// openEmptyCardMenu opens the add menu of the empty card card under the button of its body, and closes it when it is open there
// (docs/spec/example-model.md#empty-card). The menu is the one of the add tool of the head, which a narrow head folds into its ⋯ menu.
func (s *Shell) openEmptyCardMenu(card string) error {
	if s.isGroup(card) {
		return fmt.Errorf("no card %s", card)
	}
	if err := s.paneCard(card); err != nil {
		return err
	}
	data, err := s.cardData(card)
	if err != nil {
		return err
	}
	// A card whose every tab is a layer tab draws the empty state, whose button works (docs/spec/example-model.md#empty-card).
	if len(data.DrawnTabs()) > 0 {
		return fmt.Errorf("card %s is not empty", card)
	}
	if err := s.layoutChangeable(card); err != nil {
		return err
	}
	anchor := "core.card.empty-add/" + card
	if _, drawn := s.picker.drawn[anchor]; !drawn {
		return fmt.Errorf("card %s has no empty state", card)
	}
	if s.toggled(anchor) {
		return nil
	}
	s.focusCard(s.planes.Focusable(card))
	s.settle()
	return s.openAddMenu(anchor, "add", card)
}

// openCardTools opens the tool menu of a card, which holds the tools that its narrow head folds, and closes it when it is open.
func (s *Shell) openCardTools(card string) error {
	if err := s.paneCard(card); err != nil {
		return err
	}
	anchor := "core.card.tools/" + card
	if _, drawn := s.picker.drawn[anchor]; !drawn {
		return fmt.Errorf("card %s has no tool menu button", card)
	}
	if s.toggled(anchor) {
		return nil
	}
	items, err := s.sideItems(card)
	if err != nil {
		return err
	}
	tools := s.headTools(card)
	if s.isGroup(card) {
		tools = s.groupHeadTools(card)
	}
	// The header keeps the leader mark and the fullscreen toggle in the stage menu, so the menu does not hold them then; in the stage all
	// it holds them (docs/spec/groups.md#headers, docs/spec/example-model.md#card-tabs).
	kept := shownKept(s.heads[card], keptTools(tools))
	// A head that folded its overlay toggles lists them first, in their order, under their tooltips (docs/spec/plugins.md#tab-overlays).
	var toggles []tabOverlayStatus
	var tab layout.Tab
	if s.heads[card].Overlays == "menu" {
		data, err := s.cardData(card)
		if err != nil {
			return err
		}
		if active := data.ActiveTab(); active != nil {
			tab, toggles = *active, s.tabOverlays(*active)
		}
	}
	overlayItems := make([]pickerItem, 0, len(toggles))
	for i, overlay := range toggles {
		overlayItems = append(overlayItems, pickerItem{Key: fmt.Sprintf("overlay-%d", i), Name: controlsOverlayToggleTitle(overlay.Label, overlay.Shown), Active: overlay.Shown})
	}
	items = append(overlayItems, items...)
	// A group header that folded the choices of its owner lists them first, the stored choice pressed (docs/spec/groups.md#owned-groups).
	var choices []string
	if s.heads[card].Choices == "menu" {
		offered, stored := storedChoices(s.planes.Owned()[card])
		choices = offered
		choiceItems := make([]pickerItem, 0, len(offered))
		for _, choice := range offered {
			choiceItems = append(choiceItems, pickerItem{Key: "choice-" + choice, Name: choice, Active: choice == stored})
		}
		items = append(choiceItems, items...)
	}
	for _, tool := range tools {
		if tool.Enabled && !keeps(kept, tool.Do) {
			items = append(items, pickerItem{Key: tool.Do, Name: tool.Title, Icon: s.headIconElements(tool.Icon),
				ViewBox: s.options.Declared.Icons[tool.Icon].Box, Active: tool.Pressed})
		}
	}
	s.focusCard(s.planes.Focusable(card))
	s.settle()
	layer, err := s.openPicker("카드 도구", items, func(key string) error {
		// The item of a folded choice runs core.group.choice, as its segment does.
		if choice, ok := strings.CutPrefix(key, "choice-"); ok && slices.Contains(choices, choice) {
			s.binder.run("core.group.choice", map[string]any{"group": card, "choice": choice})
			return nil
		}
		// The item of a folded toggle runs the command of the toggle with its parameters.
		if index, ok := strings.CutPrefix(key, "overlay-"); ok {
			i, err := strconv.Atoi(index)
			if err != nil {
				return err
			}
			shown := !toggles[i].Shown
			s.binder.run("core.tab.overlay", tabOverlayParam{Tab: tab.ID, Overlay: toggles[i].Overlay, Shown: &shown})
			return nil
		}
		if key == "close" && s.isGroup(card) {
			return s.openGroupMenu(card, anchor)
		}
		if key == "leader" {
			s.binder.run("core.group.leader", cardParam{Card: card})
			return nil
		}
		if key == "close" {
			_, err := s.askedCloseCard(card)
			return err
		}
		if key == "fullscreen" {
			s.binder.run("core.card.fullscreen", cardParam{Card: card})
			return nil
		}
		if side, ok := strings.CutPrefix(key, "side-"); ok {
			s.binder.run("core.card.sidebar.toggle", cardSideParam{Card: card, Side: side})
			return nil
		}
		return s.openAddMenu(anchor, key, card)
	})
	if err != nil {
		return err
	}
	layer.anchor = anchor
	return nil
}

// openTabList opens the list of the tabs of a card, which its head folds, and closes it when it is open.
func (s *Shell) openTabList(card string) error {
	if err := s.paneCard(card); err != nil {
		return err
	}
	anchor := "core.card.tab-list/" + card
	if _, drawn := s.picker.drawn[anchor]; !drawn {
		return fmt.Errorf("card %s has no tab list button", card)
	}
	if s.toggled(anchor) {
		return nil
	}
	data, err := s.cardData(card)
	if err != nil {
		return err
	}
	// The tab list shows the tabs that the card draws (docs/spec/plugins.md#layers).
	tabs := data.DrawnTabs()
	active := data.ActiveTab()
	items := make([]pickerItem, 0, len(tabs))
	for _, tab := range tabs {
		// The name is the text of the tab strip, which holds the mark, so the item draws the icon of the plugin and no second mark
		// (docs/spec/example-model.md#card-tabs).
		item := pickerItem{Key: tab.ID, Name: s.tabName(tab), Active: active != nil && tab.ID == active.ID}
		if plugin := s.loadedPlugin(tab.Plugin); plugin != nil {
			item.Icon = plugin.Icon
		}
		items = append(items, item)
	}
	layer, err := s.openPicker(fmt.Sprintf("탭 %d개", len(tabs)), items, func(tab string) error {
		s.focusCard(card)
		return s.selectTab(tab)
	})
	if err != nil {
		return err
	}
	layer.anchor, layer.start = anchor, true
	return nil
}

// openSpaceApps opens the list of the tabs of the space under the button of a fullscreen card, and closes it when it is open. The groups are
// the cards in the order of reading the slicing tree, and a pick moves the full screen to the card of the tab and shows the tab.
func (s *Shell) openSpaceApps(id string) error {
	if err := s.paneCard(id); err != nil {
		return err
	}
	if s.fullscreen != id {
		return fmt.Errorf("card %s is not fullscreen", id)
	}
	anchor := "core.card.space-apps/" + id
	if s.toggled(anchor) {
		return nil
	}
	holdsTabs := func(card layout.Card) bool { return len(card.Data) > 0 && string(card.Data) != "null" }
	order := s.plane.Sliced(holdsTabs)
	groups := make([]pickerGroup, 0, len(order))
	items := []pickerItem{}
	for index, card := range order {
		data, err := s.cardData(card.ID)
		if err != nil {
			return err
		}
		groups = append(groups, pickerGroup{ID: card.ID, Name: fmt.Sprintf("카드 %d", index+1), Depth: max(0, card.Cuts-1), Map: s.planeMap(order, card.ID)})
		active := data.ActiveTab()
		for _, tab := range data.DrawnTabs() {
			item := pickerItem{Key: card.ID + "/" + tab.ID, Name: s.tabName(tab), Group: card.ID,
				Active: card.ID == id && active != nil && tab.ID == active.ID}
			if plugin := s.loadedPlugin(tab.Plugin); plugin != nil {
				item.Icon = plugin.Icon
			}
			items = append(items, item)
		}
	}
	layer, err := s.openPicker(fmt.Sprintf("스페이스 앱 %d개", len(items)), items, func(key string) error {
		card, tab, _ := strings.Cut(key, "/") // silent: the items of this layer have keys of the form card/tab.
		return s.showFullscreen(card, tab)
	})
	if err != nil {
		return err
	}
	layer.groups, layer.anchor, layer.start = groups, anchor, true
	return nil
}

// showFullscreen moves the full screen to a card and shows its tab.
func (s *Shell) showFullscreen(card, tab string) error {
	data, err := s.cardData(card)
	if err != nil {
		return err
	}
	if !slices.ContainsFunc(data.DrawnTabs(), func(held layout.Tab) bool { return held.ID == tab }) {
		return fmt.Errorf("no tab %s in card %s", tab, card)
	}
	data.SelectTab(tab)
	if err := s.storeCard(card, data); err != nil {
		return err
	}
	s.focusCard(card)
	s.fullscreen = card
	s.settle()
	return nil
}

// openSurfaceMenu opens at x and y the context menu that the plugin of a surface declares. A chosen item runs its command.
func (s *Shell) openSurfaceMenu(surface string, x, y float64) error {
	tab, err := s.tabOf(surface)
	if err != nil {
		return err
	}
	owner := s.loadedPlugin(tab.Plugin)
	if owner == nil || len(owner.Menu) == 0 {
		return fmt.Errorf("the plugin %s of surface %s declares no menu", tab.Plugin, surface)
	}
	items := make([]pickerItem, 0, len(owner.Menu))
	for _, item := range owner.Menu {
		items = append(items, pickerItem{Key: item.Command, Name: item.Title})
	}
	layer, err := s.openPicker(owner.Name, items, func(command string) error {
		s.registry.RunOn(command, nil, surface, func(_ any, err error) {
			if err != nil {
				s.fail(err)
			}
		})
		return nil
	})
	if err != nil {
		return err
	}
	layer.x, layer.y = float32(x), float32(y)
	return nil
}

// tabContextMenu opens the context menu of a tab on a right click of its button, when the menu has items. Without items the press
// does nothing, as a press outside a menu does.
func (s *Shell) tabContextMenu(button ui.Element, tab string) {
	if !button.RightClicked() || s.tabs == nil || !s.tabs.saver.Known(tab) {
		return
	}
	reasons, err := s.tabs.saver.Reasons(tab)
	if err != nil {
		s.fail(err)
		return
	}
	layer := false
	if held, err := s.tabOf(tab); err == nil {
		if plugin := s.units[held.Plugin]; plugin != nil {
			layer = plugin.Layer
		}
	}
	if len(tabMenuItems(reasons, layer)) == 0 {
		return
	}
	x, y := pointerOf(button)
	bounds := button.Bounds()
	s.binder.run("core.tab.menu", pointParam{Tab: tab, X: float64(bounds.X + x), Y: float64(bounds.Y + y)})
}

// pointerOf is the place of the pointer in element.
func pointerOf(element ui.Element) (float32, float32) {
	x, y, _ := element.PointerPosition() // silent: the third result tells that the pointer stands in the element, which a right click of it holds.
	return x, y
}

// tabOf returns the tab id of the shown plane.
func (s *Shell) tabOf(id string) (layout.Tab, error) {
	// The tab of a layer without a home is a tab of the space that no card holds (docs/spec/plugins.md#layers).
	if index := s.looseIndex(id); index >= 0 {
		return s.looseLayers[index], nil
	}
	card := s.cardOfTab(id)
	if card == "" {
		return layout.Tab{}, fmt.Errorf("no tab %s", id)
	}
	data, err := s.cardData(card)
	if err != nil {
		return layout.Tab{}, err
	}
	for _, tab := range data.TabList() {
		if tab.ID == id {
			return tab, nil
		}
	}
	return layout.Tab{}, fmt.Errorf("no tab %s", id)
}

// tabMenuItems returns the component-spec actions available for a tab: keep when unloadable and layer when declared by its plugin.
func tabMenuItems(reasons []string, layer bool) []pickerItem {
	items := make([]pickerItem, 0, 2)
	if !slices.Contains(reasons, "undeclared") && !slices.Contains(reasons, "background") {
		items = append(items, pickerItem{Key: "keep", Name: "메모리에 유지", Expose: "core.tab.menu-keep", Active: slices.Contains(reasons, "kept")})
	}
	if layer {
		items = append(items, pickerItem{Key: "layer", Name: "레이어로", Expose: "core.tab.menu-layer"})
	}
	return items
}

// openTabMenu opens at x and y the context menu of a tab.
func (s *Shell) openTabMenu(id string, x, y float64) error {
	// A tab that the window does not hold is invalid params, as the other commands of the tab memory refuse it
	// (docs/spec/exposure.md#tab-memory).
	if s.tabs == nil {
		return Refuse(InvalidParams, "unknown tab %s", strconv.Quote(id))
	}
	if err := s.tabs.saver.Tab(id); err != nil {
		return Refuse(InvalidParams, "%s", err)
	}
	reasons, err := s.tabs.saver.Reasons(id)
	if err != nil {
		return err
	}
	tab, err := s.tabOf(id)
	if err != nil {
		return err
	}
	unit := s.units[tab.Plugin]
	layer := unit != nil && unit.Layer
	items := tabMenuItems(reasons, layer)
	if len(items) == 0 {
		return fmt.Errorf("tab %s has no menu items", id)
	}
	kept := slices.Contains(reasons, "kept")
	layerPicker, err := s.openPicker(layout.TabName(tab, nil, false), items, func(key string) error {
		switch key {
		case "keep":
			return s.tabs.saver.Keep(id, !kept)
		case "layer":
			_, err := s.placeLayer(layerPlaceParam{Tab: id})
			return err
		default:
			return fmt.Errorf("the tab menu has no action %s", key)
		}
	})
	if err != nil {
		return err
	}
	layerPicker.x, layerPicker.y = float32(x), float32(y)
	return nil
}

// pickerStatusItem is an item of the status core.picker. An item of a menu without groups has a null group.
type pickerStatusItem struct {
	Key    string  `json:"key"`
	Name   string  `json:"name"`
	Active bool    `json:"active"`
	Group  *string `json:"group"`
	// Icon tells whether the icon slot of the item draws an icon.
	Icon bool `json:"icon"`
}

// pickerColumn is the x of the icon and of the name of a row, relative to the left edge of the layer.
type pickerColumn struct {
	Icon float32 `json:"icon"`
	Name float32 `json:"name"`
}

// pickerColumns are the columns of the rows of the layer.
type pickerColumns struct {
	Groups []pickerColumn `json:"groups"`
	Items  []pickerColumn `json:"items"`
}

// pickerGroupStatus is a group heading of the status core.picker.
type pickerGroupStatus struct {
	ID    string `json:"id"`
	Name  string `json:"name"`
	Depth int    `json:"depth"`
}

// pickerStatus is the status core.picker.
type pickerStatus struct {
	Open    bool                `json:"open"`
	Title   string              `json:"title"`
	Focused *int                `json:"focused"`
	Items   []pickerStatusItem  `json:"items"`
	Groups  []pickerGroupStatus `json:"groups"`
	Columns pickerColumns       `json:"columns"`
}

func (s *Shell) pickerStatus() pickerStatus {
	status := pickerStatus{Open: s.picker.open, Title: s.picker.title, Focused: s.picker.focusedItem, Items: []pickerStatusItem{}, Groups: []pickerGroupStatus{},
		Columns: pickerColumns{Groups: []pickerColumn{}, Items: []pickerColumn{}}}
	metrics := s.readPickerMetrics()
	icon := s.palette.BorderWidth + metrics.outerPad + metrics.pad
	cell := s.pickerCell(metrics)
	column := func(depth int) pickerColumn {
		start := icon + float32(depth)*metrics.indent
		return pickerColumn{Icon: start, Name: start + cell + metrics.gap}
	}
	for _, group := range s.picker.groups {
		status.Groups = append(status.Groups, pickerGroupStatus{ID: group.ID, Name: group.Name, Depth: group.Depth})
		status.Columns.Groups = append(status.Columns.Groups, column(group.Depth))
	}
	for _, item := range s.picker.items {
		shown := pickerStatusItem{Key: item.Key, Name: item.Name, Active: item.Active, Icon: item.Icon != ""}
		if item.Group != "" {
			group := item.Group
			shown.Group = &group
		}
		status.Items = append(status.Items, shown)
		status.Columns.Items = append(status.Columns.Items, column(s.pickerDepth(item)))
	}
	return status
}

// screenStatus is the status core.screen.
type screenStatus struct {
	Screen string  `json:"screen"`
	Modal  *string `json:"modal"`
}

// dialogOpen tells whether a dialog stands over the workbench, which blurs its drawing: the debug view or a dialog surface. A
// menu has no background, and the settings tab is a tab of the window, not a dialog (docs/spec/settings.md).
func (s *Shell) dialogOpen() bool {
	return s.debugView.open || s.dialog != nil
}

// surfaceBehindDialog tells whether an open dialog stands over the document of a surface: every surface but the open dialog surface, a
// shown modal included, whose own elements stay operable (docs/spec/exposure.md).
func (s *Shell) surfaceBehindDialog(surface string) bool {
	return s.debugView.open || (s.dialog != nil && s.dialog.id() != surface)
}

// tellBackground tells the host when a dialog opened or closed, so the host blurs the documents of the window.
func (s *Shell) tellBackground() {
	// The host derives the blur of a dialog surface from its placement and leaves the dialog unblurred, so only the dialogs that the
	// workbench draws itself are told (docs/spec/native-surfaces.md). The settings tab is a tab of the window, not a dialog.
	open := s.debugView.open
	if open == s.backgroundTold {
		return
	}
	s.backgroundTold = open
	s.calls.CallInOrder("appearance", "setDialogBackground", host.DialogBackground{Enabled: open, Radius: float64(s.dialogBackdropBlur())}, func(_ any, err error) {
		if err != nil {
			s.fail(err)
		}
	})
}

// modalName is the open modal of the window, or nil.
func (s *Shell) modalName() *string {
	name := ""
	switch {
	case s.debugView.open:
		name = "debug"
	case s.picker.open:
		name = "picker"
	default:
		return nil
	}
	return &name
}

// modalStatus is the value of the status core.modal. Document is always null: this host creates no modal web view.
type modalStatus struct {
	ID       string  `json:"id"`
	Mode     string  `json:"mode"`
	Document any     `json:"document"`
	Plugin   *string `json:"plugin"`
}

// modalStatus returns the value of core.modal: the open modal, or nil. An open dialog surface is the modal of the mode dialog with
// its plugin (docs/spec/plugins.md#dialogs).
func (s *Shell) modalStatus() any {
	if s.dialog != nil {
		return &modalStatus{ID: s.dialog.id(), Mode: "dialog", Plugin: &s.dialog.plugin}
	}
	name := s.modalName()
	if name == nil {
		return nil
	}
	mode := "dialog"
	if *name == "picker" {
		mode = "menu"
	}
	return &modalStatus{ID: *name, Mode: mode}
}

type menuParam struct {
	Card string `json:"card"`
	Menu string `json:"menu"`
}

type pointParam struct {
	// Surface and Tab are omitted when empty, so a run of the workbench gives a command only the members that it declares.
	Surface string  `json:"surface,omitempty"`
	Tab     string  `json:"tab,omitempty"`
	X       float64 `json:"x"`
	Y       float64 `json:"y"`
}

// registerPicker adds the commands and the statuses of the layer.
func (s *Shell) registerPicker() {
	s.picker.drawn = map[string]ui.Element{}
	act(s, "core.card.menu", func(value menuParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openCardMenu(value.Card, value.Menu)
	})
	act(s, "core.card.empty-add", func(value cardParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openEmptyCardMenu(value.Card)
	})
	act(s, "core.card.tools", func(value cardParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openCardTools(value.Card)
	})
	act(s, "core.space.apps", func(value cardParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openSpaceApps(value.Card)
	})
	act(s, "core.card.tab-list", func(value cardParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openTabList(value.Card)
	})
	act(s, "core.surface.menu", func(value pointParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openSurfaceMenu(value.Surface, value.X, value.Y)
	})
	act(s, "core.tab.menu", func(value pointParam) error {
		if err := s.requirePlane(); err != nil {
			return err
		}
		return s.openTabMenu(value.Tab, value.X, value.Y)
	})
	act(s, "core.picker.pick", func(value struct {
		Index int `json:"index"`
	}) error {
		return s.pickItem(value.Index)
	})
	act(s, "core.picker.close", func(struct{}) error { s.closePicker(); return nil })
	act(s, "core.picker.focus", func(value struct {
		Step int `json:"step"`
	}) error {
		return s.focusPickerItem(value.Step)
	})
	act(s, "core.modal.dismiss", func(struct{}) error { s.closePicker(); return nil })
	s.registry.Status("core.picker", func() any { return s.pickerStatus() })
	s.registry.Status("core.modal", s.modalStatus)
	s.registry.Status("core.screen", func() any {
		// The settings tab is a tab of the work screen, so it is in front of the project home (docs/spec/settings.md#opening-and-closing).
		screen := "workspace"
		if (s.browsing || s.opened() == nil) && !s.settingsTabInFront() {
			screen = "home"
		}
		return screenStatus{Screen: screen, Modal: s.modalName()}
	})
}

// pickerGroupOf returns the heading of a grouped layer.
func (s *Shell) pickerGroupOf(id string) pickerGroup {
	for _, group := range s.picker.groups {
		if group.ID == id {
			return group
		}
	}
	return pickerGroup{}
}

// pickerDepth is the indentation level of an item, the depth of its heading.
func (s *Shell) pickerDepth(item pickerItem) int { return s.pickerGroupOf(item.Group).Depth }

// pickerCell is the width of the icon cell of the rows of the layer, which is wider in a grouped layer.
func (s *Shell) pickerCell(metrics pickerMetrics) float32 {
	if len(s.picker.groups) > 0 {
		return metrics.groupedIcon
	}
	return metrics.icon
}

// drawPicker draws the open layer over a window of width and height. A press outside it and each key of a row of core.picker.close,
// Escape, Tab and Shift+Tab, close it through core.picker.close.
func (s *Shell) drawPicker(c *ui.Context, width, height float32) {
	layer := &s.picker
	if !layer.open {
		return
	}
	if open := s.drawPickerLayer(c, width, height, s.readPickerMetrics()); !open {
		s.binder.run("core.picker.close", nil)
	}
}

// pickerTakesFocus returns the index of the item that takes the keyboard as the layer opens: the active item, or the first.
func (s *Shell) pickerTakesFocus() int {
	for index, item := range s.picker.items {
		if item.Active {
			return index
		}
	}
	return 0
}
