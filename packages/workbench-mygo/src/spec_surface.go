package workbench

import (
	"cmp"
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode"
	"unicode/utf8"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The shadow tree of a spec surface (docs/spec/spec-renderer.md). A spec surface is drawn by the workbench from the tree that its plugin
// declares as data: the shadow tree resolves that spec against the surface state of the plugin UI protocol (docs/spec/plugin-ui.md),
// applies the messages of the service once per frame with the reader of the protocol, windows every list, keeps the drafts of the text
// widgets, and gives the dispatcher the resolved nodes that the generated components draw. No code of this file draws.

// SpecReply is the reply {outcome, current} of a message of the service.
type SpecReply struct {
	Outcome string `json:"outcome"`
	Current int64  `json:"current"`
}

// SpecEvents receives the events of a spec surface (docs/spec/events.json); the workbench gives its *Events.
type SpecEvents interface {
	// events: forwarded
	Emit(level sok.Level, event string, fields func() map[string]any, cids []string)
}

// SpecCall is a command that an element of a spec surface runs, with its resolved params and the drawn revision.
type SpecCall struct {
	Command  string
	Params   map[string]any
	Revision int64
}

// SpecRowsRequest is the event ui.rows that asks the service for the rows of a window.
type SpecRowsRequest struct {
	Surface  string `json:"surface"`
	List     string `json:"list"`
	From     int    `json:"from"`
	Count    int    `json:"count"`
	Revision int64  `json:"revision"`
}

// SpecScrolled is the event ui.scrolled: the visible rows of a drawn list, the length of the list and whether its last row is visible
// (docs/spec/plugin-ui.md#messages).
type SpecScrolled struct {
	Surface string `json:"surface"`
	List    string `json:"list"`
	First   int    `json:"first"`
	Visible int    `json:"visible"`
	Length  int    `json:"length"`
	AtEnd   bool   `json:"atEnd"`
}

// SpecFrame is what a frame of a surface did: whether a message applied, whether a reply asked the service for the whole state, the
// windows to ask for, the views of the lists that changed and the refusals.
type SpecFrame struct {
	Applied   bool
	NeedState bool
	Rows      []SpecRowsRequest
	Scrolled  []SpecScrolled
	Refused   []string
}

// SpecDrawn is a resolved node: its kind, its place in the spec, its resolved props, its element name, the key of its row, its events,
// its children, whether it is the empty row of a row not held, whether its surface is inert and the draft of its text widget.
type SpecDrawn struct {
	Kind     string
	Path     string
	Props    map[string]any
	Expose   string
	Item     string
	Events   map[string]SpecCall
	Children []SpecDrawn
	Empty    bool
	Inert    bool
	Draft    string
	// Context is the contexts that the holders of the node provide, as accent under a card of the tone end (F1987-6.97).
	Context []string
	commit  *specCommit
	// drafts names, for each event, the field whose draft a param reads at the event; the tree never holds the typed text, which can be
	// a secret. valueName is the param of the value that a select chose.
	drafts    map[string]map[string]string
	valueName string
	suggest *drawnSuggest
	// List names the list of a drawn List, whose drawer reports its view and takes its scroll by it.
	List *SpecListOf
}

// SpecListOf is the list of a drawn List: its surface, its name and its stick, "end" or none.
type SpecListOf struct {
	Surface, ID, Stick string
}

// drawnSuggest is the suggestion list of a drawn text widget: the list of its rows, the command of a chosen row, the item that draws a row,
// and the drawn path and the spec pointer of that item.
type drawnSuggest struct {
	list, command string
	item          *specNode
	path, at      string
}

// specSuggestState is the suggestion list of a text widget: the keys of the rows it shows, the marked row and whether Escape or a choice
// closed it, until its rows change.
type specSuggestState struct {
	keys, mark string
	closed     bool
}

// SpecSuggestRow is a row of an open suggestion list: its key and the nodes that the item of the suggest draws for it.
type SpecSuggestRow struct {
	Key   string
	Nodes []SpecDrawn
}

// SpecSuggestion is the open suggestion list of a text widget: its rows and the key of its marked row; no rows while it is closed.
type SpecSuggestion struct {
	Rows []SpecSuggestRow
	Mark string
}

// specEmptyRow is the kind of the empty row that stands for a row of the window that core does not hold.
const specEmptyRow = "ListEmptyRow"

type specEvent struct {
	Command   string         `json:"command"`
	Params    map[string]any `json:"params"`
	ValueName string         `json:"valueName"`
}

// specDraftName is the field that a value of the form {draft} names: the typed text of that field of the same row.
func specDraftName(value any) (string, bool) {
	object, isObject := value.(map[string]any)
	name, isText := object["draft"].(string)
	return name, isObject && isText && len(object) == 1
}

// checkSpecDrafts refuses a press or a select of the spec whose param reads the draft of an element that the spec does not declare.
func checkSpecDrafts(surface string, spec *specNode) error {
	names := map[string]bool{}
	type draft struct{ at, name string }
	var drafts []draft
	var walk func(node *specNode, at string)
	walk = func(node *specNode, at string) {
		if node == nil {
			return
		}
		names[node.Expose] = node.Expose != ""
		for _, slot := range []string{"press", "select"} {
			event := node.Press
			if slot == "select" {
				event = node.Select
			}
			if event == nil {
				continue
			}
			for _, param := range specNames(event.Params) {
				if name, ok := specDraftName(event.Params[param]); ok {
					drafts = append(drafts, draft{at + "/" + slot + "/params/" + specToken(param), name})
				}
			}
		}
		for i := range node.Children {
			walk(&node.Children[i], at+"/children/"+strconv.Itoa(i))
		}
		walk(node.Item, at+"/item")
		for _, name := range slices.Sorted(maps.Keys(node.Cases)) {
			each := node.Cases[name]
			walk(&each, at+"/cases/"+specToken(name))
		}
		walk(node.Default, at+"/default")
	}
	walk(spec, "")
	for _, each := range drafts {
		if !names[each.name] {
			return fmt.Errorf("ui %s: draft at %s names no element %s", surface, each.at, each.name)
		}
	}
	return nil
}

type specCommit struct {
	Command   string         `json:"command"`
	ValueName string         `json:"valueName"`
	On        []string       `json:"on"`
	Params    map[string]any `json:"params"`
}

// specNode is a node of a surface spec.
type specNode struct {
	Kind     string              `json:"kind"`
	ID       string              `json:"id"`
	Props    map[string]any      `json:"props"`
	Children []specNode          `json:"children"`
	Item     *specNode           `json:"item"`
	On       any                 `json:"on"`
	Cases    map[string]specNode `json:"cases"`
	Default  *specNode           `json:"default"`
	When     map[string]any      `json:"when"`
	Expose   string              `json:"expose"`
	Press    *specEvent          `json:"press"`
	Select   *specEvent          `json:"select"`
	Commit   *specCommit         `json:"commit"`
	Suggest  *specSuggestSpec    `json:"suggest"`
	Stick    string              `json:"stick"`
}

// specMessage is a message of the service that waits for the next frame, with the function that answers its view call.
// specSuggestSpec is the member suggest of a text widget: the list of its rows, the item that draws a row and the command of a choice.
type specSuggestSpec struct {
	List    string    `json:"list"`
	Item    *specNode `json:"item"`
	Command string    `json:"command"`
}

type specMessage struct {
	call   string
	params json.RawMessage
	answer func(SpecReply, error)
}

// specView is the visible rows of a list that the host reports.
type specView struct{ first, visible int }

// SpecSurface is the shadow tree of one mounted spec surface.
type SpecSurface struct {
	plugin, surface string
	spec            specNode
	caps            sok.UICaps
	maxBytes        int
	events          SpecEvents
	// drawnRevision is the revision of the built tree and presentedRevision the last one whose frame was presented.
	drawnRevision, presentedRevision int64
	state                            *sok.UISurface
	pending                          []specMessage
	tree                             []SpecDrawn
	nodes                            int
	dirty                            bool
	builds                           int
	views                            map[string]specView
	// scrolled holds the last ui.scrolled of each list, and scrolls the ui.scroll of each list that its drawer has not taken.
	scrolled map[string]SpecScrolled
	scrolls  map[string]string
	asked    map[string]SpecRowsRequest
	inFlight map[string]bool
	drafts   map[string]*specFieldState
	suggests map[string]*specSuggestState
	updates  int
	applied  int
	refused  map[string]int
	// clock reads the time in milliseconds; received and appliedAt hold the times of the messages received and applied in the last
	// second, applies and layouts the times of the last 256 applies and builds (docs/spec/plugin-ui.md#load).
	clock     func() float64
	received  []float64
	appliedAt []float64
	applies   []specSample
	layouts   []specSample
	// texts holds the last text of each format by drawn path and spec pointer, which a format of a value that is no text keeps.
	texts map[string]string
	// problems are the errors of drawing, each reported once.
	problems []string
	reported map[string]bool
	// unfit is the first prop of the last build whose resolved value its component cannot draw, such as a color that names no theme token.
	unfit string
}

// SpecProp is a prop of a generated component that a spec node of its kind must hold (Required) or whose value names a theme token
// (Kind "color"); generatedSpecProps holds them by kind.
type SpecProp struct {
	Name     string
	Kind     string
	Required bool
}

// specKindProps is the props of each generated kind.
var specKindProps = generatedSpecProps()

// NewSpecSurface returns the shadow tree of surface of plugin with its spec, at revision 0 and with no tree until a state applies. The
// reader of the protocol (sok.ApplyUIMessage) applies its messages under caps, which the host takes from sok.DefaultUICaps, the caps of
// docs/spec/plugin-ui.json.
func NewSpecSurface(plugin, surface string, spec json.RawMessage, caps sok.UICaps) (*SpecSurface, error) {
	var root specNode
	if err := json.Unmarshal(spec, &root); err != nil {
		return nil, fmt.Errorf("ui %s: spec: %w", surface, err)
	}
	var raw any
	if err := json.Unmarshal(spec, &raw); err != nil {
		return nil, fmt.Errorf("ui %s: spec: %w", surface, err)
	}
	if err := checkSpecNode(surface, raw, ""); err != nil {
		return nil, err
	}
	if err := checkSpecDrafts(surface, &root); err != nil {
		return nil, err
	}
	return &SpecSurface{
		plugin: plugin, surface: surface, spec: root, caps: caps, state: sok.NewUISurface(), clock: specMonotonic,
		views: map[string]specView{}, scrolled: map[string]SpecScrolled{}, scrolls: map[string]string{}, asked: map[string]SpecRowsRequest{}, inFlight: map[string]bool{},
		drafts: map[string]*specFieldState{}, suggests: map[string]*specSuggestState{}, refused: map[string]int{}, texts: map[string]string{}, reported: map[string]bool{},
	}, nil
}

// SetMaxBytes sets the cap of bytes of the state of the surface, the maxBytes of its ui.surfaces declaration; 0 keeps the cap stateBytes
// (docs/spec/plugin-ui.md#caps).
func (s *SpecSurface) SetMaxBytes(maxBytes int) { s.maxBytes = maxBytes }

// SetClock gives the surface the clock of its load, in milliseconds.
func (s *SpecSurface) SetClock(clock func() float64) { s.clock = clock }

// SetEvents gives the surface the receiver of its events.
func (s *SpecSurface) SetEvents(events SpecEvents) { s.events = events }

// emit emits event at level with fields when the surface has a receiver of events.
func (s *SpecSurface) emit(level sok.Level, event string, fields map[string]any) {
	if s.events != nil {
		// events: workbench.ui.applied, workbench.ui.presented, workbench.ui.inert
		s.events.Emit(level, event, func() map[string]any { return fields }, nil)
	}
}

// Presented records that the frame which draws the tree was presented: workbench.ui.presented once per drawn revision.
func (s *SpecSurface) Presented() {
	if s.drawnRevision > s.presentedRevision {
		s.presentedRevision = s.drawnRevision
		s.emit(sok.LevelDebug, "workbench.ui.presented", map[string]any{"surface": s.surface, "revision": s.drawnRevision})
	}
}

// inert records a press, a key or a commit that reached the surface while its service is not running.
func (s *SpecSurface) inert() {
	s.emit(sok.LevelInfo, "workbench.ui.inert", map[string]any{"surface": s.surface, "plugin": s.plugin})
}

// Revision is the revision of the applied state.
func (s *SpecSurface) Revision() int64 { return s.state.Revision }

// Inert reports whether the service of the surface is not running.
func (s *SpecSurface) Inert() bool { return s.state.Inert }

// Offer holds a message of the service until the next frame; answer receives its reply then.
func (s *SpecSurface) Offer(call string, params json.RawMessage, answer func(SpecReply, error)) {
	s.pending = append(s.pending, specMessage{call: call, params: params, answer: answer})
	s.received = specLastSecond(append(s.received, s.clock()), s.clock())
}

// Frame applies the messages held since the last frame in their order, builds the tree once when one of them applied, refuses the frame
// when its tree holds more nodes than the cap, answers each message and asks for the windows that the held rows do not cover.
func (s *SpecSurface) Frame() SpecFrame {
	var frame SpecFrame
	if len(s.pending) > 0 {
		// undos holds the undo of each applied message of the frame; a tree over the cap nodes runs them in reverse order.
		var undos []func()
		appliedNow, inFlight := 0, maps.Clone(s.inFlight)
		type answered struct {
			message specMessage
			reply   SpecReply
			err     error
		}
		answers := make([]answered, 0, len(s.pending))
		for _, message := range s.pending {
			s.updates++
			if message.call == "ui.rows.reply" && !s.requested(message.params) {
				answers = append(answers, answered{message: message, reply: SpecReply{Outcome: "stale", Current: s.state.Revision}})
				continue
			}
			started := s.clock()
			reply, undo, err := s.applyMessage(message)
			if err == nil && reply.Outcome == "applied" {
				s.applies = specLast256(append(s.applies, specSample{at: started, ms: s.clock() - started}))
			}
			if err != nil {
				reason := "shape"
				if refusal, ok := err.(*sok.UIRefusal); ok {
					reason = refusal.Reason
				}
				s.refused[reason]++
				frame.Refused = append(frame.Refused, err.Error())
				answers = append(answers, answered{message: message, err: err})
				continue
			}
			switch reply.Outcome {
			case "need-state":
				frame.NeedState = true
			case "applied":
				undos = append(undos, undo)
				appliedNow++
				if message.call == "ui.state" {
					s.inFlight = map[string]bool{}
				} else if message.call == "ui.rows.reply" {
					var rows struct{ List string }
					// The reader has read the same params; a list that does not decode holds no request in flight.
					if err := json.Unmarshal(message.params, &rows); err == nil {
						delete(s.inFlight, rows.List)
					}
				}
			}
			answers = append(answers, answered{message: message, reply: SpecReply{Outcome: reply.Outcome, Current: reply.Current}})
		}
		s.pending = nil
		if appliedNow > 0 {
			tree, nodes := s.build()
			if nodes > s.caps.Nodes || s.unfit != "" {
				for i := len(undos) - 1; i >= 0; i-- {
					undos[i]()
				}
				s.inFlight = inFlight
				// A tree over the cap is refused by the cap nodes; a prop that its component cannot draw is refused as a shape.
				text, reason := fmt.Sprintf("ui %s: %d nodes exceed the cap %d", s.surface, nodes, s.caps.Nodes), "nodes"
				if nodes <= s.caps.Nodes {
					text, reason = s.unfit, "shape"
				}
				s.unfit = ""
				s.refused[reason]++
				frame.Refused = append(frame.Refused, text)
				for i := range answers {
					answers[i].err = &sok.UIRefusal{Reason: reason, Text: text}
				}
			} else {
				s.tree, s.nodes, s.dirty = tree, nodes, false
				s.applied += appliedNow
				now := s.clock()
				for range appliedNow {
					s.appliedAt = append(s.appliedAt, now)
				}
				s.appliedAt = specLastSecond(s.appliedAt, now)
				frame.Applied = true
				s.drawnRevision = s.state.Revision
				for _, answer := range answers {
					if answer.err == nil && answer.reply.Outcome == "applied" {
						s.emit(sok.LevelDebug, "workbench.ui.applied", map[string]any{"surface": s.surface, "revision": answer.reply.Current})
					}
				}
			}
		}
		for _, answer := range answers {
			if answer.message.answer != nil {
				answer.message.answer(answer.reply, answer.err)
			}
		}
	}
	frame.Rows = s.ask()
	frame.Scrolled = s.scrolledViews()
	return frame
}

// scrolledViews returns the ui.scrolled of each drawn list whose view or length changed since its last ui.scrolled, by list name.
func (s *SpecSurface) scrolledViews() []SpecScrolled {
	lists := make([]string, 0, len(s.views))
	for list := range s.views {
		lists = append(lists, list)
	}
	slices.Sort(lists)
	var changed []SpecScrolled
	for _, list := range lists {
		view, length := s.views[list], s.held(list).Length
		now := SpecScrolled{Surface: s.surface, List: list, First: view.first, Visible: view.visible, Length: length,
			AtEnd: view.first+view.visible >= length}
		if last, sent := s.scrolled[list]; !sent || last != now {
			s.scrolled[list] = now
			changed = append(changed, now)
		}
	}
	return changed
}

// Unview forgets the view of list, which the host no longer draws; its next View is reported again.
func (s *SpecSurface) Unview(list string) {
	delete(s.views, list)
	delete(s.scrolled, list)
	delete(s.scrolls, list)
}

// Scroll keeps the ui.scroll of the service to the start or the end of the drawn list for its drawer, which takes it with ScrollRequest
// at the next frame (docs/spec/plugin-ui.md#messages).
func (s *SpecSurface) Scroll(list, to string) error {
	if to != "start" && to != "end" {
		return fmt.Errorf("view call ui.scroll params must be {surface, list, to} with to start or end")
	}
	if _, drawn := s.views[list]; !drawn {
		return fmt.Errorf("ui %s: list %s is not drawn", s.surface, list)
	}
	s.scrolls[list] = to
	s.dirty = true
	return nil
}

// ScrollRequest takes the scroll that the service asked for list, "start" or "end", and "" when it asked none.
func (s *SpecSurface) ScrollRequest(list string) string {
	to := s.scrolls[list]
	delete(s.scrolls, list)
	return to
}

// applyMessage applies one message with the reader of the protocol and returns its reply and its undo. Params that are no JSON are
// refused as the reader refuses a shape.
func (s *SpecSurface) applyMessage(message specMessage) (sok.UIReply, func(), error) {
	var params any
	if err := json.Unmarshal(message.params, &params); err != nil {
		return sok.UIReply{}, nil, &sok.UIRefusal{Reason: "shape", Text: fmt.Sprintf("ui %s: params of %s are no JSON: %v", s.surface, message.call, err)}
	}
	return sok.ApplyUIMessage(s.state, message.call, params, s.caps, s.maxBytes)
}

// held returns the window of list that core holds, empty when the state has no such list.
func (s *SpecSurface) held(list string) sok.UIWindow {
	if window := s.state.Lists[list]; window != nil {
		return *window
	}
	return sok.UIWindow{}
}

// requested reports whether a rows reply has the range of the latest request of its list, or the shorter tail of that range at the end of
// the list.
func (s *SpecSurface) requested(params json.RawMessage) bool {
	var reply struct {
		List string            `json:"list"`
		From int               `json:"from"`
		Rows []json.RawMessage `json:"rows"`
	}
	if json.Unmarshal(params, &reply) != nil {
		return true // the reader refuses the shape.
	}
	request, ok := s.asked[reply.List]
	if !ok || reply.From != request.From {
		return false
	}
	return len(reply.Rows) == request.Count || len(reply.Rows) < request.Count && reply.From+len(reply.Rows) == s.held(reply.List).Length
}

// View records the visible rows of list that the host draws: first is the index of the first visible row and visible their number.
func (s *SpecSurface) View(list string, first, visible int) {
	if s.views[list] != (specView{first, visible}) {
		s.views[list] = specView{first, visible}
		s.dirty = true
	}
}

// window returns the range [from, end) of list that the renderer draws: the window around the visible rows when the host reported them,
// else the held window.
func (s *SpecSurface) window(list string) (int, int) {
	held := s.held(list)
	view, ok := s.views[list]
	if !ok {
		return held.From, held.From + min(len(held.Rows), s.caps.WindowRows)
	}
	first := min(max(view.first, 0), max(held.Length-view.visible, 0))
	from := max(first-view.visible, 0)
	end := min(first+2*view.visible, held.Length, from+s.caps.WindowRows)
	return from, max(end, from)
}

// ask returns the requests of the windows that the held rows do not cover and that are not in flight.
func (s *SpecSurface) ask() []SpecRowsRequest {
	var requests []SpecRowsRequest
	lists := make([]string, 0, len(s.views))
	for list := range s.views {
		lists = append(lists, list)
	}
	sort.Strings(lists)
	for _, list := range lists {
		if s.inFlight[list] || s.state.Revision == 0 {
			continue
		}
		from, end := s.window(list)
		held := s.held(list)
		if end <= from || held.From <= from && end <= held.From+len(held.Rows) {
			continue
		}
		request := SpecRowsRequest{Surface: s.surface, List: list, From: from, Count: end - from, Revision: s.state.Revision}
		s.asked[list], s.inFlight[list] = request, true
		requests = append(requests, request)
	}
	return requests
}

// Tree returns the drawn tree, built again when a view, a draft or the inert state changed it since the last build.
func (s *SpecSurface) Tree() []SpecDrawn {
	if s.dirty && s.state.Revision > 0 {
		s.tree, s.nodes = s.build()
		s.dirty = false
	}
	return s.tree
}

// build resolves the spec against the surface state and the local state, and returns the tree and the number of its nodes.
func (s *SpecSurface) build() ([]SpecDrawn, int) {
	defer s.timeLayout(s.clock())
	s.builds++
	s.unfit = ""
	nodes := 0
	tree := s.resolve(s.spec, nil, "", "0", "", &nodes)
	specProvide(tree, nil)
	return tree, nodes
}

// resolve returns the drawn nodes of node: none when its when test fails or a Switch has no case, else one. path is the drawn path
// and at the JSON pointer of the node in the spec.
func (s *SpecSurface) resolve(node specNode, row any, item, path, at string, nodes *int) []SpecDrawn {
	if node.When != nil && !s.test(node.When, row, at+"/when", path) {
		return nil
	}
	if node.Kind == "Switch" {
		value := s.value(node.On, row, at+"/on", path)
		on, ok := specWord(value)
		if chosen, found := node.Cases[on]; ok && value != nil && found {
			return s.resolve(chosen, row, item, path+"/"+on, at+"/cases/"+specToken(on), nodes)
		}
		if node.Default != nil {
			return s.resolve(*node.Default, row, item, path+"/default", at+"/default", nodes)
		}
		return nil
	}
	if node.Kind == "Each" {
		// Each draws its item once per element of its array, with the element as the row item: (docs/spec/spec-renderer.md#generic-kinds).
		// default: items that are no array draw no element, as on the page.
		elements, _ := s.value(node.Props["items"], row, at+"/props/items", path).([]any)
		if node.Item == nil {
			return nil
		}
		// The prop key is the row key of the nodes under an element; without it they keep the row key of the holder.
		key, keyed := node.Props["key"]
		var drawn []SpecDrawn
		for i, element := range elements {
			own := item
			if keyed {
				// default: a key of no text is the empty row key, as on the page.
				own = ""
				if word, ok := specWord(s.value(key, element, at+"/props/key", path)); ok {
					own = word
				}
			}
			drawn = append(drawn, s.resolve(*node.Item, element, own, path+"/"+strconv.Itoa(i), at+"/item", nodes)...)
		}
		return drawn
	}
	*nodes++
	drawn := SpecDrawn{Kind: node.Kind, Path: path, Props: map[string]any{}, Expose: node.Expose, Item: item, Inert: s.state.Inert}
	for name, value := range node.Props {
		drawn.Props[name] = s.value(value, row, at+"/props/"+specToken(name), path)
	}
	for _, prop := range specKindProps[node.Kind] {
		if text, ok := drawn.Props[prop.Name].(string); prop.Kind == "color" && s.unfit == "" && (!ok || !specIsToken(text)) {
			if _, held := drawn.Props[prop.Name]; held {
				s.unfit = fmt.Sprintf("ui %s: color %v at %s is no theme token", s.surface, drawn.Props[prop.Name], at+"/props/"+specToken(prop.Name))
			}
		}
	}
	for name, event := range map[string]*specEvent{"press": node.Press, "select": node.Select} {
		if event != nil {
			if drawn.Events == nil {
				drawn.Events = map[string]SpecCall{}
			}
			values := map[string]any{}
			for param, value := range event.Params {
				if field, ok := specDraftName(value); !ok {
					values[param] = value
				} else {
					if drawn.drafts == nil {
						drawn.drafts = map[string]map[string]string{}
					}
					if drawn.drafts[name] == nil {
						drawn.drafts[name] = map[string]string{}
					}
					drawn.drafts[name][param] = field
				}
			}
			if name == "select" {
				// default: a select names its chosen value value, as a commit names its draft.
				drawn.valueName = cmp.Or(event.ValueName, "value")
			}
			params := s.params(values, row, at+"/"+name+"/params", path)
			drawn.Events[name] = SpecCall{Command: event.Command, Params: params, Revision: s.state.Revision}
		}
	}
	if prop, isField := generatedSpecFields[node.Kind]; node.Commit != nil || isField {
		drawn.Draft = s.fieldText(node.Expose, item, drawn.Props[prop])
		if node.Commit != nil {
			params := s.params(node.Commit.Params, row, at+"/commit/params", path)
			commit := specCommit{Command: node.Commit.Command, ValueName: node.Commit.ValueName, On: node.Commit.On, Params: params}
			// The protocol defaults: the draft goes in params.value, and the field commits on Enter and on blur.
			if commit.ValueName == "" {
				commit.ValueName = "value"
			}
			if commit.On == nil {
				commit.On = []string{"enter", "blur"}
			}
			drawn.commit = &commit
		}
		// A suggestion list names the list of its rows and the command that a chosen row runs (docs/spec/spec-renderer.md#generic-kinds).
		if node.Suggest != nil && node.Suggest.List != "" && node.Suggest.Command != "" {
			drawn.suggest = &drawnSuggest{list: node.Suggest.List, command: node.Suggest.Command, item: node.Suggest.Item, path: path + "/suggest", at: at + "/suggest/item"}
		}
	}
	for i, child := range node.Children {
		drawn.Children = append(drawn.Children, s.resolve(child, row, item, path+"/"+strconv.Itoa(i), at+"/children/"+strconv.Itoa(i), nodes)...)
	}
	if node.Kind == "List" && node.ID != "" && node.Item != nil {
		from, end := s.window(node.ID)
		held := s.held(node.ID)
		drawn.Props["length"], drawn.Props["from"] = held.Length, from
		stick := ""
		if node.Stick == "end" {
			stick = "end"
		}
		drawn.List = &SpecListOf{Surface: s.surface, ID: node.ID, Stick: stick}
		for index := from; index < end; index++ {
			rowPath := path + "/" + strconv.Itoa(index)
			if index < held.From || index >= held.From+len(held.Rows) {
				*nodes++
				drawn.Children = append(drawn.Children, SpecDrawn{Kind: specEmptyRow, Path: rowPath, Empty: true, Inert: s.state.Inert})
				continue
			}
			held := held.Rows[index-held.From]
			drawn.Children = append(drawn.Children, s.resolve(*node.Item, held.Value, held.Key, rowPath, at+"/item", nodes)...)
		}
	}
	return []SpecDrawn{drawn}
}

// value resolves a value (docs/spec/plugin-ui.md#surface-spec): a pointer into the state, a pointer into the value of the row
// (item: alone reads the whole row), a literal text, a format, or a literal. at is its JSON pointer in the spec.
func (s *SpecSurface) value(value any, row any, at, path string) any {
	switch value := value.(type) {
	case string:
		if value == "item:" {
			return row
		}
		if strings.HasPrefix(value, "item:/") {
			return specPointer(row, strings.TrimPrefix(value, "item:"))
		}
		if strings.HasPrefix(value, "/") {
			return specPointer(s.state.State, value)
		}
	case map[string]any:
		if text, ok := value["text"].(string); ok && len(value) == 1 {
			return text
		}
		template, isFormat := value["format"].(string)
		if values, ok := value["values"].(map[string]any); isFormat && ok && len(value) == 2 {
			return s.format(template, values, row, at, path)
		}
	}
	return value
}

// params resolves each value of the params of an event.
func (s *SpecSurface) params(params map[string]any, row any, at, path string) map[string]any {
	resolved := make(map[string]any, len(params))
	for name, value := range params {
		resolved[name] = s.value(value, row, at+"/"+specToken(name), path)
	}
	return resolved
}

// format writes template with each {name} replaced by the text of its value; a value that is no text, number, boolean or null is
// reported once and the format keeps its last text.
func (s *SpecSurface) format(template string, values map[string]any, row any, at, path string) string {
	key := path + "\x00" + at
	pieces, _ := specTemplate(template) // silent: NewSpecSurface refused a template with an unclosed brace.
	var text strings.Builder
	for _, piece := range pieces {
		if !piece.name {
			text.WriteString(piece.text)
			continue
		}
		word, ok := specWord(s.value(values[piece.text], row, at+"/values/"+specToken(piece.text), path))
		if !ok {
			s.problem(fmt.Sprintf("ui %s: format at %s value %s is not a text, number, boolean or null", s.surface, at, piece.text))
			return s.texts[key]
		}
		text.WriteString(word)
	}
	s.texts[key] = text.String()
	return text.String()
}

// problem records an error of drawing once.
func (s *SpecSurface) problem(text string) {
	if !s.reported[text] {
		s.reported[text] = true
		s.problems = append(s.problems, text)
	}
}

func (s *SpecSurface) specError(name, text string) bool {
	if !s.ownsElement(name) {
		return false
	}
	before := len(s.problems)
	s.problem(text)
	return len(s.problems) != before
}

// Problems are the errors of drawing so far, each once, in their order.
func (s *SpecSurface) Problems() []string { return slices.Clone(s.problems) }

// test evaluates a when test: eq and ne compare two values as JSON values, in looks for a value in an array, empty holds for null,
// "", [] and {}, and not negates a test.
func (s *SpecSurface) test(test map[string]any, row any, at, path string) bool {
	for op, operand := range test {
		switch op {
		case "not":
			// default: checkSpecTest accepted the test, so not holds an object.
			inner, _ := operand.(map[string]any)
			return !s.test(inner, row, at+"/not", path)
		case "empty":
			switch value := s.value(operand, row, at+"/empty", path).(type) {
			case nil:
				return true
			case string:
				return value == ""
			case []any:
				return len(value) == 0
			case map[string]any:
				return len(value) == 0
			}
			return false
		case "eq", "ne", "in":
			// default: an operand that is no pair fails the test below.
			pair, _ := operand.([]any)
			if len(pair) != 2 {
				return false
			}
			a, b := s.value(pair[0], row, at+"/"+op+"/0", path), s.value(pair[1], row, at+"/"+op+"/1", path)
			if op == "in" {
				// default: in against a value that is no array holds for no choice.
				choices, _ := b.([]any)
				return slices.ContainsFunc(choices, func(choice any) bool { return specEqual(a, choice) })
			}
			return specEqual(a, b) == (op == "eq")
		}
	}
	return false
}

// specEqual reports whether a and b are equal JSON values: numbers by value and objects by members, as their JSON texts with sorted
// members compare.
func specEqual(a, b any) bool {
	left, _ := json.Marshal(a) // silent: a value read from JSON encodes.
	// silent: a value read from JSON always encodes.
	right, _ := json.Marshal(b)
	return string(left) == string(right)
}

// specWord is the text of a value: a text, a number in its JSON form, true or false, and the empty text for null; ok is false for an
// array or an object.
func specWord(value any) (string, bool) {
	switch value := value.(type) {
	case nil:
		return "", true
	case string:
		return value, true
	case bool, float64, int, int64:
		encoded, _ := json.Marshal(value) // silent: a number or a boolean encodes.
		return string(encoded), true
	}
	return "", false
}

// specToken is name as a token of a JSON pointer.
func specToken(name string) string {
	return strings.ReplaceAll(strings.ReplaceAll(name, "~", "~0"), "/", "~1")
}

// specPiece is a piece of a format template: a text, or the name of a value when name.
type specPiece struct {
	text string
	name bool
}

// specTemplate splits a format template into texts and names; {{ and }} write one brace, and unclosed reports a lone brace.
func specTemplate(template string) (pieces []specPiece, unclosed bool) {
	var text strings.Builder
	for i := 0; i < len(template); i++ {
		ch := template[i]
		switch {
		case (ch == '{' || ch == '}') && i+1 < len(template) && template[i+1] == ch:
			text.WriteByte(ch)
			i++
		case ch == '{':
			end := strings.IndexByte(template[i+1:], '}')
			if end < 0 || strings.ContainsRune(template[i+1:i+1+end], '{') {
				return nil, true
			}
			pieces = append(pieces, specPiece{text: text.String()}, specPiece{text: template[i+1 : i+1+end], name: true})
			text.Reset()
			i += end + 1
		case ch == '}':
			return nil, true
		default:
			text.WriteByte(ch)
		}
	}
	return append(pieces, specPiece{text: text.String()}), false
}

// specMembers are the members of a node of a surface spec.
var specMembers = map[string]bool{"kind": true, "props": true, "children": true, "id": true, "item": true, "on": true, "cases": true,
	"default": true, "when": true, "expose": true, "press": true, "commit": true, "select": true, "region": true, "virtual": true,
	"stick": true, "suggest": true, "keys": true, "autoFocus": true}

// specNames are the member names of object, sorted.
func specNames(object map[string]any) []string {
	names := make([]string, 0, len(object))
	for name := range object {
		names = append(names, name)
	}
	sort.Strings(names)
	return names
}

// checkSpecNode refuses a node at the pointer at with a member that a node does not have, a when that is not one test, or a format
// that names no value or has a lone brace, and checks the nodes inside it.
func checkSpecNode(surface string, node any, at string) error {
	// default: a node that is no object has no member and is refused by kind.
	object, _ := node.(map[string]any)
	for _, name := range specNames(object) {
		if !specMembers[name] {
			return fmt.Errorf("ui %s: node at %s has no member %s", surface, at, name)
		}
	}
	if when, ok := object["when"]; ok {
		if err := checkSpecTest(surface, when, at, at+"/when"); err != nil {
			return err
		}
	}
	values := map[string]any{}
	// default: a node without props has no prop values to check.
	props, _ := object["props"].(map[string]any)
	for name, value := range props {
		values[at+"/props/"+specToken(name)] = value
	}
	if on, ok := object["on"]; ok {
		values[at+"/on"] = on
	}
	for _, slot := range []string{"press", "select", "commit"} {
		// default: a node without this event slot has no params to check.
		event, _ := object[slot].(map[string]any)
		// default: an event without params has no param values to check.
		params, _ := event["params"].(map[string]any)
		for name, value := range params {
			values[at+"/"+slot+"/params/"+specToken(name)] = value
		}
	}
	for _, pointer := range specNames(values) {
		if err := checkSpecValue(surface, values[pointer], pointer); err != nil {
			return err
		}
	}
	if err := checkSpecProps(surface, object, at); err != nil {
		return err
	}
	// default: a node without children nests no child node.
	children, _ := object["children"].([]any)
	nested := map[string]any{}
	for i, child := range children {
		nested[at+"/children/"+strconv.Itoa(i)] = child
	}
	if item, ok := object["item"]; ok {
		nested[at+"/item"] = item
	}
	// default: a node without cases nests no case node.
	cases, _ := object["cases"].(map[string]any)
	for name, each := range cases {
		nested[at+"/cases/"+specToken(name)] = each
	}
	if each, ok := object["default"]; ok {
		nested[at+"/default"] = each
	}
	for _, pointer := range specNames(nested) {
		if err := checkSpecNode(surface, nested[pointer], pointer); err != nil {
			return err
		}
	}
	return nil
}

// checkSpecProps refuses a node at the pointer at of a generated kind that misses a required prop, or whose color prop is a literal that
// names no theme token. A color read from the state or a row is checked when the tree builds.
func checkSpecProps(surface string, object map[string]any, at string) error {
	// default: a node without a kind has no generated kind and no required prop.
	kind, _ := object["kind"].(string)
	// default: a node without props misses every required prop, refused below.
	props, _ := object["props"].(map[string]any)
	for _, prop := range specKindProps[kind] {
		value, held := props[prop.Name]
		if !held {
			if prop.Required {
				return fmt.Errorf("ui %s: node %s at %s misses the prop %s", surface, kind, at, prop.Name)
			}
			continue
		}
		text, literal := value.(string)
		if prop.Kind == "color" && literal && text != "item:" && !strings.HasPrefix(text, "item:/") && !strings.HasPrefix(text, "/") && !specIsToken(text) {
			return fmt.Errorf("ui %s: color %s at %s is no theme token", surface, text, at+"/props/"+specToken(prop.Name))
		}
	}
	return nil
}

// checkSpecTest refuses a when test of the node at node that is not exactly one of eq, ne, in, empty and not.
func checkSpecTest(surface string, test any, node, at string) error {
	refused := fmt.Errorf("ui %s: when at %s must be one of eq, ne, in, empty, not", surface, node)
	// default: a test that is no object has no member and is refused below.
	object, _ := test.(map[string]any)
	if len(object) != 1 {
		return refused
	}
	for op, operand := range object {
		switch op {
		case "not":
			return checkSpecTest(surface, operand, node, at+"/not")
		case "empty":
			return checkSpecValue(surface, operand, at+"/empty")
		case "eq", "ne", "in":
			pair, ok := operand.([]any)
			if !ok || len(pair) != 2 {
				return refused
			}
			for i, value := range pair {
				if err := checkSpecValue(surface, value, at+"/"+op+"/"+strconv.Itoa(i)); err != nil {
					return err
				}
			}
			return nil
		}
	}
	return refused
}

// checkSpecValue refuses a format at the pointer at whose template has a lone brace or names no value of its values.
func checkSpecValue(surface string, value any, at string) error {
	// default: a value that is no object is no format and has nothing to check.
	object, _ := value.(map[string]any)
	template, isFormat := object["format"].(string)
	values, ok := object["values"].(map[string]any)
	if !isFormat || !ok || len(object) != 2 {
		return nil
	}
	pieces, unclosed := specTemplate(template)
	if unclosed {
		return fmt.Errorf("ui %s: format at %s has an unclosed brace", surface, at)
	}
	for _, piece := range pieces {
		if _, found := values[piece.text]; piece.name && !found {
			return fmt.Errorf("ui %s: format at %s names no value %s", surface, at, piece.text)
		}
	}
	for _, name := range specNames(values) {
		if err := checkSpecValue(surface, values[name], at+"/values/"+specToken(name)); err != nil {
			return err
		}
	}
	return nil
}

// specPointer returns the value at the JSON pointer pointer of value, or nil.
func specPointer(value any, pointer string) any {
	if pointer == "" {
		return value
	}
	for _, token := range strings.Split(pointer[1:], "/") {
		token = strings.ReplaceAll(strings.ReplaceAll(token, "~1", "/"), "~0", "~")
		switch container := value.(type) {
		case map[string]any:
			value = container[token]
		case []any:
			index, err := strconv.Atoi(token)
			if err != nil || index < 0 || index >= len(container) {
				return nil
			}
			value = container[index]
		default:
			return nil
		}
	}
	return value
}

func draftKey(expose, item string) string { return expose + "\x00" + item }

// SetDraft sets the draft of the text widget expose in the row item, as the widget and core.ui.field.set set it.
func (s *SpecSurface) SetDraft(expose, item, value string) {
	*s.DraftOf(expose, item) = value
	s.dirty = true
}

// SetField sets the draft of the drawn text field expose in the row item to value, as core.ui.field.set does; a name that is no drawn
// field of the surface is refused (docs/spec/spec-renderer.md#local-input).
func (s *SpecSurface) SetField(expose, item, value string) error {
	if node := s.drawnOf(expose, item); node == nil || generatedSpecFields[node.Kind] == "" {
		if item == "" {
			return fmt.Errorf("ui %s: %s is no drawn text field", s.surface, expose)
		}
		return fmt.Errorf("ui %s: %s of row %s is no drawn text field", s.surface, expose, item)
	}
	s.SetDraft(expose, item, value)
	return nil
}

// Draft is the draft of the text widget expose in the row item.
func (s *SpecSurface) Draft(expose, item string) string {
	if field, ok := s.drafts[draftKey(expose, item)]; ok {
		return field.text
	}
	return ""
}

// DraftOf is the draft of the text widget expose in the row item that the surface keeps, which the text input of the widget binds, so a
// commit reads what the person typed.
func (s *SpecSurface) DraftOf(expose, item string) *string { return &s.fieldOf(expose, item).text }

// specFieldState is a text widget: text is the text that it shows, which its input binds; clean is the text that it last took from its
// prop or sent by a commit, so a person typed while text differs from it; base is the last value of its prop, nil for a widget of none.
type specFieldState struct {
	text, clean string
	base        *string
}

// fieldOf is the text widget expose in the row item.
func (s *SpecSurface) fieldOf(expose, item string) *specFieldState {
	key := draftKey(expose, item)
	field, ok := s.drafts[key]
	if !ok {
		field = &specFieldState{}
		s.drafts[key] = field
	}
	return field
}

// fieldText is the text of the text widget expose in the row item, whose prop is now: a new prop replaces the text unless a person typed
// since.
func (s *SpecSurface) fieldText(expose, item string, now any) string {
	field := s.fieldOf(expose, item)
	if value, ok := now.(string); ok && (field.base == nil || *field.base != value) {
		field.base = &value
		if field.text == field.clean {
			field.text, field.clean = value, value
		}
	}
	return field.text
}

// CommitKey returns the command that the key key of the text widget expose in the row item commits: an Enter of no modifier
// ("Shift+Enter" breaks the line), not during a composition and not while its suggestion list is open, as Commit gives it for enter.
func (s *SpecSurface) CommitKey(expose, item, key string, composing, suggesting bool) (SpecCall, bool) {
	if key != "Enter" || suggesting {
		return SpecCall{}, false
	}
	return s.Commit(expose, item, "enter", composing)
}

// specSuggestWord is the rest of the word before caret, in code points, in draft while that word starts with @: the prefix that the
// suggestion list filters by.
func specSuggestWord(draft string, caret int) (string, bool) {
	runes := []rune(draft)
	caret = min(max(caret, 0), len(runes))
	start := caret
	for start > 0 && !unicode.IsSpace(runes[start-1]) {
		start--
	}
	word := string(runes[start:caret])
	if !strings.HasPrefix(word, "@") {
		return "", false
	}
	return word[1:], true
}

// specSuggestSide is the side of the suggestion list of a text area: above the caret from top to bottom when the list of the height list
// fits between the caret and the start edge of the window, else below when the window of the height window has more room below than
// above, else above. The margin to the window is 0.
func specSuggestSide(top, bottom, list, window float32) string {
	if list <= top || window-bottom <= top {
		return "above"
	}
	return "below"
}

// Suggestions is the suggestion list of the text widget expose in the row item at caret, in code points: while the word before the caret
// starts with @, the rows of its list whose value name starts with the rest of the word, case-insensitive, each drawn by the item of the
// suggest, and the key of the marked row, the first one unless the arrows moved it; no rows while the word starts with no @ and after
// Escape or a choice until the choices change.
func (s *SpecSurface) Suggestions(expose, item string, caret int) SpecSuggestion {
	key := draftKey(expose, item)
	drawn := s.drawnOf(expose, item)
	word, ok := "", false
	if drawn != nil && drawn.suggest != nil && !s.state.Inert {
		word, ok = specSuggestWord(s.Draft(expose, item), caret)
	}
	if !ok {
		delete(s.suggests, key)
		return SpecSuggestion{}
	}
	suggest := *drawn.suggest
	prefix := strings.ToLower(word)
	var rows []sok.UIRow
	var keys []string
	for _, row := range s.held(suggest.list).Rows {
		// default: a row value that is no object has no name and suggests nothing.
		object, _ := row.Value.(map[string]any)
		name, _ := specWord(object["name"]) // silent: a name of no text is the empty text, as the page reads it.
		if strings.HasPrefix(strings.ToLower(name), prefix) {
			rows = append(rows, row)
			keys = append(keys, row.Key)
		}
	}
	joined := strings.Join(keys, "\x00")
	state := s.suggests[key]
	if state == nil || state.keys != joined {
		state = &specSuggestState{keys: joined}
		if len(keys) > 0 {
			state.mark = keys[0]
		}
		s.suggests[key] = state
	}
	if state.closed || len(rows) == 0 {
		return SpecSuggestion{}
	}
	if !slices.Contains(keys, state.mark) {
		state.mark = keys[0]
	}
	shown := SpecSuggestion{Mark: state.mark}
	for i, row := range rows {
		var nodes []SpecDrawn
		if suggest.item != nil {
			count := 0
			nodes = s.resolve(*suggest.item, row.Value, row.Key, suggest.path+"/"+strconv.Itoa(i), suggest.at, &count)
		}
		shown.Rows = append(shown.Rows, SpecSuggestRow{Key: row.Key, Nodes: nodes})
	}
	return shown
}

// SuggestKey handles the key key of the open suggestion list of the text widget expose in the row item at caret: the arrows move the mark
// and wrap, Escape closes the list until its choices change, and Enter or Tab run its command with {name, text: draft, caret} and close
// it. It returns the command, and false for a key that runs none.
func (s *SpecSurface) SuggestKey(expose, item, key string, caret int) (SpecCall, bool) {
	shown := s.Suggestions(expose, item, caret)
	if len(shown.Rows) == 0 {
		return SpecCall{}, false
	}
	state := s.suggests[draftKey(expose, item)]
	at := slices.IndexFunc(shown.Rows, func(row SpecSuggestRow) bool { return row.Key == shown.Mark })
	switch key {
	case "ArrowDown", "ArrowUp":
		step := 1
		if key == "ArrowUp" {
			step = len(shown.Rows) - 1
		}
		state.mark = shown.Rows[(at+step)%len(shown.Rows)].Key
		return SpecCall{}, false
	case "Escape":
		state.closed = true
		return SpecCall{}, false
	case "Enter", "Tab":
	default:
		return SpecCall{}, false
	}
	state.closed = true
	drawn := s.drawnOf(expose, item)
	name := ""
	for _, row := range s.held(drawn.suggest.list).Rows {
		if row.Key == shown.Rows[at].Key {
			// default: a row value that is no object has no name, the empty text.
			object, _ := row.Value.(map[string]any)
			// A name of no text is the empty text, as the page reads it.
			if word, ok := specWord(object["name"]); ok {
				name = word
			}
		}
	}
	params := map[string]any{"name": name, "text": s.Draft(expose, item), "caret": caret}
	return SpecCall{Command: drawn.suggest.command, Params: params, Revision: s.state.Revision}, true
}

// SuggestPick returns the command of a press of the row key of the open suggestion list of the text widget expose in the row item at
// caret, as Enter on it.
func (s *SpecSurface) SuggestPick(expose, item, key string, caret int) (SpecCall, bool) {
	if !s.SuggestMark(expose, item, key, caret) && s.Suggestions(expose, item, caret).Mark != key {
		return SpecCall{}, false
	}
	return s.SuggestKey(expose, item, "Enter", caret)
}

// SuggestMark marks the row key of the open suggestion list of the text widget expose in the row item at caret, and tells whether the
// mark moved.
func (s *SpecSurface) SuggestMark(expose, item, key string, caret int) bool {
	shown := s.Suggestions(expose, item, caret)
	if shown.Mark == key || !slices.ContainsFunc(shown.Rows, func(row SpecSuggestRow) bool { return row.Key == key }) {
		return false
	}
	s.suggests[draftKey(expose, item)].mark = key
	return true
}

// Suggested applies the answer {text, caret} of the command of a suggestion: the text becomes the draft of the text widget expose in the
// row item, and the caret, in code points, is returned for the host to place; false for an answer of no text, which changes nothing.
func (s *SpecSurface) Suggested(expose, item string, answer any) (int, bool) {
	// default: an answer that is no object has no text and changes nothing.
	object, _ := answer.(map[string]any)
	text, ok := object["text"].(string)
	if !ok {
		return 0, false
	}
	s.SetDraft(expose, item, text)
	length := utf8.RuneCountInString(text)
	caret, ok := object["caret"].(float64)
	if !ok || caret != float64(int(caret)) {
		return length, true
	}
	return min(max(int(caret), 0), length), true
}

// Committed clears the draft of the text widget expose in the row item after its commit by Enter ran; a widget of a prop now follows its prop
// instead.
func (s *SpecSurface) Committed(expose, item string) {
	if s.fieldOf(expose, item).base == nil {
		s.SetDraft(expose, item, "")
	}
}

// Typed reports whether a person changed the text of the text widget expose in the row item since it took or sent one.
func (s *SpecSurface) Typed(expose, item string) bool {
	field := s.fieldOf(expose, item)
	return field.text != field.clean
}

// EventDrafts names the fields whose drafts the event event of the element expose in the row item reads.
func (s *SpecSurface) EventDrafts(expose, item, event string) []string {
	drawn := s.drawnOf(expose, item)
	if drawn == nil {
		return nil
	}
	return slices.Sorted(maps.Values(drawn.drafts[event]))
}

// drawnOf returns the drawn node of the element expose in the row item.
func (s *SpecSurface) drawnOf(expose, item string) *SpecDrawn {
	var find func(nodes []SpecDrawn) *SpecDrawn
	find = func(nodes []SpecDrawn) *SpecDrawn {
		for i := range nodes {
			if nodes[i].Expose == expose && nodes[i].Item == item {
				return &nodes[i]
			}
			if found := find(nodes[i].Children); found != nil {
				return found
			}
		}
		return nil
	}
	return find(s.Tree())
}

// Commit returns the command that the text widget expose in the row item commits on trigger, enter, blur or input: none while the
// surface is inert, for an Enter during a composition, for a trigger that its commit does not name, or for the blur of a widget that
// shows its prop as it is. The draft stays.
func (s *SpecSurface) Commit(expose, item, trigger string, composing bool) (SpecCall, bool) {
	drawn := s.drawnOf(expose, item)
	if s.state.Inert && drawn != nil && drawn.commit != nil {
		s.inert()
	}
	if s.state.Inert || drawn == nil || drawn.commit == nil || composing && trigger == "enter" || !slices.Contains(drawn.commit.On, trigger) {
		return SpecCall{}, false
	}
	field := s.fieldOf(expose, item)
	if trigger == "blur" && field.base != nil && field.text == field.clean {
		return SpecCall{}, false
	}
	field.clean = field.text
	params := make(map[string]any, len(drawn.commit.Params)+1)
	for name, value := range drawn.commit.Params {
		params[name] = value
	}
	params[drawn.commit.ValueName] = s.Draft(expose, item)
	return SpecCall{Command: drawn.commit.Command, Params: params, Revision: s.state.Revision}, true
}

// Press returns the command that the event event of the element expose in the row item runs: none while the surface is inert. The params
// of the form {draft} read the typed text of their field now.
func (s *SpecSurface) Press(expose, item, event string) (SpecCall, bool) {
	drawn := s.drawnOf(expose, item)
	if s.state.Inert && drawn != nil {
		if _, ok := drawn.Events[event]; ok {
			s.inert()
		}
	}
	if s.state.Inert || drawn == nil {
		return SpecCall{}, false
	}
	call, ok := drawn.Events[event]
	if fields := drawn.drafts[event]; len(fields) > 0 {
		params := maps.Clone(call.Params)
		for param, field := range fields {
			if text := s.Draft(field, item); text != "" {
				params[param] = text
			}
		}
		call.Params = params
	}
	return call, ok
}

// ServiceEnded makes the tree inert, drawn as it is, and returns the place and the text of the error display.
func (s *SpecSurface) ServiceEnded() (string, string) {
	s.state.Inert, s.dirty = true, true
	return "ui " + s.plugin, "the service of " + s.plugin + " ended; its screens wait for it to start again"
}

// ownsElement reports whether name is based on an expose in this spec, including an undeclared part name.
func (s *SpecSurface) ownsElement(name string) bool {
	var walk func(node *specNode) bool
	walk = func(node *specNode) bool {
		if node == nil {
			return false
		}
		if node.Expose != "" {
			for i := 0; i < len(name); i++ {
				if name[i] != '.' || name[:i] != node.Expose {
					continue
				}
				suffix := name[i+1:]
				for _, part := range generatedSpecParts[node.Kind] {
					if suffix == part {
						return true
					}
				}
				if suffix == "suggest" && node.Suggest != nil {
					return true
				}
			}
		}
		for i := range node.Children {
			if walk(&node.Children[i]) {
				return true
			}
		}
		for _, chosen := range node.Cases {
			if walk(&chosen) {
				return true
			}
		}
		return walk(node.Item) || walk(node.Default)
	}
	return walk(&s.spec)
}

// Elements are the element names that the spec declares, sorted, which core registers for the surface.
func (s *SpecSurface) Elements() []string {
	names := map[string]bool{}
	var walk func(node *specNode)
	walk = func(node *specNode) {
		if node == nil {
			return
		}
		if node.Expose != "" {
			names[node.Expose] = true
			for _, suffix := range generatedSpecParts[node.Kind] {
				if suffix == "suggest" && node.Suggest == nil {
					continue
				}
				names[node.Expose+"."+suffix] = true
			}
		}
		for i := range node.Children {
			walk(&node.Children[i])
		}
		for _, chosen := range node.Cases {
			walk(&chosen)
		}
		walk(node.Item)
		walk(node.Default)
	}
	walk(&s.spec)
	sorted := make([]string, 0, len(names))
	for name := range names {
		sorted = append(sorted, name)
	}
	sort.Strings(sorted)
	return sorted
}

// SpecPluginLoad is the entry of a plugin in the status core.ui.load (docs/spec/plugin-ui.md#load): the load of each service process
// with the surfaces that it serves, the number of its mounted surfaces, the messages received and applied in the last second, the
// refusals since start by reason, the nodes drawn, the bytes of its surface states, and the times of the last 256 applies and layouts.
type SpecPluginLoad struct {
	Plugin           string            `json:"plugin"`
	Processes        []SpecProcessLoad `json:"processes"`
	Surfaces         int               `json:"surfaces"`
	UpdatesPerSecond int               `json:"updatesPerSecond"`
	AppliedPerSecond int               `json:"appliedPerSecond"`
	Refused          map[string]int    `json:"refused"`
	Nodes            int               `json:"nodes"`
	StateBytes       int               `json:"stateBytes"`
	ApplyMs          SpecTimes         `json:"applyMs"`
	LayoutMs         SpecLayoutTimes   `json:"layoutMs"`
}

// SpecProcessLoad is the load of one service process of a plugin: the surfaces that it serves, sorted, and their messages received
// and applied in the last second.
type SpecProcessLoad struct {
	Surfaces         []string `json:"surfaces"`
	UpdatesPerSecond int      `json:"updatesPerSecond"`
	AppliedPerSecond int      `json:"appliedPerSecond"`
}

// SpecTimes are the nearest-rank p50 and p95 and the max of samples in milliseconds; SpecLayoutTimes has no max.
type SpecTimes struct {
	P50 float64 `json:"p50"`
	P95 float64 `json:"p95"`
	Max float64 `json:"max"`
}

type SpecLayoutTimes struct {
	P50 float64 `json:"p50"`
	P95 float64 `json:"p95"`
}

// specSample is one apply or layout: its start and its duration, in milliseconds.
type specSample struct{ at, ms float64 }

// specOrigin is the origin of specMonotonic, the default clock of a surface in milliseconds.
var specOrigin = time.Now()

func specMonotonic() float64 { return float64(time.Since(specOrigin).Microseconds()) / 1000 }

// specLastSecond keeps the times of times within the second before now.
func specLastSecond(times []float64, now float64) []float64 {
	return slices.DeleteFunc(times, func(at float64) bool { return at <= now-1000 })
}

// specLast256 keeps the last 256 samples.
func specLast256(samples []specSample) []specSample {
	if len(samples) > 256 {
		return slices.Clone(samples[len(samples)-256:])
	}
	return samples
}

// specCountSince counts the times of times after now less a second.
func specCountSince(times []float64, now float64) int {
	count := 0
	for _, at := range times {
		if at > now-1000 {
			count++
		}
	}
	return count
}

// timeLayout records a build that started at started.
func (s *SpecSurface) timeLayout(started float64) {
	s.layouts = specLast256(append(s.layouts, specSample{at: started, ms: s.clock() - started}))
}

// specTimesOf returns the times of the last 256 of samples in their order: the nearest-rank p50 and p95 and the max; zero without one.
func specTimesOf(samples []float64) SpecTimes {
	if len(samples) > 256 {
		samples = samples[len(samples)-256:]
	}
	if len(samples) == 0 {
		return SpecTimes{}
	}
	sorted := slices.Clone(samples)
	slices.Sort(sorted)
	rank := func(p float64) float64 { return sorted[int(math.Ceil(p*float64(len(sorted))))-1] }
	return SpecTimes{P50: rank(0.5), P95: rank(0.95), Max: sorted[len(sorted)-1]}
}

// specMergedMs returns the durations of the samples of every list in the order of their starts.
func specMergedMs(lists ...[]specSample) []float64 {
	var all []specSample
	for _, list := range lists {
		all = append(all, list...)
	}
	slices.SortStableFunc(all, func(a, b specSample) int { return cmp.Compare(a.at, b.at) })
	ms := make([]float64, len(all))
	for i, sample := range all {
		ms[i] = sample.ms
	}
	return ms
}

// SpecLoadOf returns the load of the plugins of surfaces at now, ordered by plugin, with the processes of each plugin by processOf,
// ordered by their key.
func SpecLoadOf(surfaces []*SpecSurface, processOf func(*SpecSurface) string, now float64) []SpecPluginLoad {
	type gathered struct {
		load             SpecPluginLoad
		processes        map[string]*SpecProcessLoad
		applies, layouts [][]specSample
	}
	byPlugin := map[string]*gathered{}
	for _, surface := range surfaces {
		entry, ok := byPlugin[surface.plugin]
		if !ok {
			entry = &gathered{load: SpecPluginLoad{Plugin: surface.plugin, Refused: map[string]int{}}, processes: map[string]*SpecProcessLoad{}}
			byPlugin[surface.plugin] = entry
		}
		updates, applied := specCountSince(surface.received, now), specCountSince(surface.appliedAt, now)
		load := &entry.load
		load.Surfaces++
		load.UpdatesPerSecond += updates
		load.AppliedPerSecond += applied
		load.Nodes += surface.nodes
		load.StateBytes += sok.UISurfaceBytes(surface.state)
		for reason, count := range surface.refused {
			load.Refused[reason] += count
		}
		key := processOf(surface)
		process, ok := entry.processes[key]
		if !ok {
			process = &SpecProcessLoad{Surfaces: []string{}}
			entry.processes[key] = process
		}
		process.Surfaces = append(process.Surfaces, surface.surface)
		process.UpdatesPerSecond += updates
		process.AppliedPerSecond += applied
		entry.applies = append(entry.applies, surface.applies)
		entry.layouts = append(entry.layouts, surface.layouts)
	}
	loads := make([]SpecPluginLoad, 0, len(byPlugin))
	for _, entry := range byPlugin {
		keys := slices.Sorted(maps.Keys(entry.processes))
		entry.load.Processes = make([]SpecProcessLoad, len(keys))
		for i, key := range keys {
			process := *entry.processes[key]
			slices.Sort(process.Surfaces)
			entry.load.Processes[i] = process
		}
		entry.load.ApplyMs = specTimesOf(specMergedMs(entry.applies...))
		layout := specTimesOf(specMergedMs(entry.layouts...))
		entry.load.LayoutMs = SpecLayoutTimes{P50: layout.P50, P95: layout.P95}
		loads = append(loads, entry.load)
	}
	slices.SortFunc(loads, func(a, b SpecPluginLoad) int { return strings.Compare(a.Plugin, b.Plugin) })
	return loads
}

// SpecElements holds the element names of each mounted spec surface; an agent sees one group of elements per surface.
type SpecElements struct {
	bySurface map[string][]string
}

// Register registers names for surface when it mounts.
func (e *SpecElements) Register(surface string, names []string) {
	if e.bySurface == nil {
		e.bySurface = map[string][]string{}
	}
	e.bySurface[surface] = slices.Clone(names)
}

// Unregister removes the names of surface when it unmounts.
func (e *SpecElements) Unregister(surface string) { delete(e.bySurface, surface) }

// Declares reports whether a mounted spec surface registered name.
func (e *SpecElements) Declares(name string) bool {
	for _, names := range e.bySurface {
		if slices.Contains(names, name) {
			return true
		}
	}
	return false
}

// Groups returns the element names of each surface.
func (e *SpecElements) Groups() map[string][]string {
	groups := make(map[string][]string, len(e.bySurface))
	for surface, names := range e.bySurface {
		groups[surface] = slices.Clone(names)
	}
	return groups
}

// SpecDrawer draws a resolved node with the generated component of its kind; children draws the children of the node.
type SpecDrawer func(s *Shell, c *ui.Context, node SpecDrawn, children func())

// SpecDispatcher draws each resolved node by its kind. The kinds come from its sources: the generated code of the app and, for a plugin
// installed at run time, the plan interpreter. A kind of no source is a gap, reported once, and draws nothing.
type SpecDispatcher struct {
	host   string
	report func(string)
	kinds  map[string]SpecDrawer
	gaps   map[string]bool
}

// NewSpecDispatcher returns the dispatcher of host with the kinds of sources; report receives the error of each gap.
func NewSpecDispatcher(host string, report func(string), sources ...map[string]SpecDrawer) *SpecDispatcher {
	kinds := map[string]SpecDrawer{}
	for _, source := range sources {
		for kind, draw := range source {
			kinds[kind] = draw
		}
	}
	return &SpecDispatcher{host: host, report: report, kinds: kinds, gaps: map[string]bool{}}
}

// drawerOf returns the drawer of kind, or records kind as a gap of surface.
func (d *SpecDispatcher) drawerOf(surface, kind string) (SpecDrawer, bool) {
	if draw, ok := d.kinds[kind]; ok {
		return draw, true
	}
	if !d.gaps[kind] {
		d.gaps[kind] = true
		if d.report != nil {
			d.report(fmt.Sprintf("ui %s: kind %s has no component in %s", surface, kind, d.host))
		}
	}
	return nil, false
}

// Gaps are the kinds that no source drew, sorted.
func (d *SpecDispatcher) Gaps() []string {
	gaps := make([]string, 0, len(d.gaps))
	for kind := range d.gaps {
		gaps = append(gaps, kind)
	}
	sort.Strings(gaps)
	return gaps
}

// Draw draws nodes of surface, each with the drawer of its kind and its children inside it.
func (d *SpecDispatcher) Draw(s *Shell, c *ui.Context, surface string, nodes []SpecDrawn) {
	for _, node := range nodes {
		draw, ok := d.drawerOf(surface, node.Kind)
		if !ok {
			continue
		}
		children := node.Children
		boxes := s.spec.boxesOf(surface)
		draw(s, c, node, func() {
			d.Draw(s, c, surface, children)
			// A windowed list scrolls in its scroll part, which holds the space of its content (specList).
			if node.List == nil && boxes != nil && s.spec.layoutKinds.scrolls[node.Kind] {
				s.specContent(c, boxes, node.Path)
			}
		})
		// The box of the drawn node is the outermost element that its drawer built, which the layout engine places (spec_place.go).
		boxes.record(node.Path, node.Kind, c.Last())
	}
}

// The readings of a resolved node for the generated drawers (spec_kinds.go): each reads one prop or one event of the node. A prop that
// is missing or of another shape reads as the zero of its type, as a param that the caller leaves out.

// specText is the text of the prop of n: a string, or the JSON text of a number or a boolean.
func specText(n SpecDrawn, prop string) string {
	// default: a missing text prop is the empty text, as the page reads it.
	text, _ := specWord(n.Props[prop])
	return text
}

// specName is the element name of the part prop of n: the name of n, a dot and prop; none when n has no name.
func specName(n SpecDrawn, prop string) string {
	if n.Expose == "" {
		return ""
	}
	return n.Expose + "." + prop
}

// specFlag is the boolean prop of n.
func specFlag(n SpecDrawn, prop string) bool {
	// default: a missing flag prop is false, as the page reads it.
	flag, _ := n.Props[prop].(bool)
	return flag
}

// specNumber is the number prop of n.
func specNumber(value any) (float64, bool) {
	switch value := value.(type) {
	case float64:
		return value, true
	case int:
		return float64(value), true
	case int64:
		return float64(value), true
	}
	return 0, false
}

// specChoices is the options prop of n: each option an object {value, text, icon, hint}, or a word that is its value and its text.
func specChoices(n SpecDrawn, prop string) []RadioChoice {
	// default: a missing options prop holds no choice, as the page reads it.
	options, _ := n.Props[prop].([]any)
	choices := make([]RadioChoice, 0, len(options))
	for _, option := range options {
		if object, ok := option.(map[string]any); ok {
			// default: an option without a value has the empty value.
			value, _ := specWord(object["value"])
			// A Select names the text of an option its label (docs/spec/spec-renderer.md#generic-kinds).
			shown, held := object["text"]
			if !held {
				shown = object["label"]
			}
			// default: an option without a text shows the empty text.
			text, _ := specWord(shown)
			// default: an option without an icon shows no icon.
			icon, _ := specWord(object["icon"])
			// default: an option without a hint shows no hint.
			hint, _ := specWord(object["hint"])
			// default: an option without a count shows the count 0.
			count, _ := object["count"].(float64)
			// default: an option without disabled is enabled.
			disabled, _ := object["disabled"].(bool)
			choices = append(choices, RadioChoice{Value: value, Text: text, Icon: icon, Hint: hint, Count: int(count), Disabled: disabled})
			continue
		}
		// default: an option word of no text is the empty value.
		word, _ := specWord(option)
		choices = append(choices, RadioChoice{Value: word, Text: word})
	}
	return choices
}

// specNow is the value prop of n, none when the prop is missing or null.
func specNow(n SpecDrawn, prop string) *string {
	value, ok := n.Props[prop]
	if !ok || value == nil {
		return nil
	}
	// default: a value of no text reads as the empty text.
	text, _ := specWord(value)
	return &text
}

// specFraction is the fraction prop of n, none when it is no number.
func specFraction(n SpecDrawn, prop string) *float64 {
	fraction, ok := specNumber(n.Props[prop])
	if !ok {
		return nil
	}
	return &fraction
}

// specCount is the whole number prop of n, 0 while the prop is missing or no whole number of 0 or more.
func specCount(n SpecDrawn, prop string) int {
	count, ok := specNumber(n.Props[prop])
	if !ok || count < 0 || count != float64(int(count)) {
		return 0
	}
	return int(count)
}

// specLength is the required length prop of n in pixels; the mount refuses a node without it, so the reader never stands a length in.
func specLength(n SpecDrawn, prop string) float32 {
	// default: the mount refuses a node without its required length.
	length, _ := specNumber(n.Props[prop])
	return float32(length)
}

// specLengthOr is the length prop of n in pixels. A missing length reads fallback, the default of the spec param (bw for the top line of a
// status bar).
func specLengthOr(n SpecDrawn, prop string, fallback float32) float32 {
	length, ok := specNumber(n.Props[prop])
	if !ok {
		return fallback
	}
	return float32(length)
}

// specTextOr is the text prop of n, or fallback, the default of its spec param, when the prop is missing or null.
func specTextOr(n SpecDrawn, prop, fallback string) string {
	if now := specNow(n, prop); now != nil {
		return *now
	}
	return fallback
}

// specDepth is the depth prop of n, a count of levels; a missing or negative one is 0.
func specDepth(n SpecDrawn, prop string) int {
	// default: a missing depth is level 0, as documented above.
	depth, _ := specNumber(n.Props[prop])
	return max(int(depth), 0)
}

// specInt is the whole number prop of n; a missing or negative one is 0, which a component reads as an absent optional number.
func specInt(n SpecDrawn, prop string) int {
	// default: a missing number is 0, an absent optional number.
	number, _ := specNumber(n.Props[prop])
	return max(int(number), 0)
}

// specHighlight is the focus reading of a part for n: the flag prop of n, since a spec surface moves no keyboard highlight of its own.
func specHighlight(n SpecDrawn, prop string) func(ui.Element) bool {
	highlighted := specFlag(n, prop)
	return func(ui.Element) bool { return highlighted }
}

// specAxis is the axis 0 (width) or 1 (height) of the size prop of n, an array [width, height].
func specAxis(n SpecDrawn, prop string, axis int) float32 {
	// default: a missing size has no axis and reads 0 below.
	size, _ := n.Props[prop].([]any)
	if axis >= len(size) {
		return 0
	}
	// fill is the room that the holder leaves on the axis (sizeFill), and an axis that is no number is the content, 0.
	if fill, ok := size[axis].(string); ok && fill == "fill" {
		return sizeFill
	}
	length, _ := specNumber(size[axis]) // default: a nonnumeric axis is content-sized and contributes zero.
	return float32(length)
}

// specColor is the color of the theme token that the required color prop of n names. The mount refuses a literal that names no token and
// the apply a token of the state that names none, so the reader never stands a color in.
func specColor(s *Shell, n SpecDrawn, prop string) PaletteColor {
	return specPaletteColors(s.palette)[specText(n, prop)]
}

// specColorOr is the color of the theme token that the color prop of n names; a missing color prop names fallback, the default token of
// its spec param.
func specColorOr(s *Shell, n SpecDrawn, prop, fallback string) PaletteColor {
	return specPaletteColors(s.palette)[specTextOr(n, prop, fallback)]
}

// specCommand is the command of the event of n; none while n is inert, so an inert element runs nothing.
func specCommand(n SpecDrawn, event string) string {
	if n.Inert {
		return ""
	}
	return n.Events[event].Command
}

// specParams is the params of the event of n.
func specParams(n SpecDrawn, event string) any {
	return n.Events[event].Params
}

// specSelect gives the params of the select event of n with the chosen value under value, as a commit gives its draft.
func specSelect(n SpecDrawn) func(value string) map[string]any {
	return func(value string) map[string]any {
		params := maps.Clone(n.Events["select"].Params)
		if params == nil {
			params = map[string]any{}
		}
		// default: a node of no select event names its value value.
		params[cmp.Or(n.valueName, "value")] = value
		return params
	}
}

// specElapsed is the label of the time ms since a start: 5s, 1m 5s, 1h 2m (docs/spec/spec-renderer.md#generic-kinds).
func specElapsed(ms int64) string {
	seconds := max(0, ms/1000)
	if seconds < 60 {
		return fmt.Sprintf("%ds", seconds)
	}
	if seconds < 3600 {
		return fmt.Sprintf("%dm %ds", seconds/60, seconds%60)
	}
	return fmt.Sprintf("%dh %dm", seconds/3600, seconds/60%60)
}

// specLocalOffset is the offset of the local time of the system at the clock ms, in minutes east of UTC.
func specLocalOffset(ms int64) int64 {
	_, seconds := time.UnixMilli(ms).Zone()
	return int64(seconds / 60)
}

// specMonths are the English names of the months of a date label.
var specMonths = [12]string{"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"}

// specTimeLabel is the label of a clock time at, in the local time of offset, against the clock now (C199 of the room): HH:mm on the day
// of now, the date before it on another day of its year (Dec 7 23:59, month 12 day 7 23:59) and with the year on another year (Jan 2, 2025
// 08:00, year 2025 month 1 day 2 08:00), in Korean for a lang of ko; and next, the clock of the next change of the label, 0 for none.
func specTimeLabel(at, now int64, lang string, offset func(int64) int64) (string, int64) {
	const day = int64(86400000)
	local := time.UnixMilli(at + offset(at)*60000).UTC()
	today := time.UnixMilli(now + offset(now)*60000).UTC()
	clock := fmt.Sprintf("%02d:%02d", local.Hour(), local.Minute())
	korean := strings.HasPrefix(lang, "ko")
	if local.Year() == today.Year() && local.YearDay() == today.YearDay() {
		// The label changes at the next local midnight, where the day of now ends.
		shifted := now + offset(now)*60000
		return clock, (shifted/day)*day + day - offset(now)*60000
	}
	month, date := int(local.Month()), local.Day()
	if local.Year() == today.Year() {
		newYear := time.Date(local.Year()+1, time.January, 1, 0, 0, 0, 0, time.UTC).UnixMilli()
		next := newYear - offset(newYear)*60000
		if korean {
			return fmt.Sprintf("%d월 %d일 %s", month, date, clock), next
		}
		return fmt.Sprintf("%s %d %s", specMonths[month-1], date, clock), next
	}
	if korean {
		return fmt.Sprintf("%d년 %d월 %d일 %s", local.Year(), month, date, clock), 0
	}
	return fmt.Sprintf("%s %d, %d %s", specMonths[month-1], date, local.Year(), clock), 0
}

// specElapsedLabel is the text of the ElapsedText node n at the frame clock now, in milliseconds, in the local time of the system
// (specElapsedLabelAt).
func specElapsedLabel(n SpecDrawn, now int64) (text string, next int64) {
	return specElapsedLabelAt(n, now, specLocalOffset)
}

// specElapsedLabelAt is the text of the ElapsedText node n at the frame clock now, in milliseconds: its prefix and the label of the time
// since its start, and next, the clock of the next change of the label, at which the host draws its next frame; next is 0 for a node of no
// start, which draws only its prefix. A node of the form time draws the time since its start for an hour and then the clock time of its
// start (specTimeLabel) in the local time of offset (docs/spec/spec-renderer.md#generic-kinds).
func specElapsedLabelAt(n SpecDrawn, now int64, offset func(int64) int64) (text string, next int64) {
	prefix := specText(n, "prefix")
	var start int64
	switch value := n.Props["start"].(type) {
	case float64:
		start = int64(value)
	case int:
		start = int64(value)
	case int64:
		start = value
	case json.Number:
		parsed, err := value.Int64()
		if err != nil {
			return prefix, 0
		}
		start = parsed
	default:
		return prefix, 0
	}
	if specText(n, "form") == "time" && now-start >= 3600000 {
		label, next := specTimeLabel(start, now, specText(n, "lang"), offset)
		return prefix + label, next
	}
	seconds := max(0, (now-start)/1000)
	step := int64(1000)
	if seconds >= 3600 {
		step = 60000
	}
	return prefix + specElapsed(now-start), start + (seconds*1000/step+1)*step
}

// SpecListMeasure is the scroll of a drawn list: From and Count are the first drawn row and the number of drawn rows, Length the length
// of the list, Top the scroll offset, Viewport the visible height and Content the scrolled height, which holds the space Before and
// After the drawn rows (docs/spec/spec-renderer.md#windowed-lists).
type SpecListMeasure struct {
	From     int     `json:"from"`
	Count    int     `json:"count"`
	Length   int     `json:"length"`
	Top      float32 `json:"top"`
	Viewport float32 `json:"viewport"`
	Content  float32 `json:"content"`
	Before   float32 `json:"before"`
	After    float32 `json:"after"`
}

// SpecListView is the view of a drawn list that its scroll measures: the height of a row, 0 while none is known, the first visible row,
// the number of visible rows, whether the view is at the end, and the space of the rows before and after the drawn rows.
type SpecListView struct {
	Row     float32 `json:"row"`
	First   int     `json:"first"`
	Visible int     `json:"visible"`
	AtEnd   bool    `json:"atEnd"`
	Before  float32 `json:"before"`
	After   float32 `json:"after"`
}

// specListMeasure is the view of a drawn list from its scroll m: the height of a row is the drawn height over the drawn rows; with it,
// the first visible row is the row at the offset and the visible rows those that fill the viewport, else the drawn rows. The list is at
// its end when the viewport reaches the end of the content.
func specListMeasure(m SpecListMeasure) SpecListView {
	drawn := m.Content - m.Before - m.After
	var row float32
	if m.Count > 0 && drawn > 0 {
		row = drawn / float32(m.Count)
	}
	first, visible := m.From, m.Count
	if row > 0 {
		first = min(max(int(math.Floor(float64(m.Top/row))), 0), max(m.Length-1, 0))
		visible = min(max(int(math.Ceil(float64(m.Viewport/row))), 1), m.Length-first)
	}
	return SpecListView{Row: row, First: first, Visible: visible, AtEnd: m.Top+m.Viewport >= m.Content-0.5,
		Before: float32(m.From) * row, After: float32(max(m.Length-m.From-m.Count, 0)) * row}
}

// SpecListHeights is a drawn list of rows of their own heights: Heights holds the measured height of each row of the list, 0 for a row
// not measured yet, From and Count are the drawn rows, Top the scroll offset and Viewport the visible height
// (docs/spec/spec-renderer.md#windowed-lists).
type SpecListHeights struct {
	Heights  []float32 `json:"heights"`
	From     int       `json:"from"`
	Count    int       `json:"count"`
	Top      float32   `json:"top"`
	Viewport float32   `json:"viewport"`
}

// SpecListPlaced is the places of the rows of a SpecListHeights: the estimate of an unmeasured row, the sum of all heights, the heights
// of the rows before and after the drawn rows, the first visible row, the number of visible rows, whether the view is at the end, and
// the offset that shows the end row whole.
type SpecListPlaced struct {
	Estimate float32 `json:"estimate"`
	Content  float32 `json:"content"`
	Before   float32 `json:"before"`
	After    float32 `json:"after"`
	First    int     `json:"first"`
	Visible  int     `json:"visible"`
	AtEnd    bool    `json:"atEnd"`
	EndTop   float32 `json:"endTop"`
}

// specListRows places the rows of h: an unmeasured row takes the mean of the measured rows, 0 while none is measured; first is the row at
// the offset and visible the rows that start inside the viewport, the drawn rows while no row is measured.
func specListRows(h SpecListHeights) SpecListPlaced {
	var sum float32
	measured := 0
	for _, height := range h.Heights {
		if height > 0 {
			sum += height
			measured++
		}
	}
	var p SpecListPlaced
	if measured > 0 {
		p.Estimate = sum / float32(measured)
	}
	for index, height := range h.Heights {
		if height <= 0 {
			height = p.Estimate
		}
		if index < h.From {
			p.Before += height
		} else if index >= h.From+h.Count {
			p.After += height
		}
		if p.Content <= h.Top {
			p.First = index
		}
		if p.Content < h.Top+h.Viewport && p.Content+height > h.Top {
			p.Visible++
		}
		p.Content += height
	}
	if p.Estimate == 0 {
		p.First, p.Visible = h.From, h.Count
	}
	p.AtEnd = h.Top+h.Viewport >= p.Content-0.5
	p.EndTop = max(p.Content-h.Viewport, 0)
	return p
}

// specStickEnd tells whether the drawn list n keeps its view at its end: a list of stick end whose view was at its end.
func specStickEnd(n SpecDrawn, atEnd bool) bool {
	return n.List != nil && n.List.Stick == "end" && atEnd
}
