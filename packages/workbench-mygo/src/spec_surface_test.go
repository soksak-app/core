package workbench

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
)

// The shadow tree of a spec surface (docs/spec/spec-renderer.md): resolving the spec against the surface state, one apply per frame,
// the node cap and the load, the windowed lists, the local drafts, the elements of a surface, the dispatcher and the inert tree after
// the service ends. The messages are applied by the reader of the protocol (docs/spec/plugin-ui.md); readerStandIn below applies the
// two messages that these cases send, as that reader does, until the surface takes the reader of the Go sok.

// specRoom is a surface spec of a conversation: a status text bound to the state, one bound by when, a list of entries whose rows are
// drawn by the case of their speaker, and a composer that commits on Enter.
const specRoom = `{"kind": "Column", "children": [
  {"kind": "statusText", "expose": "room.title", "props": {"text": {"format": "{name} 보기"}, "name": "/name"}},
  {"kind": "statusText", "when": {"not": {"empty": "/notice"}}, "props": {"text": "/notice"}},
  {"kind": "List", "id": "lines",
    "item": {"kind": "Switch", "on": "item:/speaker",
      "cases": {"owner": {"kind": "roomBubble", "props": {"owner": true, "text": "item:/text"}}},
      "default": {"kind": "roomBubble", "expose": "room.bubble", "props": {"who": "item:/speaker", "text": "item:/text"},
        "press": {"command": "room.open", "params": {"entry": "item:/id"}}}}},
  {"kind": "TextArea", "expose": "room.composer",
    "commit": {"command": "room.send", "valueName": "text", "on": ["enter"], "params": {"room": "/room"}}}
]}`

// readerStandIn applies ui.state and ui.rows.reply by the revision rules of the protocol, and refuses a state whose notice is
// "too-big" for the cap stateBytes.
func readerStandIn(state SpecState, call string, params json.RawMessage) (SpecState, SpecReply, error) {
	var message struct {
		Revision int64                 `json:"revision"`
		State    map[string]any        `json:"state"`
		Lists    map[string]SpecWindow `json:"lists"`
		List     string                `json:"list"`
		From     int                   `json:"from"`
		Rows     []SpecRow             `json:"rows"`
	}
	if err := json.Unmarshal(params, &message); err != nil {
		return state, SpecReply{}, &SpecRefusal{Reason: "shape", Text: err.Error()}
	}
	switch call {
	case "ui.state":
		if message.Revision <= state.Revision {
			return state, SpecReply{Outcome: "unchanged", Current: state.Revision}, nil
		}
		if message.State["notice"] == "too-big" {
			return state, SpecReply{}, &SpecRefusal{Reason: "stateBytes", Text: "ui tab-1: state of 9 bytes exceeds 8"}
		}
		return SpecState{Revision: message.Revision, State: message.State, Lists: message.Lists}, SpecReply{Outcome: "applied", Current: message.Revision}, nil
	case "ui.rows.reply":
		if message.Revision < state.Revision {
			return state, SpecReply{Outcome: "stale", Current: state.Revision}, nil
		}
		lists := map[string]SpecWindow{}
		for name, window := range state.Lists {
			lists[name] = window
		}
		lists[message.List] = SpecWindow{Length: state.Lists[message.List].Length, From: message.From, Rows: message.Rows}
		state.Lists = lists
		return state, SpecReply{Outcome: "applied", Current: state.Revision}, nil
	}
	return state, SpecReply{}, &SpecRefusal{Reason: "shape", Text: "no call " + call}
}

func newSpecRoom(t *testing.T) *SpecSurface {
	t.Helper()
	surface, err := NewSpecSurface("clubhouse", "tab-1", json.RawMessage(specRoom), readerStandIn)
	if err != nil {
		t.Fatal(err)
	}
	return surface
}

func entryRow(id, speaker, text string) SpecRow {
	return SpecRow{Key: id, Value: map[string]any{"id": id, "speaker": speaker, "text": text}}
}

// roomState is the params of ui.state at revision with the first window of the list lines, length long.
func roomState(revision int64, notice string, length int, rows ...SpecRow) json.RawMessage {
	if rows == nil {
		rows = []SpecRow{}
	}
	encoded, _ := json.Marshal(map[string]any{
		"surface": "tab-1", "revision": revision,
		"state": map[string]any{"name": "방", "room": "r1", "notice": notice},
		"lists": map[string]SpecWindow{"lines": {Length: length, From: 0, Rows: rows}},
	})
	return encoded
}

