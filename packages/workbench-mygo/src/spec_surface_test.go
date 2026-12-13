package workbench

import (
	"encoding/json"
	"fmt"
	"reflect"
	"strconv"
	"strings"
	"testing"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The shadow tree of a spec surface (docs/spec/spec-renderer.md): resolving the spec against the surface state, one apply per frame,
// the node cap and the load, the windowed lists, the local drafts, the elements of a surface, the dispatcher and the inert tree after
// the service ends. The messages are applied by the reader of the protocol (docs/spec/plugin-ui.md); the surface applies them with the reader
// of the Go sok under the caps of docs/spec/plugin-ui.json.

// specRoom is a surface spec of a conversation: a status text bound to the state, one bound by when, a list of entries whose rows are
// drawn by the case of their speaker, and a composer that commits on Enter.
const specRoom = `{"kind": "Column", "children": [
  {"kind": "statusText", "expose": "room.title", "props": {"color": "fg", "text": {"format": "{name} 보기", "values": {"name": "/name"}}}},
  {"kind": "statusText", "when": {"not": {"empty": "/notice"}}, "props": {"color": "fg", "text": "/notice"}},
  {"kind": "List", "id": "lines",
    "item": {"kind": "Switch", "on": "item:/speaker",
      "cases": {"owner": {"kind": "roomBubble", "props": {"owner": true, "text": "item:/text"}}},
      "default": {"kind": "roomBubble", "expose": "room.bubble", "props": {"who": "item:/speaker", "text": "item:/text"},
        "press": {"command": "room.open", "params": {"entry": "item:/id"}}}}},
  {"kind": "TextArea", "expose": "room.composer",
    "commit": {"command": "room.send", "valueName": "text", "on": ["enter"], "params": {"room": "/room"}}}
]}`

// wireRow and wireWindow are the JSON shapes of a row and a window in the messages that these cases send.
type wireRow struct {
	Key   string `json:"key"`
	Value any    `json:"value"`
}

type wireWindow struct {
	Length int       `json:"length"`
	From   int       `json:"from"`
	Rows   []wireRow `json:"rows"`
}

func newSpecRoom(t *testing.T) *SpecSurface {
	t.Helper()
	surface, err := NewSpecSurface("clubhouse", "tab-1", json.RawMessage(specRoom), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	return surface
}

func entryRow(id, speaker, text string) wireRow {
	return wireRow{Key: id, Value: map[string]any{"id": id, "speaker": speaker, "text": text}}
}

// roomState is the params of ui.state at revision with the first window of the list lines, length long.
func roomState(revision int64, notice string, length int, rows ...wireRow) json.RawMessage {
	if rows == nil {
		rows = []wireRow{}
	}
	encoded, _ := json.Marshal(map[string]any{
		"surface": "tab-1", "revision": revision,
		"state": map[string]any{"name": "방", "room": "r1", "notice": notice},
		"lists": map[string]wireWindow{"lines": {Length: length, From: 0, Rows: rows}},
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
	load := loadOf(surface)
	if len(load) != 1 || load[0].Plugin != "clubhouse" || load[0].Surfaces != 1 || load[0].UpdatesPerSecond != 3 || load[0].AppliedPerSecond != 2 {
		t.Fatalf("load %+v, want 3 updates and 2 applied", load)
	}
	if frame := surface.Frame(); frame.Applied || surface.builds != 1 {
		t.Fatalf("an idle frame applied: %+v", frame)
	}
}

func TestSpecSurfaceCountsRefusalsAndKeepsTheLastTree(t *testing.T) {
	// The state of notice "kept" counts 42 bytes and that of "too-big" 45 (plugin-ui.md "Caps"); the cap 44 refuses the second.
	caps := sok.DefaultUICaps
	caps.StateBytes = 44
	surface, err := NewSpecSurface("clubhouse", "tab-1", json.RawMessage(specRoom), caps)
	if err != nil {
		t.Fatal(err)
	}
	var answers []string
	offer(surface, "ui.state", roomState(1, "kept", 0), &answers)
	surface.Frame()
	offer(surface, "ui.state", roomState(2, "too-big", 0), &answers)
	frame := surface.Frame()
	if frame.Applied || !reflect.DeepEqual(frame.Refused, []string{"ui tab-1: state of 45 bytes exceeds 44"}) {
		t.Fatalf("frame %+v", frame)
	}
	if notice := findDrawn(surface.Tree(), "Column").Children[1].Props["text"]; notice != "kept" {
		t.Fatalf("notice %v, want the last tree", notice)
	}
	if refused := loadOf(surface)[0].Refused; !reflect.DeepEqual(refused, map[string]int{"stateBytes": 1}) {
		t.Fatalf("refused %v", refused)
	}
}

func TestSpecSurfaceRefusesMoreNodesThanTheCap(t *testing.T) {
	children := strings.TrimSuffix(strings.Repeat(`{"kind": "statusText", "props": {"color": "fg"}},`, 10), ",")
	surface, err := NewSpecSurface("p", "s", json.RawMessage(`{"kind": "List", "id": "l", "item": {"kind": "Row", "children": [`+children+`]}}`), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	rows := make([]wireRow, sok.DefaultUICaps.WindowRows)
	for i := range rows {
		rows[i] = wireRow{Key: string(rune('a'+i%26)) + strings.Repeat("x", i/26), Value: map[string]any{}}
	}
	params, _ := json.Marshal(map[string]any{"surface": "s", "revision": 1, "state": map[string]any{},
		"lists": map[string]wireWindow{"l": {Length: len(rows), Rows: rows}}})
	var answers []string
	offer(surface, "ui.state", params, &answers)
	frame := surface.Frame()
	want := "ui s: 5633 nodes exceed the cap 5000"
	if frame.Applied || !reflect.DeepEqual(frame.Refused, []string{want}) || !reflect.DeepEqual(answers, []string{want}) || surface.Revision() != 0 {
		t.Fatalf("frame %+v answers %v revision %d", frame, answers, surface.Revision())
	}
	if refused := loadOf(surface)[0].Refused; refused["nodes"] != 1 {
		t.Fatalf("refused %v", refused)
	}
}

func TestSpecSurfaceUndoesEveryMessageOfAFrameOverTheNodeCap(t *testing.T) {
	children := strings.TrimSuffix(strings.Repeat(`{"kind": "statusText", "props": {"color": "fg"}},`, 10), ",")
	surface, err := NewSpecSurface("p", "s", json.RawMessage(`{"kind": "List", "id": "l", "item": {"kind": "Row", "children": [`+children+`]}}`), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	rowsOf := func(from, count int) []wireRow {
		rows := make([]wireRow, count)
		for i := range rows {
			rows[i] = wireRow{Key: "k" + strconv.Itoa(from+i), Value: map[string]any{}}
		}
		return rows
	}
	var answers []string
	first, _ := json.Marshal(map[string]any{"surface": "s", "revision": 1, "state": map[string]any{"notice": "a"},
		"lists": map[string]wireWindow{"l": {Length: 10, Rows: rowsOf(0, 10)}}})
	offer(surface, "ui.state", first, &answers)
	surface.Frame()
	bytes := loadOf(surface)[0].StateBytes
	notice, _ := json.Marshal(map[string]any{"surface": "s", "base": 1, "revision": 2,
		"ops": []any{map[string]any{"op": "replace", "path": "/notice", "value": "b"}}})
	grow, _ := json.Marshal(map[string]any{"surface": "s", "base": 2, "revision": 3,
		"ops": []any{map[string]any{"op": "rows.insert", "list": "l", "at": 10, "rows": rowsOf(10, 500)}}})
	offer(surface, "ui.patch", notice, &answers)
	offer(surface, "ui.patch", grow, &answers)
	frame := surface.Frame()
	want := "ui s: 5611 nodes exceed the cap 5000"
	if frame.Applied || !reflect.DeepEqual(answers, []string{"applied", want, want}) {
		t.Fatalf("frame %+v answers %v", frame, answers)
	}
	held := surface.held("l")
	if surface.Revision() != 1 || surface.state.State["notice"] != "a" || held.Length != 10 || len(held.Rows) != 10 {
		t.Fatalf("revision %d notice %v window %d/%d, want the state of revision 1", surface.Revision(), surface.state.State["notice"], held.Length, len(held.Rows))
	}
	if after := loadOf(surface)[0].StateBytes; after != bytes || bytes == 0 {
		t.Fatalf("state bytes %d after the refused frame, %d before", after, bytes)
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
	moved, _ := json.Marshal(map[string]any{"surface": "tab-1", "list": "lines", "revision": 1, "from": 31, "rows": []wireRow{}})
	offer(surface, "ui.rows.reply", moved, &answers)
	surface.Frame()
	if last := answers[len(answers)-1]; last != "stale" {
		t.Fatalf("a reply of another range answered %q, want stale", last)
	}
	rows := make([]wireRow, 30)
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

func TestSpecSurfaceCommitsTheValueOnEnterAndBlurByDefault(t *testing.T) {
	spec := `{"kind": "TextArea", "expose": "note.body", "commit": {"command": "note.save", "params": {"room": "/room"}}}`
	surface, err := NewSpecSurface("notes", "tab-1", json.RawMessage(spec), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 0), &answers)
	surface.Frame()
	surface.SetDraft("note.body", "", "메모")
	want := SpecCall{Command: "note.save", Params: map[string]any{"room": "r1", "value": "메모"}, Revision: 1}
	for _, trigger := range []string{"blur", "enter"} {
		if call, ok := surface.Commit("note.body", "", trigger, false); !ok || !reflect.DeepEqual(call, want) {
			t.Fatalf("commit on %s %+v %v, want %+v", trigger, call, ok, want)
		}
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

// specEventLog records the events that a spec surface emits as "name field=value ...".
type specEventLog []string

func (l *specEventLog) Emit(level sok.Level, event string, fields func() map[string]any, _ []string) {
	values := fields()
	*l = append(*l, fmt.Sprintf("%s %s surface=%v revision=%v plugin=%v", level, event, values["surface"], values["revision"], values["plugin"]))
}

func TestSpecSurfaceEmitsTheUiEvents(t *testing.T) {
	surface := newSpecRoom(t)
	var log specEventLog
	surface.SetEvents(&log)
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 1, entryRow("a", "kim", "hi")), &answers)
	offer(surface, "ui.state", roomState(2, "", 1, entryRow("a", "kim", "hi")), &answers)
	offer(surface, "ui.state", roomState(2, "", 1, entryRow("a", "kim", "hi")), &answers)
	surface.Frame()
	surface.Presented()
	surface.Presented()
	surface.ServiceEnded()
	surface.Press("room.bubble", "a", "press")
	surface.Commit("room.composer", "", "enter", false)
	want := specEventLog{
		"debug workbench.ui.applied surface=tab-1 revision=1 plugin=<nil>",
		"debug workbench.ui.applied surface=tab-1 revision=2 plugin=<nil>",
		"debug workbench.ui.presented surface=tab-1 revision=2 plugin=<nil>",
		"info workbench.ui.inert surface=tab-1 revision=<nil> plugin=clubhouse",
		"info workbench.ui.inert surface=tab-1 revision=<nil> plugin=clubhouse",
	}
	if !reflect.DeepEqual(log, want) {
		t.Fatalf("events\n%s\nwant\n%s", strings.Join(log, "\n"), strings.Join(want, "\n"))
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

// specShapes reads the node shapes of the protocol (docs/spec/plugin-ui.md#surface-spec): format with its values and escaped braces,
// the text of a number and a boolean, eq of two JSON values, in of an array read from the state, and a Switch on a boolean and a number.
const specShapes = `{"kind": "Column", "children": [
  {"kind": "statusText", "expose": "a", "props": {"color": "fg", "text": {"format": "{{{n}}} {on}{none}", "values": {"n": "/n", "on": "/on", "none": "/missing"}}}},
  {"kind": "statusText", "expose": "b", "when": {"eq": ["/pair", {"x": 1, "y": [2]}]}, "props": {"color": "fg"}},
  {"kind": "statusText", "expose": "c", "when": {"in": ["/pick", "/picks"]}, "props": {"color": "fg"}},
  {"kind": "Switch", "on": "/on", "cases": {"true": {"kind": "statusText", "expose": "d", "props": {"color": "fg"}}}},
  {"kind": "Switch", "on": "/n", "cases": {"1.5": {"kind": "statusText", "expose": "e", "props": {"color": "fg"}}}},
  {"kind": "statusText", "expose": "f", "props": {"color": "fg", "text": {"format": "{v}", "values": {"v": "/v"}}}}
]}`

func shapesState(revision int64, v any) json.RawMessage {
	encoded, _ := json.Marshal(map[string]any{"surface": "tab-1", "revision": revision, "lists": map[string]wireWindow{},
		"state": map[string]any{"n": 1.5, "on": true, "pair": map[string]any{"y": []any{2.0}, "x": 1}, "pick": "b", "picks": []any{"a", "b"}, "v": v}})
	return encoded
}

func TestSpecSurfaceReadsTheNodeShapesOfTheProtocol(t *testing.T) {
	for spec, want := range map[string]string{
		`{"kind": "Column", "children": [{"kind": "statusText", "events": {}, "props": {"color": "fg"}}]}`:                               "ui tab-1: node at /children/0 has no member events",
		`{"kind": "Column", "children": [{"kind": "statusText", "when": {"eq": ["/a", 1], "ne": ["/a", 2]}, "props": {"color": "fg"}}]}`: "ui tab-1: when at /children/0 must be one of eq, ne, in, empty, not",
		`{"kind": "Column", "children": [{"kind": "statusText", "when": {"gt": ["/a", 1]}, "props": {"color": "fg"}}]}`:                  "ui tab-1: when at /children/0 must be one of eq, ne, in, empty, not",
		`{"kind": "statusText", "props": {"color": "fg", "text": {"format": "{who}", "values": {}}}}`:                                    "ui tab-1: format at /props/text names no value who",
		`{"kind": "statusText", "props": {"color": "fg", "text": {"format": "{who", "values": {"who": "/a"}}}}`:                          "ui tab-1: format at /props/text has an unclosed brace",
	} {
		if _, err := NewSpecSurface("p", "tab-1", json.RawMessage(spec), sok.DefaultUICaps); err == nil || err.Error() != want {
			t.Errorf("spec %s: error %v, want %q", spec, err, want)
		}
	}
	surface, err := NewSpecSurface("p", "tab-1", json.RawMessage(specShapes), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	var answers []string
	offer(surface, "ui.state", shapesState(1, "ok"), &answers)
	surface.Frame()
	drawn := map[string]SpecDrawn{}
	for _, node := range surface.Tree()[0].Children {
		drawn[node.Expose] = node
	}
	if text := drawn["a"].Props["text"]; text != "{1.5} true" {
		t.Errorf("format %q, want {1.5} true: escaped braces, the JSON text of a number and a boolean, null as no text", text)
	}
	for _, expose := range []string{"b", "c", "d", "e"} {
		if _, ok := drawn[expose]; !ok {
			t.Errorf("node %s is not drawn; drawn %v", expose, drawn)
		}
	}
	offer(surface, "ui.state", shapesState(2, []any{1}), &answers)
	surface.Frame()
	if text := surface.Tree()[0].Children[5].Props["text"]; text != "ok" {
		t.Errorf("format of an array %q, want the last text ok", text)
	}
	want := []string{"ui tab-1: format at /children/5/props/text value v is not a text, number, boolean or null"}
	if problems := surface.Problems(); !reflect.DeepEqual(problems, want) {
		t.Errorf("problems %v, want %v", problems, want)
	}
}

// A prop whose component param has no default is required, and a color prop names a theme token: the mount refuses a node that misses a
// required prop or names an unknown token with its JSON pointer, and a token read from the state that is unknown refuses the apply, with
// no color in its place.
func TestSpecSurfaceRefusesAMissingPropAndAnUnknownColorToken(t *testing.T) {
	for spec, want := range map[string]string{
		`{"kind": "Column", "children": [{"kind": "statusText", "props": {"text": "x"}}]}`: "ui tab-1: node statusText at /children/0 misses the prop color",
		`{"kind": "Column", "children": [{"kind": "statusBar", "expose": "b"}]}`:           "ui tab-1: node statusBar at /children/0 misses the prop size",
		`{"kind": "statusText", "props": {"color": "purple"}}`:                             "ui tab-1: color purple at /props/color is no theme token",
		`{"kind": "statusButton", "props": {"label": "go", "color": "purple"}}`:            "ui tab-1: color purple at /props/color is no theme token",
	} {
		if _, err := NewSpecSurface("p", "tab-1", json.RawMessage(spec), sok.DefaultUICaps); err == nil || err.Error() != want {
			t.Errorf("spec %s: error %v, want %q", spec, err, want)
		}
	}
	surface, err := NewSpecSurface("p", "tab-1", json.RawMessage(`{"kind": "statusText", "expose": "t", "props": {"color": "/tone"}}`), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	state := func(revision int64, tone string) json.RawMessage {
		encoded, _ := json.Marshal(map[string]any{"surface": "tab-1", "revision": revision, "state": map[string]any{"tone": tone}, "lists": map[string]wireWindow{}})
		return encoded
	}
	var answers []string
	offer(surface, "ui.state", state(1, "purple"), &answers)
	frame := surface.Frame()
	want := "ui tab-1: color purple at /props/color is no theme token"
	if frame.Applied || !reflect.DeepEqual(frame.Refused, []string{want}) || !reflect.DeepEqual(answers, []string{want}) || surface.Revision() != 0 {
		t.Fatalf("frame %+v answers %v revision %d", frame, answers, surface.Revision())
	}
	if refused := loadOf(surface)[0].Refused; refused["shape"] != 1 {
		t.Fatalf("refused %v", refused)
	}
	answers = nil
	offer(surface, "ui.state", state(1, "fg2"), &answers)
	if frame := surface.Frame(); !frame.Applied || !reflect.DeepEqual(answers, []string{"applied"}) {
		t.Fatalf("frame %+v answers %v", frame, answers)
	}
	if tone := surface.Tree()[0].Props["color"]; tone != "fg2" {
		t.Fatalf("color %v", tone)
	}
}

// The maxBytes of the ui.surfaces declaration of a surface is the cap of bytes of its state, below the cap stateBytes.
func TestSpecSurfaceReadsTheMaxBytesOfItsDeclaration(t *testing.T) {
	surface := newSpecRoom(t)
	surface.SetMaxBytes(44)
	var answers []string
	offer(surface, "ui.state", roomState(1, "kept", 0), &answers)
	offer(surface, "ui.state", roomState(2, "too-big", 0), &answers)
	if frame := surface.Frame(); !reflect.DeepEqual(frame.Refused, []string{"ui tab-1: state of 45 bytes exceeds 44"}) {
		t.Fatalf("frame %+v answers %v", frame, answers)
	}
}

// A spec composition stands for a tab, a section and a tab overlay (docs/spec/plugin-ui.md#declaration): each mounts its spec surface
// and ui.mounted carries its start values. A dialog stays a view, and the service draws nothing.
func TestSpecSurfaceMountsForASectionAndATabOverlay(t *testing.T) {
	spec := json.RawMessage(`{"kind": "spec", "ui": "list"}`)
	card := "card-1"
	section := &heldSurface{tab: layout.Tab{ID: "probe.list", Plugin: "probe"}, composition: spec, section: &sectionStart{ID: "probe.list", Sidebar: "left", Card: &card}}
	overlay := &heldSurface{tab: layout.Tab{ID: "tab-1/probe.peek", Plugin: "probe"}, composition: spec, overlay: &overlayStart{Tab: "tab-1", Overlay: "peek"}}
	for name, held := range map[string]*heldSurface{"section": section, "tab overlay": overlay} {
		if ui, ok := specUIOf(held); !ok || ui != "list" {
			t.Fatalf("the %s of a spec composition mounts %q, %v; want list", name, ui, ok)
		}
	}
	if start := specStart(section); start["section"] != section.section || start["dialog"] != nil {
		t.Fatalf("ui.mounted of a section starts with %v", start)
	}
	if start := specStart(overlay); start["section"] != nil || start["dialog"] != nil {
		t.Fatalf("ui.mounted of a tab overlay starts with %v", start)
	}
	for name, held := range map[string]*heldSurface{
		"dialog":  {tab: layout.Tab{ID: "d", Plugin: "probe"}, composition: spec, dialog: &dialogStart{Name: "ask"}},
		"service": {tab: layout.Tab{ID: "s", Plugin: "probe"}, composition: spec, service: true},
	} {
		if _, ok := specUIOf(held); ok {
			t.Fatalf("a %s mounts a spec surface", name)
		}
	}
}

// The surface reports the visible rows of a drawn list once per change as ui.scrolled, with the length and whether the last row is
// visible, and keeps a ui.scroll of the service for the drawer of the list (docs/spec/plugin-ui.md#messages).
func TestSpecSurfaceReportsTheScrollOfAList(t *testing.T) {
	surface := newSpecRoom(t)
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 100, entryRow("0", "kim", "r0")), &answers)
	surface.Frame()
	surface.View("lines", 40, 10)
	want := []SpecScrolled{{Surface: "tab-1", List: "lines", First: 40, Visible: 10, Length: 100, AtEnd: false}}
	if frame := surface.Frame(); !reflect.DeepEqual(frame.Scrolled, want) {
		t.Fatalf("scrolled %+v, want %+v", frame.Scrolled, want)
	}
	if frame := surface.Frame(); len(frame.Scrolled) != 0 {
		t.Fatalf("an unchanged view was reported again: %+v", frame.Scrolled)
	}
	surface.View("lines", 90, 10)
	want = []SpecScrolled{{Surface: "tab-1", List: "lines", First: 90, Visible: 10, Length: 100, AtEnd: true}}
	if frame := surface.Frame(); !reflect.DeepEqual(frame.Scrolled, want) {
		t.Fatalf("scrolled %+v, want %+v", frame.Scrolled, want)
	}
	offer(surface, "ui.state", roomState(2, "", 120, entryRow("0", "kim", "r0")), &answers)
	want = []SpecScrolled{{Surface: "tab-1", List: "lines", First: 90, Visible: 10, Length: 120, AtEnd: false}}
	if frame := surface.Frame(); !reflect.DeepEqual(frame.Scrolled, want) {
		t.Fatalf("scrolled after the list grew %+v, want %+v", frame.Scrolled, want)
	}
	if err := surface.Scroll("lines", "end"); err != nil {
		t.Fatalf("scroll: %v", err)
	}
	if to := surface.ScrollRequest("lines"); to != "end" {
		t.Fatalf("scroll request %q, want end", to)
	}
	if to := surface.ScrollRequest("lines"); to != "" {
		t.Fatalf("a scroll request was taken twice: %q", to)
	}
	if err := surface.Scroll("lines", "middle"); err == nil || err.Error() != "view call ui.scroll params must be {surface, list, to} with to start or end" {
		t.Fatalf("scroll to middle: %v", err)
	}
	if err := surface.Scroll("other", "end"); err == nil || err.Error() != "ui tab-1: list other is not drawn" {
		t.Fatalf("scroll of a list not drawn: %v", err)
	}
	surface.Unview("lines")
	surface.View("lines", 90, 10)
	if frame := surface.Frame(); len(frame.Scrolled) != 1 {
		t.Fatalf("a list drawn again was not reported again: %+v", frame.Scrolled)
	}
}

// core.ui.field.set sets the draft of a drawn text field only, and commits nothing (docs/spec/spec-renderer.md#local-input).
func TestSpecSurfaceSetsTheDraftOfADrawnTextFieldOnly(t *testing.T) {
	spec := `{"kind": "Column", "children": [
  {"kind": "TextArea", "expose": "note.body", "commit": {"command": "note.save", "params": {"room": "/room"}}},
  {"kind": "statusText", "expose": "note.title", "props": {"color": "fg", "text": "/room"}}]}`
	surface, err := NewSpecSurface("notes", "tab-1", json.RawMessage(spec), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	var answers []string
	offer(surface, "ui.state", roomState(1, "", 0), &answers)
	surface.Frame()
	if err := surface.SetField("note.body", "", "메모"); err != nil {
		t.Fatal(err)
	}
	if draft := surface.Draft("note.body", ""); draft != "메모" {
		t.Fatalf("draft %q, want 메모", draft)
	}
	for _, refused := range []struct{ name, item, want string }{
		{"note.title", "", "ui tab-1: note.title is no drawn text field"},
		{"note.body", "r9", "ui tab-1: note.body of row r9 is no drawn text field"},
		{"note.none", "", "ui tab-1: note.none is no drawn text field"},
	} {
		if err := surface.SetField(refused.name, refused.item, "x"); err == nil || err.Error() != refused.want {
			t.Errorf("SetField(%s, %q) = %v, want %q", refused.name, refused.item, err, refused.want)
		}
	}
}

// The suggestion list of a text area stands at the caret of the field, as wide as the field from the caret and as high as the caret,
// and at the field while the field draws no caret, as gpuikit places it (spec_suggest_field) and the page (specSuggest).
func TestSpecSuggestAnchor(t *testing.T) {
	field := ui.Rect{X: 10, Y: 20, W: 200, H: 60}
	for _, tc := range []struct {
		name  string
		caret ui.Rect
		ok    bool
		want  ui.Rect
	}{
		{"caret", ui.Rect{X: 50, Y: 40, W: 1, H: 18}, true, ui.Rect{X: 50, Y: 40, W: 160, H: 18}},
		{"caret past the right edge", ui.Rect{X: 230, Y: 40, W: 1, H: 18}, true, ui.Rect{X: 230, Y: 40, W: 0, H: 18}},
		{"no caret", ui.Rect{X: 50, Y: 40, W: 1, H: 18}, false, field},
	} {
		if got := specSuggestAnchor(field, tc.caret, tc.ok); got != tc.want {
			t.Errorf("%s: anchor %v, want %v", tc.name, got, tc.want)
		}
	}
}

// loadOf is the load of surfaces, each served by the process "service", read at the clock of the first surface.
func loadOf(surfaces ...*SpecSurface) []SpecPluginLoad {
	return SpecLoadOf(surfaces, func(*SpecSurface) string { return "service" }, surfaces[0].clock())
}

// The load of a plugin counts the messages received and applied in the last second per plugin and per service process, keeps the
// refusals since start, and measures the applies and the layouts over the last 256 (docs/spec/plugin-ui.md#load).
func TestSpecLoadCountsPerSecondPerProcessAndTimesTheLast256(t *testing.T) {
	now := 1000.0
	clock := func() float64 { return now }
	one, two := newSpecRoom(t), newSpecRoom(t)
	two.surface = "tab-2"
	one.SetClock(clock)
	two.SetClock(clock)
	var answers []string
	offer(one, "ui.state", roomState(1, "one", 0), &answers)
	offer(one, "ui.state", roomState(1, "again", 0), &answers)
	one.Frame()
	now = 1500
	offer(two, "ui.state", roomState(1, "two", 0), &answers)
	two.Frame()
	process := func(surface *SpecSurface) string {
		return map[string]string{"tab-1": "svc-a", "tab-2": "svc-b"}[surface.surface]
	}
	load := SpecLoadOf([]*SpecSurface{two, one}, process, now)
	if len(load) != 1 {
		t.Fatalf("load %+v, want one plugin", load)
	}
	got := load[0]
	want := []SpecProcessLoad{
		{Surfaces: []string{"tab-1"}, UpdatesPerSecond: 2, AppliedPerSecond: 1},
		{Surfaces: []string{"tab-2"}, UpdatesPerSecond: 1, AppliedPerSecond: 1},
	}
	if got.Surfaces != 2 || got.UpdatesPerSecond != 3 || got.AppliedPerSecond != 2 || !reflect.DeepEqual(got.Processes, want) {
		t.Fatalf("load %+v, want 3 updates and 2 applied over svc-a and svc-b", got)
	}
	now = 2200
	got = SpecLoadOf([]*SpecSurface{one, two}, process, now)[0]
	if got.UpdatesPerSecond != 1 || got.AppliedPerSecond != 1 || got.Processes[0].UpdatesPerSecond != 0 {
		t.Fatalf("load %+v, want only the messages of the last second", got)
	}
	encoded, err := json.Marshal(got)
	if err != nil {
		t.Fatal(err)
	}
	var fields map[string]any
	if err := json.Unmarshal(encoded, &fields); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"plugin", "processes", "surfaces", "updatesPerSecond", "appliedPerSecond", "refused", "nodes", "stateBytes", "applyMs", "layoutMs"} {
		if _, ok := fields[name]; !ok {
			t.Fatalf("load %s has no %s", encoded, name)
		}
	}
	samples := make([]float64, 300)
	for i := range samples {
		samples[i] = float64(i + 1)
	}
	// The last 256 of 300 samples are 45..300: p50 is the 128th (172), p95 the 244th (288), max 300.
	if times := specTimesOf(samples); times != (SpecTimes{P50: 172, P95: 288, Max: 300}) {
		t.Fatalf("times %+v", times)
	}
	if times := specTimesOf(nil); times != (SpecTimes{}) {
		t.Fatalf("times of no sample %+v", times)
	}
}

// TestSpecAxisReadsFillAsSizeFillAndNullAsContent is the size of a spec node per axis: a fill is sizeFill, a null or a missing axis is the
// content (0), and a number is px.
func TestSpecAxisReadsFillAsSizeFillAndNullAsContent(t *testing.T) {
	n := SpecDrawn{Props: map[string]any{"size": []any{"fill", nil}}}
	if got := specAxis(n, "size", 0); got != sizeFill {
		t.Fatalf("fill axis = %v, want sizeFill", got)
	}
	if got := specAxis(n, "size", 1); got != 0 {
		t.Fatalf("null axis = %v, want the content 0", got)
	}
	if got := specAxis(n, "size", 2); got != 0 {
		t.Fatalf("missing axis = %v, want the content 0", got)
	}
	if got := specAxis(SpecDrawn{Props: map[string]any{"size": []any{float64(12), "fill"}}}, "size", 0); got != 12 {
		t.Fatalf("px axis = %v, want 12", got)
	}
}

func TestSpecElementsIncludeSelectAndChoiceParts(t *testing.T) {
	spec := json.RawMessage(`{"kind":"Column","children":[{"kind":"Select","expose":"probe.select","props":{"options":[]}},{"kind":"ChoiceGroup","expose":"probe.group","props":{"options":[]}}]}`)
	surface, err := NewSpecSurface("probe", "tab-1", spec, sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	want := []string{"probe.group", "probe.group.choice", "probe.select", "probe.select.current", "probe.select.option"}
	if names := surface.Elements(); !reflect.DeepEqual(names, want) {
		t.Fatalf("elements %v, want %v", names, want)
	}
}

type declaredSpecRoute struct {
	names map[string]bool
	invalid map[string]bool
	reported []string
}

func (r declaredSpecRoute) specDeclares(name string) bool { return r.names[name] }
func (r *declaredSpecRoute) specInvalidName(name string) bool {
	if r.names[name] { return false }
	for prefix := range r.names {
		if strings.HasPrefix(name, prefix+".") {
			if !r.invalid[name] {
				r.invalid[name] = true
				r.reported = append(r.reported, name)
			}
			return true
		}
	}
	return false
}
func (r declaredSpecRoute) specDrawing() string                         { return "" }
func (r declaredSpecRoute) specPress(string, string, string, any) bool { return true }

func TestSpecSelectDrawsThroughBinderWithSurfaceNames(t *testing.T) {
	surface, err := NewSpecSurface("probe", "tab-1", json.RawMessage(`{"kind":"Select","expose":"probe.select","props":{"options":[{"value":"a","label":"A"}],"now":"a"}}`), sok.DefaultUICaps)
	if err != nil {
		t.Fatal(err)
	}
	var answers []string
	surface.Offer("ui.state", json.RawMessage(`{"surface":"tab-1","revision":1,"state":{},"lists":{}}`), func(reply SpecReply, err error) {
		if err != nil {
			answers = append(answers, err.Error())
		} else {
			answers = append(answers, reply.Outcome)
		}
	})
	surface.Frame()
	if !reflect.DeepEqual(answers, []string{"applied"}) {
		t.Fatalf("answers %v", answers)
	}
	s := narrowShell(t)
	s.binder = NewBinder(NewRegistry(s.options.Declared), nil)
	route := &declaredSpecRoute{names: make(map[string]bool)}
	for _, name := range surface.Elements() {
		route.names[name] = true
	}
	s.binder.Route(route)
	dispatcher := NewSpecDispatcher("mygo", func(string) {}, generatedSpecKinds())
	tester := ui.NewTester(func(c *ui.Context) {
		dispatcher.Draw(s, c, "tab-1", surface.Tree())
	}, 400, 400)
	tester.Frame()
	tester.Frame()
	if len(tester.ElementTree()) == 0 {
		t.Fatal("Select was not drawn")
	}
	if len(route.reported) != 0 {
		t.Fatalf("invalid names %v", route.reported)
	}
}

func TestBinderNameFallsBackForUndeclaredSpecNamesButKeepsCorePanic(t *testing.T) {
	declared, err := ReadDeclarations()
	if err != nil {
		t.Fatal(err)
	}
	binder := NewBinder(NewRegistry(declared), nil)
	route := &declaredSpecRoute{names: map[string]bool{"probe.select": true}, invalid: make(map[string]bool)}
	binder.Route(route)
	var panicked any
	tester := ui.NewTester(func(c *ui.Context) {
		defer func() { panicked = recover() }()
		ui.Box(binder.Name(c, "probe.select.missing", ""))
	}, 100, 100)
	tester.Frame()
	if panicked != nil {
		t.Fatalf("plugin part name panicked: %v", panicked)
	}
	if !reflect.DeepEqual(route.reported, []string{"probe.select.missing"}) {
		t.Fatalf("reported names %v", route.reported)
	}
	tester = ui.NewTester(func(c *ui.Context) {
		defer func() { panicked = recover() }()
		binder.Name(c, "core.unknown", "")
	}, 100, 100)
	tester.Frame()
	if panicked != "element name core.unknown is not declared" {
		t.Fatalf("core name panic %v", panicked)
	}
}
