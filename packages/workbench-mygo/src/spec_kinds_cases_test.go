package workbench

import (
	"encoding/json"
	"os"
	"reflect"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The mygo replay of the shared cases of the generic kinds (docs/spec/cases/spec-kinds.json): the surface resolves each spec to the drawn
// tree of its case, an elapsed text gives the label of its case at each frame clock, the elapsed texts of a window tick through one
// timer, and a text area commits its draft on an Enter of no modifier and clears it after the commit. The page and gpuikit
// replay the same file.

type specKindCase struct {
	Name   string          `json:"name"`
	Member string          `json:"member"`
	Spec   json.RawMessage `json:"spec"`
	State  map[string]any  `json:"state"`
	Lists  map[string]any  `json:"lists"`
	Row    any             `json:"row"`
	Drawn  []specKindDrawn `json:"drawn"`
	Input  []struct {
		Draft     string `json:"draft"`
		Key       string `json:"key"`
		Composing bool   `json:"composing"`
		Call      *struct {
			Command string         `json:"command"`
			Params  map[string]any `json:"params"`
		} `json:"call"`
		After  *string           `json:"after"`
		Caret  int               `json:"caret"`
		Pick   string            `json:"pick"`
		Open   []string          `json:"open"`
		Mark   string            `json:"mark"`
		Drawn  [][]specKindDrawn `json:"drawn"`
		Answer *struct {
			Text  string `json:"text"`
			Caret int    `json:"caret"`
		} `json:"answer"`
	} `json:"input"`
	// Offset is the zone of the local time of a clock case, minutes east of UTC; the host reads the zone of the system.
	Offset *int64 `json:"offset"`
	Clock  []struct {
		Now   int64           `json:"now"`
		Label string          `json:"label"`
		Next  json.RawMessage `json:"next"`
	} `json:"clock"`
	Place []struct {
		Caret struct {
			Top    float32 `json:"top"`
			Bottom float32 `json:"bottom"`
		} `json:"caret"`
		List   float32 `json:"list"`
		Window float32 `json:"window"`
		Side   string  `json:"side"`
	} `json:"place"`
	View []struct {
		AtEnd      bool `json:"atEnd"`
		AtEndAfter bool `json:"atEndAfter"`
		First      int  `json:"first"`
		Visible    int  `json:"visible"`
		Ask        *struct {
			List  string `json:"list"`
			From  int    `json:"from"`
			Count int    `json:"count"`
		} `json:"ask"`
	} `json:"view"`
	Measure []struct {
		SpecListMeasure
		Want SpecListView `json:"want"`
	} `json:"measure"`
	Rows []struct {
		SpecListHeights
		Old   []float32 `json:"old"`
		Stick string    `json:"stick"`
		Want  struct {
			SpecListPlaced
			Top float32 `json:"top"`
		} `json:"want"`
	} `json:"rows"`
}

type specKindDrawn struct {
	Kind     string          `json:"kind"`
	Expose   *string         `json:"expose"`
	Item     *string         `json:"item"`
	Props    map[string]any  `json:"props"`
	Children []specKindDrawn `json:"children"`
}

func specKindCases(t *testing.T) []specKindCase {
	t.Helper()
	text, err := os.ReadFile("../../../docs/spec/cases/spec-kinds.json")
	if err != nil {
		t.Fatal(err)
	}
	var file struct {
		Cases []specKindCase `json:"cases"`
	}
	if err := json.Unmarshal(text, &file); err != nil {
		t.Fatal(err)
	}
	return file.Cases
}

// specKindSurface mounts the spec of one case and applies its state and lists.
func specKindSurface(t *testing.T, each specKindCase) *SpecSurface {
	t.Helper()
	surface, err := NewSpecSurface("probe", "tab-1", each.Spec, sok.DefaultUICaps)
	if err != nil {
		t.Fatalf("%s: %v", each.Name, err)
	}
	state := each.State
	if state == nil {
		state = map[string]any{}
	}
	lists := each.Lists
	if lists == nil {
		lists = map[string]any{}
	}
	params, err := json.Marshal(map[string]any{"surface": "tab-1", "revision": 1, "state": state, "lists": lists})
	if err != nil {
		t.Fatal(err)
	}
	surface.Offer("ui.state", params, func(SpecReply, error) {})
	surface.Frame()
	return surface
}

// sameJSON tells whether a and b encode to one JSON value.
func sameJSON(a, b any) bool {
	var x, y any
	ea, errA := json.Marshal(a)
	eb, errB := json.Marshal(b)
	if errA != nil || errB != nil || json.Unmarshal(ea, &x) != nil || json.Unmarshal(eb, &y) != nil {
		return false
	}
	return reflect.DeepEqual(x, y)
}

func holdsDrawn(t *testing.T, drawn SpecDrawn, want specKindDrawn, at string) {
	t.Helper()
	if drawn.Kind != want.Kind {
		t.Fatalf("%s kind %q, want %q", at, drawn.Kind, want.Kind)
	}
	if want.Expose != nil && drawn.Expose != *want.Expose {
		t.Fatalf("%s expose %q, want %q", at, drawn.Expose, *want.Expose)
	}
	if want.Item != nil && drawn.Item != *want.Item {
		t.Fatalf("%s item %q, want %q", at, drawn.Item, *want.Item)
	}
	for name, value := range want.Props {
		if !sameJSON(drawn.Props[name], value) {
			t.Fatalf("%s props.%s %v, want %v", at, name, drawn.Props[name], value)
		}
	}
	if len(drawn.Children) != len(want.Children) {
		t.Fatalf("%s children %d, want %d", at, len(drawn.Children), len(want.Children))
	}
	for i, child := range want.Children {
		holdsDrawn(t, drawn.Children[i], child, at+"/"+child.Kind)
	}
}

func TestSpecKindCasesDrawn(t *testing.T) {
	for _, each := range specKindCases(t) {
		if each.Drawn == nil {
			continue
		}
		t.Run(each.Name, func(t *testing.T) {
			surface := specKindSurface(t, each)
			nodes := 0
			drawn := surface.resolve(surface.spec, each.Row, "", "0", "", &nodes)
			if len(drawn) != len(each.Drawn) {
				t.Fatalf("drawn %d, want %d", len(drawn), len(each.Drawn))
			}
			for i, want := range each.Drawn {
				holdsDrawn(t, drawn[i], want, each.Member)
			}
		})
	}
}

func TestSpecKindTextAreaCommit(t *testing.T) {
	for _, each := range specKindCases(t) {
		if each.Member != "TextArea.commit" {
			continue
		}
		var spec struct {
			Expose string `json:"expose"`
		}
		if err := json.Unmarshal(each.Spec, &spec); err != nil {
			t.Fatal(err)
		}
		for _, step := range each.Input {
			surface := specKindSurface(t, each)
			surface.SetDraft(spec.Expose, "", step.Draft)
			call, ok := surface.CommitKey(spec.Expose, "", step.Key, step.Composing, false)
			if step.Call == nil {
				if ok {
					t.Fatalf("%s: a commit %v, want none", step.Key, call)
				}
			} else {
				if !ok || call.Command != step.Call.Command || !sameJSON(call.Params, step.Call.Params) {
					t.Fatalf("%s: commit %v %v, want %v", step.Key, call, ok, step.Call)
				}
				surface.Committed(spec.Expose, "")
			}
			if got := surface.Draft(spec.Expose, ""); step.After != nil && got != *step.After {
				t.Fatalf("%s: draft %q after, want %q", step.Key, got, *step.After)
			}
		}
		surface := specKindSurface(t, each)
		surface.SetDraft(spec.Expose, "", "hello")
		if _, ok := surface.CommitKey(spec.Expose, "", "Enter", false, true); ok {
			t.Fatal("an open suggestion list takes the Enter")
		}
		if got := *surface.DraftOf(spec.Expose, ""); got != "hello" {
			t.Fatalf("the bound draft %q, want hello", got)
		}
	}
}

func TestSpecKindElapsedTextLabelAtEachClock(t *testing.T) {
	for _, each := range specKindCases(t) {
		if each.Clock == nil {
			continue
		}
		surface := specKindSurface(t, each)
		nodes := 0
		drawn := surface.resolve(surface.spec, each.Row, "", "0", "", &nodes)
		for _, tick := range each.Clock {
			text, next := specElapsedLabel(drawn[0], tick.Now)
			if each.Offset != nil {
				offset := *each.Offset
				text, next = specElapsedLabelAt(drawn[0], tick.Now, func(int64) int64 { return offset })
			}
			if text != tick.Label {
				t.Fatalf("%s at %d: %q, want %q", each.Name, tick.Now, text, tick.Label)
			}
			// A next of null is no change of the label, 0.
			if tick.Next != nil {
				var want int64
				if err := json.Unmarshal(tick.Next, &want); err != nil && string(tick.Next) != "null" {
					t.Fatalf("%s next: %v", each.Name, err)
				}
				if next != want {
					t.Fatalf("%s next at %d: %d, want %d", each.Name, tick.Now, next, want)
				}
			}
		}
	}
}

// The elapsed texts of a window tick through one timer of its spec host: it is armed at the earliest next change of a drawn label, a later
// one keeps it, and a frame that drew no elapsed text of a start stops it.
func TestSpecTickerArmsOneTimerAndStopsWithoutElapsedTexts(t *testing.T) {
	type armed struct {
		ms   int64
		run  func()
		live bool
	}
	var timers []*armed
	fired := 0
	ticker := &specTicker{
		after: func(ms int64, run func()) func() {
			timer := &armed{ms: ms, run: run, live: true}
			timers = append(timers, timer)
			return func() { timer.live = false }
		},
		fire: func() { fired++ },
	}
	live := func() []*armed {
		var out []*armed
		for _, timer := range timers {
			if timer.live {
				out = append(out, timer)
			}
		}
		return out
	}
	ticker.frame()
	ticker.want(7000, 6200)
	ticker.want(6500, 6200)
	ticker.want(7000, 6200)
	if got := live(); len(got) != 1 || got[0].ms != 300 {
		t.Fatalf("live timers %d, want one of 300 ms", len(got))
	}
	got := live()[0]
	got.live = false
	got.run()
	if fired != 1 {
		t.Fatalf("fired %d, want 1", fired)
	}
	ticker.frame()
	ticker.want(7000, 6500)
	if got := live(); len(got) != 1 || got[0].ms != 500 {
		t.Fatalf("live timers after the fire %d, want one of 500 ms", len(live()))
	}
	ticker.frame()
	ticker.frame()
	if len(live()) != 0 {
		t.Fatal("a frame of no elapsed text keeps the timer")
	}
}

// The suggestion list of a text area: it opens for a word that starts with @ and filters the rows of its list by the prefix of their name,
// draws each row by its item, marks the first row, moves the mark with the arrows, closes on Escape, runs its command on Enter and on the
// press of a row, applies the answer {text, caret} of the command and counts the caret in code points; it sits above where it fits.
func TestSpecKindTextAreaSuggest(t *testing.T) {
	for _, each := range specKindCases(t) {
		if each.Member != "TextArea.suggest" {
			continue
		}
		var spec struct {
			Expose string `json:"expose"`
		}
		if err := json.Unmarshal(each.Spec, &spec); err != nil {
			t.Fatal(err)
		}
		surface := specKindSurface(t, each)
		surface.Tree()
		for _, step := range each.Input {
			surface.SetDraft(spec.Expose, "", step.Draft)
			shown := surface.Suggestions(spec.Expose, "", step.Caret)
			for i, want := range step.Drawn {
				if i >= len(shown.Rows) || len(shown.Rows[i].Nodes) != len(want) {
					t.Fatalf("%s: row %d drawn %v, want %v", step.Draft, i, shown.Rows, want)
				}
				for j, node := range want {
					holdsDrawn(t, shown.Rows[i].Nodes[j], node, "suggest")
				}
			}
			if step.Key != "" || step.Pick != "" {
				var call SpecCall
				var ok bool
				if step.Pick != "" {
					call, ok = surface.SuggestPick(spec.Expose, "", step.Pick, step.Caret)
				} else {
					call, ok = surface.SuggestKey(spec.Expose, "", step.Key, step.Caret)
				}
				if step.Call == nil && ok {
					t.Fatalf("%s: a call %v, want none", step.Key, call)
				}
				if step.Call != nil && (!ok || call.Command != step.Call.Command || !sameJSON(call.Params, step.Call.Params)) {
					t.Fatalf("%s%s: call %v %v, want %v", step.Key, step.Pick, call, ok, step.Call)
				}
				shown = surface.Suggestions(spec.Expose, "", step.Caret)
			}
			keys := []string{}
			for _, row := range shown.Rows {
				keys = append(keys, row.Key)
			}
			if !sameJSON(keys, step.Open) {
				t.Fatalf("%s %s: open %v, want %v", step.Draft, step.Key, keys, step.Open)
			}
			if step.Mark != "" && shown.Mark != step.Mark {
				t.Fatalf("%s %s: mark %q, want %q", step.Draft, step.Key, shown.Mark, step.Mark)
			}
			if step.Answer != nil {
				answer := map[string]any{"text": step.Answer.Text, "caret": float64(step.Answer.Caret)}
				if caret, ok := surface.Suggested(spec.Expose, "", answer); !ok || caret != step.Answer.Caret {
					t.Fatalf("answer caret %d %v, want %d", caret, ok, step.Answer.Caret)
				}
				if got := surface.Draft(spec.Expose, ""); got != step.Answer.Text {
					t.Fatalf("answer draft %q, want %q", got, step.Answer.Text)
				}
			}
		}
		for _, place := range each.Place {
			if side := specSuggestSide(place.Caret.Top, place.Caret.Bottom, place.List, place.Window); side != place.Side {
				t.Fatalf("%v: side %s, want %s", place, side, place.Side)
			}
		}
	}
}

// TestSpecKindList replays the cases of List: a drawn list names its list and its stick, a list of stick end keeps the end only while
// its view was at the end, a windowed list asks for the window of its view, and a list measures its view and the space of the rows that
// it does not draw.
func TestSpecKindList(t *testing.T) {
	for _, each := range specKindCases(t) {
		switch each.Member {
		case "List.stick":
			surface := specKindSurface(t, each)
			nodes := 0
			drawn := surface.resolve(surface.spec, nil, "", "0", "", &nodes)
			if len(drawn) != 1 || drawn[0].List == nil || *drawn[0].List != (SpecListOf{Surface: "tab-1", ID: "lines", Stick: "end"}) {
				t.Fatalf("%s: drawn list %+v", each.Name, drawn)
			}
			for _, step := range each.View {
				if got := specStickEnd(drawn[0], step.AtEnd); got != step.AtEndAfter {
					t.Fatalf("%s: at end %v keeps %v, want %v", each.Name, step.AtEnd, got, step.AtEndAfter)
				}
			}
		case "List.virtual":
			surface := specKindSurface(t, each)
			var spec struct {
				ID string `json:"id"`
			}
			if err := json.Unmarshal(each.Spec, &spec); err != nil {
				t.Fatal(err)
			}
			for _, step := range each.View {
				surface.View(spec.ID, step.First, step.Visible)
				rows := surface.Frame().Rows
				if len(rows) != 1 || rows[0].List != step.Ask.List || rows[0].From != step.Ask.From || rows[0].Count != step.Ask.Count {
					t.Fatalf("%s: asked %+v, want %+v", each.Name, rows, step.Ask)
				}
			}
		case "List.view":
			for _, step := range each.Measure {
				if got := specListMeasure(step.SpecListMeasure); got != step.Want {
					t.Fatalf("%s: %+v measures %+v, want %+v", each.Name, step.SpecListMeasure, got, step.Want)
				}
			}
		case "List.heights":
			for _, step := range each.Rows {
				if got := specListRows(step.SpecListHeights); got != step.Want.SpecListPlaced {
					t.Fatalf("%s: %+v places %+v, want %+v", each.Name, step.SpecListHeights, got, step.Want)
				}
			}
		case "List.anchor":
			for _, step := range each.Rows {
				top := specListAnchor(SpecListAnchor{Old: step.Old, Heights: step.Heights, From: step.From, Count: step.Count, Top: step.Top, Viewport: step.Viewport, Stick: step.Stick})
				first := specListRows(SpecListHeights{Heights: step.Heights, From: step.From, Count: step.Count, Top: top, Viewport: step.Viewport}).First
				if top != step.Want.Top || first != step.Want.First {
					t.Fatalf("%s: %+v anchors to %v with first %d, want %+v", each.Name, step, top, first, step.Want)
				}
			}
		}
	}
}