// offer offers params of call to surface and records its answer in answers.
func offer(surface *SpecSurface, call string, params json.RawMessage, answers *[]string) {
	surface.Offer(call, params, func(reply SpecReply, err error) {
		if err != nil {
			*answers = append(*answers, err.Error())
			return
		}
		*answers = append(*answers, reply.Outcome)
	})
}

// findDrawn returns the first drawn node of kind in tree, depth first.
func findDrawn(tree []SpecDrawn, kind string) *SpecDrawn {
	for i := range tree {
		if tree[i].Kind == kind {
			return &tree[i]
		}
		if found := findDrawn(tree[i].Children, kind); found != nil {
			return found
		}
	}
	return nil
}

func TestSpecSurfaceResolvesSlotsWhenSwitchAndFormat(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 2, entryRow("a", "owner", "hi"), entryRow("b", "kim", "yo")), &answers)
	if frame := surface.Frame(); !frame.Applied || !reflect.DeepEqual(answers, []string{"applied"}) {
		t.Fatalf("frame %+v answers %v", frame, answers)
	}
	tree := surface.Tree()
	title := findDrawn(tree, "statusText")
	if title == nil || title.Props["text"] != "방 보기" || title.Expose != "room.title" {
		t.Fatalf("title %+v, want the format resolved to 방 보기", title)
	}
	if column := findDrawn(tree, "Column"); len(column.Children) != 3 {
		t.Fatalf("column children %d, want 3: when drops the empty notice", len(column.Children))
	}
	list := findDrawn(tree, "List")
	if len(list.Children) != 2 || list.Props["length"] != 2 || list.Props["from"] != 0 {
		t.Fatalf("list %+v", list)
	}
	owner, other := list.Children[0], list.Children[1]
	if owner.Kind != "roomBubble" || owner.Props["owner"] != true || owner.Props["text"] != "hi" || owner.Item != "a" {
		t.Fatalf("owner row %+v", owner)
	}
	if other.Props["who"] != "kim" || other.Item != "b" || other.Events["press"].Params["entry"] != "b" {
		t.Fatalf("other row %+v, want the default case with its params read from the row", other)
	}
}

func TestSpecSurfaceAppliesOncePerFrameInArrivalOrder(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "one", 0), &answers)
	offer(surface, "ui.state", roomState(3, "three", 0), &answers)
	offer(surface, "ui.state", roomState(2, "two", 0), &answers)
	if len(answers) != 0 {
		t.Fatalf("answered %v before the frame", answers)
	}
	frame := surface.Frame()
	if !frame.Applied || !reflect.DeepEqual(answers, []string{"applied", "applied", "unchanged"}) {
		t.Fatalf("frame %+v answers %v", frame, answers)
	}
	if notice := findDrawn(surface.Tree(), "Column").Children[1].Props["text"]; notice != "three" || surface.Revision() != 3 {
		t.Fatalf("notice %v at %d, want three at 3", notice, surface.Revision())
	}
	if surface.builds != 1 {
		t.Fatalf("built the tree %d times in one frame", surface.builds)
	}
	load := SpecLoadOf([]*SpecSurface{surface})
	if len(load) != 1 || load[0].Plugin != "clubhouse" || load[0].Surfaces != 1 || load[0].Updates != 3 || load[0].Applied != 2 {
		t.Fatalf("load %+v, want 3 updates and 2 applied", load)
	}
	if frame := surface.Frame(); frame.Applied || surface.builds != 1 {
		t.Fatalf("an idle frame applied: %+v", frame)
	}
}

func TestSpecSurfaceCountsRefusalsAndKeepsTheLastTree(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "kept", 0), &answers)
	surface.Frame()
	offer(surface, "ui.state", roomState(2, "too-big", 0), &answers)
	frame := surface.Frame()
	if frame.Applied || !reflect.DeepEqual(frame.Refused, []string{"ui tab-1: state of 9 bytes exceeds 8"}) {
		t.Fatalf("frame %+v", frame)
	}
	if notice := findDrawn(surface.Tree(), "Column").Children[1].Props["text"]; notice != "kept" {
		t.Fatalf("notice %v, want the last tree", notice)
	}
	if refused := SpecLoadOf([]*SpecSurface{surface})[0].Refused; !reflect.DeepEqual(refused, map[string]int{"stateBytes": 1}) {
		t.Fatalf("refused %v", refused)
	}
}

