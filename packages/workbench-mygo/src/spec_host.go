package workbench

import (
	"context"
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The host of the spec surfaces of a window (docs/spec/plugin-ui.md#messages, docs/spec/spec-renderer.md): the table of the mounted
// spec surfaces, the view calls ui.* of the services, one Frame of each surface before the frame draws and Presented after it, the
// dispatcher of the generated kinds, and the presses and commits of their elements, which run on the service of the plugin.

// specUIDeclaration is an entry of ui.surfaces of plugin.json: the path of its surface spec in the plugin release.
type specUIDeclaration struct {
	Spec string `json:"spec"`
	// State is the state of the surface: MaxBytes, the cap of bytes of its state, 0 for the cap stateBytes.
	State struct {
		MaxBytes int `json:"maxBytes"`
	} `json:"state"`
}

// specMountedSurface tells whether the window holds id as a mounted spec surface.
func (s *Shell) specMountedSurface(id string) bool {
	return s.spec != nil && s.spec.surfaces[id] != nil
}

// specHost is what the window holds of its spec surfaces.
type specHost struct {
	surfaces map[string]*SpecSurface
	// regions holds the regions of the workbench by id (regions.go), and drawing the surface or the region under way.
	regions map[string]*specRegion
	drawing string
	// names holds the key of ui.surfaces of each mounted surface, and subscribed the plugins whose service sent ui.on.
	names      map[string]string
	subscribed map[string]bool
	elements   SpecElements
	dispatcher *SpecDispatcher
	// drawn tells that a frame drew a surface since the last Presented.
	drawn map[string]bool
	// blurCommits holds the text widgets of a commit that held the focus at the last frame, by element name and row item, whose loss of
	// the focus commits on blur. It is no focus ring, which the keyboard moves in one place (keyboard.go).
	blurCommits map[string]bool
	// ticker is the one timer of the host that draws the elapsed texts again at the next change of a label.
	ticker *specTicker
	// carets holds the caret, in code points, that the answer of a suggestion gave a text widget, by element name and row item, which its
	// next frame places.
	carets map[string]int
	// lists holds the scroll and the last geometry of each drawn list by surface and list name, and listsDrawn the lists that a frame
	// drew since the last specFrame, whose others forget their view.
	lists      map[string]*specListKept
	listsDrawn map[string]bool
	// layout is the engine that places the drawn nodes, layoutKinds its kinds table, and boxes the box of each drawn node and part of the
	// draw of each surface under way by its path (spec_place.go); spaceHeights holds the height of each space of a windowed list by surface
	// and path, and layoutReported the refusals of the engine that a report named.
	layout         *LayoutEngine
	layoutKinds    specLayoutKinds
	boxes          map[string]*specBoxes
	spaceHeights   map[string]float32
	layoutReported map[string]bool
	// placements is the last placement of each surface: the input and the answer of the engine, and the boxes of the last frame.
	placements map[string]*specPlacement
}

// specListKept is the scroll of a drawn list, which its scroll container keeps, and the geometry of its last frame: its drawn rows, its
// length, the space before and after them, the height of a row and whether its view was at its end.
type specListKept struct {
	scroll              ui.ScrollState
	from, count, length int
	before, after, row  float32
	atEnd               bool
	// heights is the measured height of each row by its key, and keys the key of each drawn index (docs/spec/spec-renderer.md#windowed-lists).
	heights map[string]float32
	keys    map[int]string
}

// specListRowKey keys the row box of a row of a drawn list, so that its bounds of the last frame follow the row.
type specListRowKey struct {
	List, Row string
}

// specTicker is the one timer of the spec host of a window that draws its elapsed texts again (docs/spec/spec-renderer.md#generic-kinds):
// a drawn label wants the next change of its text, the timer is armed at the earliest such change, and a frame that drew no elapsed text
// of a start stops it. after arms a timer and returns what cancels it, and fire asks for a frame.
type specTicker struct {
	after func(milliseconds int64, run func()) (cancel func())
	fire  func()
	// at is the clock of the armed timer, 0 while none is armed, and cancel cancels it; drawn tells that the frame wanted a change.
	at     int64
	cancel func()
	drawn  bool
}

// want records that a drawn label changes at next, the clock now in milliseconds, and arms the timer at next unless it is armed earlier.
func (t *specTicker) want(next, now int64) {
	t.drawn = true
	if t.after == nil || (t.at != 0 && t.at <= next) {
		return
	}
	if t.cancel != nil {
		t.cancel()
	}
	t.at = next
	// timer clock elapsed text label: the label of an ElapsedText changes with time alone, so the next change of a drawn label is the event.
	t.cancel = t.after(max(0, next-now), func() {
		t.at, t.cancel = 0, nil
		t.fire()
	})
}

// frame starts a frame: the timer stops when the frame before drew no elapsed text of a start.
func (t *specTicker) frame() {
	if !t.drawn && t.cancel != nil {
		t.cancel()
		t.at, t.cancel = 0, nil
	}
	t.drawn = false
}

// specClock is the text of the ElapsedText node n at the clock of the window, and wakes the host at the next change of its label.
func (s *Shell) specClock(n SpecDrawn) string {
	now := s.options.Now().UnixMilli()
	text, next := specElapsedLabel(n, now)
	if next != 0 && s.spec != nil {
		s.spec.ticker.want(next, now)
	}
	return text
}

// specCalls are the view calls of the protocol that a service makes.
var specCalls = map[string]bool{"ui.on": true, "ui.state": true, "ui.patch": true, "ui.rows.reply": true, "ui.scroll": true}

func (s *Shell) specs() *specHost {
	if s.spec == nil {
		s.spec = &specHost{surfaces: map[string]*SpecSurface{}, regions: map[string]*specRegion{}, names: map[string]string{}, subscribed: map[string]bool{}, drawn: map[string]bool{}, blurCommits: map[string]bool{},
			ticker: &specTicker{after: s.options.After, fire: func() {
				if s.options.Invalidate != nil {
					s.options.Invalidate()
				}
			}}}
		s.spec.dispatcher = NewSpecDispatcher("mygo", s.options.Report, generatedSpecKinds())
		s.spec.boxes, s.spec.placements, s.spec.spaceHeights, s.spec.layoutReported = map[string]*specBoxes{}, map[string]*specPlacement{}, map[string]float32{}, map[string]bool{}
		s.spec.layout, s.spec.layoutKinds = s.newSpecLayout()
	}
	return s.spec
}

// newSpecLayout runs the module of the layout engine of the options and reads its kinds table; without a module, or with one that does
// not run, it reports the failure and the tree stands unplaced.
func (s *Shell) newSpecLayout() (*LayoutEngine, specLayoutKinds) {
	if len(s.options.Layout) == 0 {
		return nil, specLayoutKinds{}
	}
	engine, err := NewLayoutEngine(context.Background(), s.options.Layout)
	if err == nil {
		var table []byte
		if table, err = engine.Kinds(context.Background()); err == nil {
			var kinds specLayoutKinds
			if kinds, err = readSpecLayoutKinds(table); err == nil {
				return engine, kinds
			}
		}
	}
	if s.options.Report != nil {
		s.options.Report("the layout engine of spec surfaces: " + err.Error())
	}
	return nil, specLayoutKinds{}
}

// specUIOf returns the key of ui.surfaces that the spec composition of held names, and false for any other surface.
func specUIOf(held *heldSurface) (string, bool) {
	var composition struct {
		Kind string `json:"kind"`
		UI   string `json:"ui"`
	}
	// A tab, a section and a tab overlay draw a spec composition; a dialog stays a view, and the service draws nothing.
	if held.service || held.dialog != nil || json.Unmarshal(held.composition, &composition) != nil ||
		composition.Kind != "spec" {
		return "", false
	}
	return composition.UI, true
}

// mountSpec mounts the spec surface held from the surface spec of its plugin, registers its elements and sends ui.mounted to a
// subscribed service. A spec that cannot be read is the error of the surface.
func (s *Shell) mountSpec(held *heldSurface) {
	name, ok := specUIOf(held)
	id := held.tab.ID
	if !ok || s.specs().surfaces[id] != nil {
		return
	}
	unit := s.units[held.tab.Plugin]
	if unit == nil {
		return
	}
	declaration, declared := unit.UI[name]
	if !declared {
		s.fail(fmt.Errorf("ui %s: plugin %s declares no ui surface %s", id, unit.ID, name))
		return
	}
	// The spec path is inside the plugin release, as a view page is (docs/spec/plugin-ui.md#declaration).
	if declaration.Spec == "" || filepath.IsAbs(declaration.Spec) || slices.Contains(strings.Split(declaration.Spec, "/"), "..") {
		s.fail(fmt.Errorf("ui %s: spec %q of %s must be a path inside the plugin release", id, declaration.Spec, unit.ID))
		return
	}
	spec, err := os.ReadFile(filepath.Join(unit.Folder, filepath.FromSlash(declaration.Spec)))
	if err != nil {
		s.fail(fmt.Errorf("ui %s: spec %s of %s: %w", id, declaration.Spec, unit.ID, err))
		return
	}
	surface, err := NewSpecSurface(unit.ID, id, spec, sok.DefaultUICaps)
	if err != nil {
		s.fail(err)
		return
	}
	surface.SetEvents(s.events)
	surface.SetMaxBytes(declaration.State.MaxBytes)
	host := s.specs()
	host.surfaces[id] = surface
	host.names[id] = name
	host.elements.Register(id, surface.Elements())
	if host.subscribed[unit.ID] {
		s.sendMounted(unit.ID, id)
	}
}

// unmountSpec forgets the spec surface id and sends ui.unmounted to a subscribed service.
func (s *Shell) unmountSpec(id string) {
	if s.spec == nil {
		return
	}
	surface := s.spec.surfaces[id]
	if surface == nil {
		return
	}
	delete(s.spec.surfaces, id)
	delete(s.spec.names, id)
	delete(s.spec.placements, id)
	delete(s.spec.drawn, id)
	s.spec.elements.Unregister(id)
	if s.spec.subscribed[surface.plugin] {
		s.pushService(surface.plugin, "ui.unmounted", map[string]any{"surface": id})
	}
}

// sendMounted sends ui.mounted of the spec surface id to the service of plugin.
func (s *Shell) sendMounted(plugin, id string) {
	held, surface := s.surfaces.held[id], s.spec.surfaces[id]
	if held == nil || surface == nil {
		return
	}
	s.pushService(plugin, "ui.mounted", map[string]any{"surface": id, "ui": s.spec.names[id], "start": specStart(held), "revision": surface.Revision()})
}

// specStart is the start value of the spec surface held, as of a view of that surface: params, origin, project, section and dialog. A
// section carries its section start value; a tab and a tab overlay carry none (docs/spec/plugin-ui.md#messages).
func specStart(held *heldSurface) map[string]any {
	var section any
	if held.section != nil {
		section = held.section
	}
	return map[string]any{"params": tabMember(held.tab, "params", "null"), "origin": tabMember(held.tab, "origin", `{"directory":null}`),
		"project": held.project, "section": section, "dialog": nil}
}

// pushService pushes the view event name of the ui.on subscription to the service of plugin.
func (s *Shell) pushService(plugin, name string, data any) {
	service := s.serviceID(plugin)
	if view := s.surfaces.views[service]; view != nil {
		s.pushView(service, view, name, data)
	}
}

// specMounted returns the mounted spec surface id of plugin, or the refusal of the protocol.
func (s *Shell) specMounted(plugin, id string) (*SpecSurface, error) {
	if s.spec != nil {
		if surface := s.spec.surfaces[id]; surface != nil && surface.plugin == plugin {
			return surface, nil
		}
	}
	return nil, fmt.Errorf("ui %s: not a mounted spec surface of %s", id, plugin)
}

// runSpecCall serves a view call ui.* and tells whether call is one. Only a service is served them; a message waits for the next frame
// of its surface, which answers it.
func (s *Shell) runSpecCall(call viewCallEvent, service bool, answer viewAnswer) (bool, error) {
	if !specCalls[call.Command] {
		return false, nil
	}
	if !service {
		return true, fmt.Errorf("view call %s is served only to a service", call.Command)
	}
	host := s.specs()
	if call.Command == "ui.on" {
		host.subscribed[call.Plugin] = true
		answer(nil, nil)
		ids := make([]string, 0, len(host.surfaces))
		for id, surface := range host.surfaces {
			if surface.plugin == call.Plugin {
				ids = append(ids, id)
			}
		}
		slices.Sort(ids)
		for _, id := range ids {
			s.sendMounted(call.Plugin, id)
		}
		return true, nil
	}
	var named struct {
		Surface string `json:"surface"`
	}
	if json.Unmarshal(call.Params, &named) != nil || named.Surface == "" {
		return true, fmt.Errorf("view call %s params must name a surface", call.Command)
	}
	surface, err := s.specMounted(call.Plugin, named.Surface)
	if err != nil {
		return true, err
	}
	// A scroll applies to the drawn list at once and is drawn at the next frame (docs/spec/plugin-ui.md#messages).
	if call.Command == "ui.scroll" {
		var scroll struct {
			List *string `json:"list"`
			To   *string `json:"to"`
		}
		var fields map[string]json.RawMessage
		if json.Unmarshal(call.Params, &fields) != nil || len(fields) != 3 || json.Unmarshal(call.Params, &scroll) != nil || scroll.List == nil || scroll.To == nil {
			return true, fmt.Errorf("view call ui.scroll params must be {surface, list, to} with to start or end")
		}
		if err := surface.Scroll(*scroll.List, *scroll.To); err != nil {
			return true, err
		}
		answer(nil, nil)
		s.options.Invalidate()
		return true, nil
	}
	surface.Offer(call.Command, call.Params, func(reply SpecReply, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		answer(map[string]any{"outcome": reply.Outcome, "current": reply.Current}, nil)
	})
	s.options.Invalidate()
	return true, nil
}

// specFrame records the presented frame of each surface that the last frame drew, then applies the messages of each surface for the
// frame that starts: it asks its service for the rows of each window.
func (s *Shell) specFrame() {
	if s.spec == nil {
		return
	}
	for id := range s.spec.drawn {
		if surface := s.spec.surfaces[id]; surface != nil {
			surface.Presented()
		}
	}
	clear(s.spec.drawn)
	s.spec.ticker.frame()
	// A list that the last frame did not draw forgets its view, which its next draw reports again.
	for id, surface := range s.spec.surfaces {
		for list := range surface.views {
			if key := id + "\x00" + list; !s.spec.listsDrawn[key] {
				surface.Unview(list)
				delete(s.spec.lists, key)
			}
		}
	}
	clear(s.spec.listsDrawn)
	for _, surface := range s.spec.surfaces {
		frame := surface.Frame()
		for _, scrolled := range frame.Scrolled {
			s.pushService(surface.plugin, "ui.scrolled", scrolled)
		}
		for _, rows := range frame.Rows {
			s.pushService(surface.plugin, "ui.rows", rows)
		}
	}
}

// drawSpec draws the tree of the spec surface id, and tells whether id is one.
func (s *Shell) drawSpec(c *ui.Context, id string) bool {
	if s.spec == nil {
		return false
	}
	surface := s.spec.surfaces[id]
	if surface == nil {
		return false
	}
	s.spec.drawn[id] = true
	s.drawSpecTree(c, id, surface, false)
	return true
}

// drawSpecTree draws the tree of surface, the spec surface or the region id, and places it. With content the root takes the height of its
// content, as a region in a scrolling page; else the root fills its seat.
func (s *Shell) drawSpecTree(c *ui.Context, id string, surface *SpecSurface, content bool) {
	// The tree stands in the generated root of a spec surface, which fills its seat; the layout engine places each drawn node at its rect
	// in the seat that the root had at the last frame (docs/spec/spec-layout.md#placement, F2183).
	tree := surface.Tree()
	boxes := &specBoxes{elements: map[string]specBox{}}
	s.spec.boxes[id] = boxes
	within := s.spec.drawing
	s.spec.drawing = id
	s.cardSpecSurface(c, func() { s.spec.dispatcher.Draw(s, c, id, tree) })
	s.spec.drawing = within
	root := c.Last()
	delete(s.spec.boxes, id)
	seat := root.LayoutBounds()
	placement := s.spec.placements[id]
	if placement == nil {
		placement = &specPlacement{}
		s.spec.placements[id] = placement
	}
	// The boxes of the last frame, whose rects the placement of that frame gave; an element is of this pass only, so the status reads
	// these numbers.
	placement.drawn = specDrawnBoxes(boxes, seat, placement.answer.Rects)
	// The layout of this frame gives the seat that the root has: a seat of another size places the tree again at the next frame.
	root.AfterLayout(func(now ui.Rect) {
		if (now.W != seat.W || now.H != seat.H) && s.options.Invalidate != nil {
			s.options.Invalidate()
		}
	})
	if s.spec.layout == nil || seat.W == 0 && seat.H == 0 {
		return
	}
	spaces := map[string]float32{}
	for path, box := range boxes.elements {
		if box.kind == "genericListSpace" {
			spaces[path] = s.spec.spaceHeights[id+"\x00"+path]
		}
	}
	height, err := s.specPlace(id, s.spec.layout, s.spec.layoutKinds, tree, boxes, seat, spaces, content)
	if err != nil {
		s.reportSpecLayout(id, err)
		return
	}
	if content {
		specPlaceRoot(root, height)
	}
}

// specDrawnBox is the box of the last frame of a placed path, relative to the seat, with its kind.
type specDrawnBox struct {
	kind string
	rect ui.Rect
}

// boxesOf is the boxes of the draw of the surface under way, none outside a draw of it.
func (h *specHost) boxesOf(surface string) *specBoxes {
	if h == nil {
		return nil
	}
	return h.boxes[surface]
}

// reportSpecLayout reports the refusal of the layout engine of the surface id once per text.
func (s *Shell) reportSpecLayout(id string, err error) {
	text := "ui " + id + ": " + err.Error()
	if s.spec.layoutReported[text] {
		return
	}
	s.spec.layoutReported[text] = true
	if s.options.Report != nil {
		s.options.Report(text)
	}
}

// specElementOf returns the mounted spec surface whose tree declares the element name, or nil.
func (s *Shell) specElementOf(name string) (string, *SpecSurface) {
	if s.spec == nil {
		return "", nil
	}
	for id, names := range s.spec.elements.Groups() {
		if slices.Contains(names, name) {
			return id, s.spec.surfaces[id]
		}
	}
	return "", nil
}

// specAt returns the surface or the region from when it declares the element name, else the surface that declares it, or nil.
func (s *Shell) specAt(from, name string) (string, *SpecSurface) {
	if s.spec == nil {
		return "", nil
	}
	if region := s.spec.regions[from]; region != nil && region.names[name] {
		return from, region.surface
	}
	if surface := s.spec.surfaces[from]; surface != nil && slices.Contains(s.spec.elements.Groups()[from], name) {
		return from, surface
	}
	return s.specElementOf(name)
}

// specInertRefusal refuses an action on the element name of a spec surface whose service is not running, and is nil for any other
// element (docs/spec/plugin-ui.md#service-end).
func (s *Shell) specInertRefusal(name string) error {
	if id, surface := s.specElementOf(name); surface != nil && surface.Inert() {
		return Refuse(Inert, "element %s of %s is inert: the service of %s is not running", name, id, surface.plugin)
	}
	return nil
}

// specGroupOf gives the element names of the mounted spec surface id and whether it is inert, and false for any other surface.
func (s *Shell) specGroupOf(id string) ([]string, bool, bool) {
	if s.spec == nil || s.spec.surfaces[id] == nil {
		return nil, false, false
	}
	return s.spec.elements.Groups()[id], s.spec.surfaces[id].Inert(), true
}

// specPress runs the event of the element name in the row item that the surface from drew, and tells whether name is an element of one. The
// surface gives the command, its params and the drawn revision, and runs nothing while it is inert; params, the params that the drawn
// part gives at the press (the value of a select), stand over those of the slot.
func (s *Shell) specPress(from, name, item string, params any) bool {
	id, surface := s.specAt(from, name)
	if surface == nil {
		return false
	}
	event := "press"
	call, ok := surface.Press(name, item, event)
	if !ok {
		event = "select"
		call, ok = surface.Press(name, item, event)
	}
	if !ok {
		return true
	}
	if given, isMap := params.(map[string]any); isMap {
		// The drawn part cloned the params of the slot, which hold no draft; those that the surface read at the press stay.
		params := maps.Clone(call.Params)
		if params == nil {
			params = map[string]any{}
		}
		maps.Copy(params, given)
		call.Params = params
	}
	if read := surface.EventDrafts(name, item, event); len(read) > 0 {
		s.runSpecCommit(id, surface, item, call, read)
		return true
	}
	s.runSpecEvent(id, surface, call)
	return true
}

// specCommit commits the draft of the text widget name in the row item on trigger, enter or blur, and tells whether name is an element
// of a spec surface.
func (s *Shell) specCommit(from, name, item, trigger string, composing bool) bool {
	id, surface := s.specAt(from, name)
	if surface == nil {
		return false
	}
	if call, ok := surface.Commit(name, item, trigger, composing); ok {
		s.runSpecCommit(id, surface, item, call, specSent(name, trigger))
	}
	return true
}

// specFieldAt keys the next element of c as the text widget of n with the command of its commit, as a press of the binder keys its element,
// so the window snapshot names what the field runs (docs/spec/exposure.md#window-snapshot). A field without a commit, and an inert one,
// runs none.
func (s *Shell) specFieldAt(c *ui.Context, n SpecDrawn) *ui.Context {
	if n.commit == nil || n.Inert {
		return s.binder.Name(c, n.Expose, n.Item)
	}
	return s.binder.next(c, n.Expose, n.commit.Command, n.Item, n.commit.Params)
}

// specDraft is the draft of the text widget of n that its surface keeps, which the text input binds; a node of no surface binds its own.
func (s *Shell) specDraft(n SpecDrawn) *string {
	if _, surface := s.specAt(s.specDrawing(), n.Expose); surface != nil {
		return surface.DraftOf(n.Expose, n.Item)
	}
	return &n.Draft
}

// specSuggestDraw draws a suggestion list of the generated components (genericSuggest) attached to anchor: a row of the content row(index)
// per key of keys, the row of mark highlighted; pick runs at the press of a row and hover at the pointer over another.
// name is the element name of each row, the item of its row key; an empty name names none.
type specSuggestDraw func(c *ui.Context, anchor ui.Element, name string, keys []string, mark string, row func(index int), pick, hover func(key string))

// specSuggestName is the element name of the rows of the suggestion list of the text widget expose, <expose>.suggest; none for no name.
func specSuggestName(expose string) string {
	if expose == "" {
		return ""
	}
	return expose + ".suggest"
}

// specSuggestKeys is the name of each key that an open suggestion list takes, as the surface names it.
var specSuggestKeys = map[ui.Key]string{ui.KeyDown: "ArrowDown", ui.KeyUp: "ArrowUp", ui.KeyEscape: "Escape", ui.KeyEnter: "Enter", ui.KeyTab: "Tab"}

// specField makes field, the text input of n, commit through its surface: an Enter of no modifier commits the draft (Shift+Enter breaks
// the line; the keys of a composition stay with the input method), the loss of the focus commits on blur, and a commit that ran clears
// the draft (docs/spec/spec-renderer.md#generic-kinds). A field of a suggest shows the suggestions of its surface in suggest, a generated
// suggestion list, while it holds the focus: the arrows, Escape, Enter and Tab are the keys of the open list, a chosen row runs the
// command of the suggest, and its answer {text, caret} sets the draft and the caret.
func (s *Shell) specField(c *ui.Context, n SpecDrawn, field ui.Element, suggest specSuggestDraw) {
	expose, item := n.Expose, n.Item
	id, surface := s.specAt(s.specDrawing(), expose)
	suggesting := surface != nil && suggest != nil && n.suggest != nil
	// The caret, in code points, is the end of the selection of the field.
	caret := func() int {
		_, end := field.TextSelection()
		return end
	}
	field.OnTextKey(func(k SpecTextKey) bool {
		if name := specSuggestKeys[k.Key]; suggesting && name != "" && k.Mods == 0 {
			// The key sees the text as typed, ahead of the bound draft.
			surface.SetDraft(expose, item, k.Text())
			if len(surface.Suggestions(expose, item, caret()).Rows) > 0 {
				if call, ok := surface.SuggestKey(expose, item, name, caret()); ok {
					s.runSpecSuggest(id, surface, expose, item, call)
				}
				if s.options.Invalidate != nil {
					s.options.Invalidate()
				}
				return true
			}
		}
		if k.Key != ui.KeyEnter {
			return false
		}
		key := "Enter"
		if k.Mods&ui.Shift != 0 {
			key = "Shift+Enter"
		} else if k.Mods != 0 {
			key = "Mod+Enter"
		}
		return s.specCommitKey(id, expose, item, key)
	})
	if s.spec == nil {
		return
	}
	key := id + "\x00" + draftKey(expose, item)
	if at, ok := s.spec.carets[key]; ok {
		delete(s.spec.carets, key)
		field.SetTextSelection(at, at)
	}
	if surface != nil && surface.Typed(expose, item) {
		s.specCommit(id, expose, item, "input", false)
	}
	focused := field.Focused()
	if s.spec.blurCommits[key] && !focused {
		s.specCommit(id, expose, item, "blur", false)
	}
	if focused {
		s.spec.blurCommits[key] = true
	} else {
		delete(s.spec.blurCommits, key)
	}
	if !suggesting || !focused {
		return
	}
	shown := surface.Suggestions(expose, item, caret())
	if len(shown.Rows) == 0 {
		return
	}
	keys := make([]string, len(shown.Rows))
	for i, row := range shown.Rows {
		keys[i] = row.Key
	}
	// The list stands at the caret of the last frame, at a box of the top layer in its place, or at the field while it drew no caret.
	anchor := field
	if caret, drawn := field.CaretBounds(); drawn {
		at := specSuggestAnchor(field.Bounds(), caret, drawn)
		anchor = s.genericSuggestAnchor(c, at.X, at.Y, at.W, at.H, func() {})
	}
	suggest(c, anchor, specSuggestName(expose), keys, shown.Mark, func(index int) {
		s.spec.dispatcher.Draw(s, c, id, shown.Rows[index].Nodes)
	}, func(row string) {
		if call, ok := surface.SuggestPick(expose, item, row, caret()); ok {
			s.runSpecSuggest(id, surface, expose, item, call)
		}
	}, func(row string) {
		if surface.SuggestMark(expose, item, row, caret()) && s.options.Invalidate != nil {
			s.options.Invalidate()
		}
	})
}

// specSuggestAnchor is the box that the suggestion list of a text area stands at, in window DIPs: the caret, as high as the caret and as
// wide as field from it, while drawn tells that the field draws the caret, else field, as gpuikit (spec_suggest_field) places it.
func specSuggestAnchor(field, caret ui.Rect, drawn bool) ui.Rect {
	if !drawn {
		return field
	}
	return ui.Rect{X: caret.X, Y: caret.Y, W: max(field.X+field.W-caret.X, 0), H: caret.H}
}

// runSpecSuggest runs the suggestion call of the text widget name in the row item; its answer {text, caret} sets the draft, and the next
// frame places the caret.
func (s *Shell) runSpecSuggest(id string, surface *SpecSurface, name, item string, call SpecCall) {
	s.runSpecUI(id, surface, call, func(result any, err error) {
		if err != nil {
			s.binder.fail(call.Command, err)
			return
		}
		// The answer is read as JSON, whatever shape the reply gave it.
		var answer any
		text, err := json.Marshal(result)
		if err == nil {
			err = json.Unmarshal(text, &answer)
		}
		if err != nil {
			s.binder.fail(call.Command, err)
			return
		}
		placed := func() {
			if at, ok := surface.Suggested(name, item, answer); ok {
				if s.spec.carets == nil {
					s.spec.carets = map[string]int{}
				}
				s.spec.carets[id+"\x00"+draftKey(name, item)] = at
			}
			if s.options.Invalidate != nil {
				s.options.Invalidate()
			}
		}
		if s.options.Post == nil {
			placed()
			return
		}
		s.options.Post(placed)
	})
}

// specCommitKey commits the draft of the text widget name in the row item on the key key and tells whether it ran a commit, which then
// takes the key; the draft clears once the command succeeded.
func (s *Shell) specCommitKey(from, name, item, key string) bool {
	id, surface := s.specAt(from, name)
	if surface == nil {
		return false
	}
	call, ok := surface.CommitKey(name, item, key, false, false)
	if !ok {
		return false
	}
	s.runSpecCommit(id, surface, item, call, specSent(name, "enter"))
	return true
}

// specSent is the fields that a commit of the text widget name on trigger clears: Enter sends the text, a blur and an input keep it.
func specSent(name, trigger string) []string {
	if trigger == "enter" {
		return []string{name}
	}
	return nil
}

// runSpecCommit runs call of the row item and clears the drafts of the fields sent on the frame after the command succeeded.
// The draft is the bound value of the text input: written outside its key callback, the next build of the input takes it, as the input of
// mygo replaces its text by a bound value that changed since the last frame (textInputBase and applyString of ui of the fork), even over
// what was typed in between.
func (s *Shell) runSpecCommit(id string, surface *SpecSurface, item string, call SpecCall, sent []string) {
	s.runSpecUI(id, surface, call, func(_ any, err error) {
		if err != nil {
			s.binder.fail(call.Command, err)
			return
		}
		if len(sent) == 0 {
			return
		}
		cleared := func() {
			for _, name := range sent {
				surface.Committed(name, item)
			}
			if s.options.Invalidate != nil {
				s.options.Invalidate()
			}
		}
		if s.options.Post == nil {
			cleared()
			return
		}
		s.options.Post(cleared)
	})
}

// runSpecEvent runs call of the spec surface id on the service of its plugin: its caller is the surface and its request carries
// ui {surface, revision}, the drawn revision (docs/spec/plugin-ui.md#events-of-the-tree).
func (s *Shell) runSpecEvent(id string, surface *SpecSurface, call SpecCall) {
	s.runSpecUI(id, surface, call, func(_ any, err error) {
		if err != nil {
			s.binder.fail(call.Command, err)
		}
	})
}

// runSpecUI runs call of surface: a region runs a command of core, and a spec surface a command of the service of its plugin, with the
// surface as the caller and the drawn revision.
func (s *Shell) runSpecUI(id string, surface *SpecSurface, call SpecCall, answer func(result any, err error)) {
	params, err := json.Marshal(call.Params)
	if err != nil {
		answer(nil, err)
		return
	}
	if s.spec.regions[id] != nil {
		s.registry.RunLater(call.Command, params, answer)
		return
	}
	marks, _ := json.Marshal(map[string]any{"surface": id, "revision": call.Revision}) // silent: a text and a number always encode.
	s.registry.RunUI(call.Command, params, surface.plugin, surfaceCaller(id), marks, answer)
}

// specServiceEnded makes the spec surfaces of plugin inert when its service ended, and shows the error of the protocol.
func (s *Shell) specServiceEnded(plugin string) {
	if s.spec == nil {
		return
	}
	delete(s.spec.subscribed, plugin)
	shown := false
	for _, surface := range s.spec.surfaces {
		if surface.plugin != plugin {
			continue
		}
		place, text := surface.ServiceEnded()
		if !shown {
			shown = true
			s.errors.Show(place, text, "")
		}
	}
}

// RunUI runs the command name of a spec surface on the service of owner, which registered it: from is the caller, the spec surface,
// and marks the ui {surface, revision} that the request carries (docs/spec/plugin-ui.md#events-of-the-tree).
func (r *Registry) RunUI(name string, params json.RawMessage, owner string, from, marks json.RawMessage, answer func(result any, err error)) {
	service := r.serviceOf(r.ownersOf("command", name), owner)
	if service == "" {
		answer(nil, Refuse(Unregistered, "the service of %s has not registered command %s", owner, name))
		return
	}
	request, err := commandRequest(name, params, service, nil, from)
	if err != nil {
		answer(nil, err)
		return
	}
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(request, &fields); err != nil {
		answer(nil, err)
		return
	}
	fields["ui"] = marks
	request, err = json.Marshal(fields)
	if err != nil {
		answer(nil, err)
		return
	}
	r.Reply("command.run", request, nil, answer)
}

// specRoute is what the binder asks of the spec surfaces of its window: whether a name is an element of one, whether an undeclared name
// belongs to one, and the run of its press.
type specRoute interface {
	specDeclares(name string) bool
	specInvalidName(name string) bool
	// specDrawing is the surface or the region that the window draws now, and specPress the press of an element that from drew.
	specDrawing() string
	specPress(from, name, item string, params any) bool
}

// specDeclares reports whether a mounted spec surface declares the element name.
func (s *Shell) specDeclares(name string) bool {
	if s == nil || s.spec == nil {
		return false
	}
	// A region declares its elements for its own draw only: they are elements of core everywhere else.
	if region := s.spec.regions[s.spec.drawing]; region != nil && region.names[name] {
		return true
	}
	return s.spec.elements.Declares(name)
}

// specDrawing is the spec surface or the region whose tree the window draws now, "" outside of one.
func (s *Shell) specDrawing() string {
	if s == nil || s.spec == nil {
		return ""
	}
	return s.spec.drawing
}

// specInvalidName reports an element name that belongs to a mounted spec surface but is not declared by it. It records each name once.
func (s *Shell) specInvalidName(name string) bool {
	if s == nil || s.spec == nil || s.spec.elements.Declares(name) {
		return false
	}
	for id, surface := range s.spec.surfaces {
		if surface.ownsElement(name) {
			if surface.specError(name, "ui "+id+": element name "+name+" is not declared") {
				s.fail(fmt.Errorf("ui %s: element name %s is not declared", id, name))
			}
			return true
		}
	}
	return false
}

// registerSpecCommands registers core.ui.field.set, which sets the draft of a drawn text field of a mounted spec surface as typing does
// and commits nothing (docs/spec/spec-renderer.md#local-input).
func (s *Shell) registerSpecCommands() {
	// core.ui.load is the load of the plugins of the mounted spec surfaces, each process the service of its plugin; the watchers read it
	// after each frame (docs/spec/plugin-ui.md#load).
	s.registry.Status("core.ui.load", func() any {
		var surfaces []*SpecSurface
		if s.spec != nil {
			for _, surface := range s.spec.surfaces {
				surfaces = append(surfaces, surface)
			}
		}
		process := func(surface *SpecSurface) string { return s.serviceID(surface.plugin) }
		return map[string]any{"plugins": SpecLoadOf(surfaces, process, specMonotonic())}
	})
	// core.ui.layout is the last placement of each drawn spec surface by the layout engine (docs/spec/spec-layout.md#the-recorded-placement).
	s.registry.Status("core.ui.layout", s.specLayoutState)
	s.registry.Command("core.ui.field.set", func(raw json.RawMessage) (any, error) {
		var params struct {
			Surface string `json:"surface"`
			Name    string `json:"name"`
			Item    string `json:"item"`
			Value   string `json:"value"`
		}
		if err := json.Unmarshal(raw, &params); err != nil {
			return nil, Refuse(InvalidParams, "%s", err)
		}
		var surface *SpecSurface
		if s.spec != nil {
			surface = s.spec.surfaces[params.Surface]
		}
		if surface == nil {
			return nil, Refuse(InvalidParams, "ui %s: not a mounted spec surface", params.Surface)
		}
		if surface.Inert() {
			return nil, Refuse(Inert, "element %s of %s is inert: the service of %s is not running", params.Name, params.Surface, surface.plugin)
		}
		if err := surface.SetField(params.Name, params.Item, params.Value); err != nil {
			return nil, Refuse(InvalidParams, "%s", err)
		}
		s.options.Invalidate()
		return nil, nil
	})
}

// specList draws the rows of the drawn List n, each in a row box of row, in box, the generated list box, inside a scroll container that
// fills its room (docs/spec/spec-renderer.md#windowed-lists). Each row box is keyed by its row, and its bounds of the last frame give the
// height of the row by its key; the space of the rows before and after the window is a box at the sum of the heights of those rows, an
// unmeasured row at the mean (specListRows). The scroll and the bounds of the last frame give the view of the list, which the surface
// records; the container then takes the ui.scroll of the service, else keeps the end of a list of stick end whose view was at its end.
func (s *Shell) specList(c *ui.Context, n SpecDrawn, box func(rows func()), row func(c *ui.Context, item func()) ui.Element) {
	if s.spec == nil || n.List == nil {
		box(func() {})
		return
	}
	// The scroll, the spaces, the list and the row of each child are boxes of the layout engine at the paths of the parts of the list
	// (spec_place.go); the spaces measure the height of the rows that they stand for.
	boxes := s.spec.boxesOf(n.List.Surface)
	space := func(path string, height float32) {
		s.genericListSpace(c, height, func() {})
		boxes.record(path, "genericListSpace", c.Last())
		s.spec.spaceHeights[n.List.Surface+"\x00"+path] = height
	}
	key := n.List.Surface + "\x00" + n.List.ID
	if s.spec.lists == nil {
		s.spec.lists, s.spec.listsDrawn = map[string]*specListKept{}, map[string]bool{}
	}
	kept := s.spec.lists[key]
	if kept == nil {
		kept = &specListKept{atEnd: true, heights: map[string]float32{}, keys: map[int]string{}}
		s.spec.lists[key] = kept
	}
	s.spec.listsDrawn[key] = true
	kept.from, kept.count, kept.length = specCount(n, "from"), len(n.Children), specCount(n, "length")
	measuredChanged := false
	rows := func() {
		for i, child := range n.Children {
			rowKey := specListRowKey{List: key, Row: fmt.Sprint(kept.from + i)}
			if !child.Empty && child.Item != "" {
				rowKey.Row = "item\x00" + child.Item
				kept.keys[kept.from+i] = child.Item
			}
			element := row(c.Key(rowKey), func() { s.spec.dispatcher.Draw(s, c, n.List.Surface, []SpecDrawn{child}) })
			boxes.record(fmt.Sprintf("%s/row/%d", n.Path, i), "genericListRow", element)
			// The bounds of the last frame of the row box, 0 before its first frame.
			if height := element.LayoutBounds().H; height > 0 && !child.Empty && child.Item != "" && kept.heights[child.Item] != height {
				kept.heights[child.Item] = height
				measuredChanged = true
			}
		}
	}
	heights := func() []float32 {
		out := make([]float32, kept.length)
		for index := range out {
			if item, ok := kept.keys[index]; ok {
				out[index] = kept.heights[item]
			}
		}
		return out
	}
	viewport := kept.scroll.Bounds(c).H
	placed := specListRows(SpecListHeights{Heights: heights(), From: kept.from, Count: kept.count, Top: kept.scroll.Y, Viewport: viewport})
	kept.before, kept.after = placed.Before, placed.After
	// The rows scroll in the generated scroll box of the list, which keeps its position in the scroll of the list.
	s.genericListScroll(c, func() {
		space(n.Path+"/before", kept.before)
		box(rows)
		boxes.record(n.Path, n.Kind, c.Last())
		space(n.Path+"/after", kept.after)
		s.specContent(c, boxes, n.Path+"/scroll")
	}, &kept.scroll)
	boxes.record(n.Path+"/scroll", "genericListScroll", c.Last())
	// The view of the last frame, from the scroll that the container wrote and the heights that its rows measured; a list of no last
	// frame has no bounds and shows its drawn rows.
	view := specListRows(SpecListHeights{Heights: heights(), From: kept.from, Count: kept.count, Top: kept.scroll.Y, Viewport: viewport})
	if viewport == 0 {
		view.First, view.Visible = kept.from, kept.count
	} else {
		kept.atEnd = view.AtEnd
	}
	kept.row = view.Estimate
	if measuredChanged && s.options.Invalidate != nil {
		s.options.Invalidate()
	}
	if surface := s.spec.surfaces[n.List.Surface]; surface != nil {
		if surface.views[n.List.ID] != (specView{view.First, view.Visible}) {
			surface.View(n.List.ID, view.First, view.Visible)
			if s.options.Invalidate != nil {
				s.options.Invalidate()
			}
		}
		// The container lays the frame out after this build, at the offset that it reads then.
		switch to := surface.ScrollRequest(n.List.ID); {
		case to == "start":
			kept.scroll.Y = 0
		case to == "end" || specStickEnd(n, kept.atEnd):
			kept.scroll.Y = math.MaxFloat32
		}
	}
}