func TestSpecSurfaceRefusesMoreNodesThanTheCap(t *testing.T) {
	children := strings.TrimSuffix(strings.Repeat(`{"kind": "statusText"},`, 10), ",")
	surface, err := NewSpecSurface("p", "s", json.RawMessage(`{"kind": "List", "id": "l", "item": {"kind": "Row", "children": [`+children+`]}}`), readerStandIn)
	if err != nil {
		t.Fatal(err)
	}
	rows := make([]SpecRow, specCapWindowRows)
	for i := range rows {
		rows[i] = SpecRow{Key: string(rune('a'+i%26)) + strings.Repeat("x", i/26), Value: map[string]any{}}
	}
	params, _ := json.Marshal(map[string]any{"surface": "s", "revision": 1, "state": map[string]any{},
		"lists": map[string]SpecWindow{"l": {Length: len(rows), Rows: rows}}})
	var answers []string
	offer(surface, "ui.state", params, &answers)
	frame := surface.Frame()
	want := "ui s: 5633 nodes exceed the cap 5000"
	if frame.Applied || !reflect.DeepEqual(frame.Refused, []string{want}) || !reflect.DeepEqual(answers, []string{want}) || surface.Revision() != 0 {
		t.Fatalf("frame %+v answers %v revision %d", frame, answers, surface.Revision())
	}
	if refused := SpecLoadOf([]*SpecSurface{surface})[0].Refused; refused["nodes"] != 1 {
		t.Fatalf("refused %v", refused)
	}
}

func TestSpecSurfaceWindowsAListAndAsksForTheWindow(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 100, entryRow("0", "kim", "r0"), entryRow("1", "kim", "r1")), &answers)
	surface.Frame()
	surface.View("lines", 40, 10)
	frame := surface.Frame()
	want := []SpecRowsRequest{{Surface: "tab-1", List: "lines", From: 30, Count: 30, Revision: 1}}
	if !reflect.DeepEqual(frame.Rows, want) {
		t.Fatalf("rows asked %+v, want %+v", frame.Rows, want)
	}
	list := findDrawn(surface.Tree(), "List")
	if len(list.Children) != 30 || !list.Children[0].Empty || list.Props["from"] != 30 || list.Props["length"] != 100 {
		t.Fatalf("list %+v, want 30 empty rows from 30 of 100", list.Props)
	}
	if again := surface.Frame(); len(again.Rows) != 0 {
		t.Fatalf("asked again while in flight: %+v", again.Rows)
	}
	moved, _ := json.Marshal(map[string]any{"surface": "tab-1", "list": "lines", "revision": 1, "from": 31, "rows": []SpecRow{}})
	offer(surface, "ui.rows.reply", moved, &answers)
	surface.Frame()
	if last := answers[len(answers)-1]; last != "stale" {
		t.Fatalf("a reply of another range answered %q, want stale", last)
	}
	rows := make([]SpecRow, 30)
	for i := range rows {
		id := string(rune('A' + i))
		rows[i] = entryRow(id, "kim", "r"+id)
	}
	reply, _ := json.Marshal(map[string]any{"surface": "tab-1", "list": "lines", "revision": 1, "from": 30, "rows": rows})
	offer(surface, "ui.rows.reply", reply, &answers)
	surface.Frame()
	if row := findDrawn(surface.Tree(), "List").Children[5]; row.Empty || row.Item != "F" || row.Props["text"] != "rF" {
		t.Fatalf("row %+v, want the sixth row of the reply", row)
	}
	surface.View("lines", 300, 10)
	if frame := surface.Frame(); len(frame.Rows) != 1 || frame.Rows[0].From != 80 || frame.Rows[0].Count != 20 {
		t.Fatalf("rows asked %+v, want the window of the last screen", frame.Rows)
	}
}

func TestSpecSurfaceKeepsDraftsAndCommitsOnEnterOutsideComposition(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 0), &answers)
	surface.Frame()
	surface.SetDraft("room.composer", "", "안녕")
	offer(surface, "ui.state", roomState(2, "", 0), &answers)
	surface.Frame()
	if draft := findDrawn(surface.Tree(), "TextArea").Draft; draft != "안녕" {
		t.Fatalf("draft %q after an apply, want it kept", draft)
	}
	if _, ok := surface.Commit("room.composer", "", "enter", true); ok {
		t.Fatal("an Enter during a composition committed")
	}
	if _, ok := surface.Commit("room.composer", "", "blur", false); ok {
		t.Fatal("a blur committed although on holds only enter")
	}
	call, ok := surface.Commit("room.composer", "", "enter", false)
	want := SpecCall{Command: "room.send", Params: map[string]any{"room": "r1", "text": "안녕"}, Revision: 2}
	if !ok || !reflect.DeepEqual(call, want) {
		t.Fatalf("commit %+v %v, want %+v", call, ok, want)
	}
	if surface.Draft("room.composer", "") != "안녕" {
		t.Fatal("the commit cleared the draft; only core.ui.field.set sets it")
	}
}

func TestSpecSurfaceIsInertAfterTheServiceEnds(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 1, entryRow("a", "kim", "hi")), &answers)
	surface.Frame()
	place, text := surface.ServiceEnded()
	if place != "ui clubhouse" || text != "the service of clubhouse ended; its screens wait for it to start again" {
		t.Fatalf("error %q at %q", text, place)
	}
	tree := surface.Tree()
	if len(tree) != 1 || !tree[0].Inert || !findDrawn(tree, "roomBubble").Inert {
		t.Fatalf("tree %+v, want it drawn and inert", tree)
	}
	if _, ok := surface.Press("room.bubble", "a", "press"); ok {
		t.Fatal("an inert element ran its command")
	}
	surface.SetDraft("room.composer", "", "x")
	if _, ok := surface.Commit("room.composer", "", "enter", false); ok {
		t.Fatal("an inert field committed")
	}
	offer(surface, "ui.state", roomState(2, "", 1, entryRow("a", "kim", "hi")), &answers)
	surface.Frame()
	if surface.Inert() {
		t.Fatal("the next applied state did not make the tree live")
	}
	if call, ok := surface.Press("room.bubble", "a", "press"); !ok || call.Command != "room.open" || call.Revision != 2 {
		t.Fatalf("press %+v %v", call, ok)
	}
}

func TestSpecElementsAreRegisteredPerSurface(t *testing.T) {
	surface := newSpecRoom(t)
	if names := surface.Elements(); !reflect.DeepEqual(names, []string{"room.bubble", "room.composer", "room.title"}) {
		t.Fatalf("elements %v", names)
	}
	var elements SpecElements
	elements.Register("tab-1", surface.Elements())
	elements.Register("tab-2", []string{"room.title"})
	if !elements.Declares("room.composer") || elements.Declares("room.other") {
		t.Fatal("declares")
	}
	want := map[string][]string{"tab-1": {"room.bubble", "room.composer", "room.title"}, "tab-2": {"room.title"}}
	if groups := elements.Groups(); !reflect.DeepEqual(groups, want) {
		t.Fatalf("groups %v, want one group per surface", groups)
	}
	elements.Unregister("tab-1")
	if elements.Declares("room.composer") || !elements.Declares("room.title") {
		t.Fatal("unregister removed the wrong names")
	}
}

func TestSpecDispatcherDrawsRegisteredKindsAndRecordsGaps(t *testing.T) {
	var reported []string
	generated := map[string]SpecDrawer{"statusText": func(*Shell, *ui.Context, SpecDrawn, func()) {}}
	plan := map[string]SpecDrawer{"roomBubble": func(*Shell, *ui.Context, SpecDrawn, func()) {}}
	dispatcher := NewSpecDispatcher("mygo", func(text string) { reported = append(reported, text) }, generated, plan)
	if _, ok := dispatcher.drawerOf("tab-1", "statusText"); !ok {
		t.Fatal("the generated kind is not drawn")
	}
	if _, ok := dispatcher.drawerOf("tab-1", "roomBubble"); !ok {
		t.Fatal("the plan kind is not drawn")
	}
	dispatcher.drawerOf("tab-1", "TextArea")
	dispatcher.drawerOf("tab-1", "TextArea")
	if want := []string{"ui tab-1: kind TextArea has no component in mygo"}; !reflect.DeepEqual(reported, want) {
		t.Fatalf("reported %v, want %v once", reported, want)
	}
	if gaps := dispatcher.Gaps(); !reflect.DeepEqual(gaps, []string{"TextArea"}) {
		t.Fatalf("gaps %v", gaps)
	}
}
