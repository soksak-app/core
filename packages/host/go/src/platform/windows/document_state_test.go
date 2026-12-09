//go:build windows

package windows

import (
	"encoding/base64"
	"encoding/json"
	"math"
	"reflect"
	"testing"
)

// stateOf decodes the JSON of state.
func stateOf(t *testing.T, state *documentState) map[string]any {
	t.Helper()
	var decoded map[string]any
	if err := json.Unmarshal([]byte(state.json()), &decoded); err != nil {
		t.Fatalf("the state is no JSON: %v", err)
	}
	return decoded
}

// contract: platform.windows.document.state-follows-the-navigation-events
func TestTheStateOfARegionFollowsTheNavigationEvents(t *testing.T) {
	state := newDocumentState()
	first := stateOf(t, state)
	if first["navigations"] != 0.0 || first["loading"] != false || first["error"] != nil || first["link"] != "" ||
		!reflect.DeepEqual(first["scroll"], map[string]any{"x": 0.0, "y": 0.0}) {
		t.Fatalf("the first state %v", first)
	}
	if !state.started(7) {
		t.Fatal("a new navigation id started nothing")
	}
	if loading := stateOf(t, state); loading["navigations"] != 1.0 || loading["loading"] != true || loading["progress"] != 0.1 {
		t.Fatalf("the loading state %v", loading)
	}
	if state.started(7) {
		t.Fatal("a redirect started a navigation")
	}
	state.contentLoading()
	if progress := stateOf(t, state)["progress"]; progress != 0.5 {
		t.Fatalf("the progress after content loading is %v", progress)
	}
	state.source("https://example.com/")
	state.titled("Example")
	if !state.completed(7, true, 0) {
		t.Fatal("the completion of the last navigation changed nothing")
	}
	done := stateOf(t, state)
	if done["loading"] != false || done["progress"] != 1.0 || done["url"] != "https://example.com/" || done["title"] != "Example" ||
		done["error"] != nil || done["navigations"] != 1.0 {
		t.Fatalf("the completed state %v", done)
	}
	state.started(8)
	state.started(9)
	if state.completed(8, false, 14) {
		t.Fatal("the completion of an earlier navigation changed the state")
	}
	if waiting := stateOf(t, state); waiting["loading"] != true || waiting["navigations"] != 3.0 {
		t.Fatalf("the state after an earlier completion %v", waiting)
	}
	state.completed(9, false, 13)
	if failed := stateOf(t, state); failed["loading"] != false || failed["error"] != "navigation failed: web error status 13" {
		t.Fatalf("the failed state %v", failed)
	}
	state.started(10)
	if kept := stateOf(t, state)["error"]; kept != nil {
		t.Fatalf("a start kept the error %v", kept)
	}
}

// contract: platform.windows.document.history-is-kept-by-the-host
func TestTheHostKeepsTheHistoryOfARegion(t *testing.T) {
	state := newDocumentState()
	history := func() map[string]any { return stateOf(t, state)["history"].(map[string]any) }
	entry := func(url, title string) map[string]any { return map[string]any{"url": url, "title": title} }
	if first := history(); !reflect.DeepEqual(first, map[string]any{"entries": []any{}, "index": -1.0}) {
		t.Fatalf("the history before the first load %v", first)
	}
	state.history("https://a/", "A", false, false)
	state.history("https://b/", "B", true, false)
	state.history("https://c/", "C", true, false)
	want := map[string]any{"entries": []any{entry("https://a/", "A"), entry("https://b/", "B"), entry("https://c/", "C")}, "index": 2.0}
	if got := history(); !reflect.DeepEqual(got, want) {
		t.Fatalf("the history %v, want %v", got, want)
	}
	state.history("https://b/", "B", true, true)
	if index := history()["index"]; index != 1.0 || stateOf(t, state)["canGoForward"] != true {
		t.Fatalf("a step back is at %v", index)
	}
	state.history("https://c/", "C", true, false)
	if index := history()["index"]; index != 2.0 {
		t.Fatalf("a step forward is at %v", index)
	}
	state.history("https://c/", "C", true, false)
	if index := history()["index"]; index != 2.0 {
		t.Fatalf("the current address moved to %v", index)
	}
	state.history("https://b/", "B", true, true)
	state.history("https://d/", "D", true, false)
	want = map[string]any{"entries": []any{entry("https://a/", "A"), entry("https://b/", "B"), entry("https://d/", "D")}, "index": 2.0}
	if got := history(); !reflect.DeepEqual(got, want) {
		t.Fatalf("a new address gave %v, want %v", got, want)
	}
	state.titled("D2")
	if title := history()["entries"].([]any)[2].(map[string]any)["title"]; title != "D2" {
		t.Fatalf("the title of the current entry is %v", title)
	}
}

// contract: platform.windows.document.state-follows-the-navigation-events
func TestTheStateOfAFailedCreationHasAnEmptyHistoryAndItsError(t *testing.T) {
	var state map[string]any
	if err := json.Unmarshal([]byte(failedDocumentState("no runtime")), &state); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(state["history"], map[string]any{"entries": []any{}, "index": -1.0}) || state["error"] != "no runtime" ||
		state["navigations"] != 0.0 {
		t.Fatalf("the failed state %v", state)
	}
}

// inTheMiddle is a state with the history a, b, c at index 1, which can go back and forward, at the address b.
func inTheMiddle() *documentState {
	state := newDocumentState()
	state.history("https://a/", "A", false, false)
	state.history("https://b/", "B", true, false)
	state.history("https://c/", "C", true, false)
	state.history("https://b/", "B", true, true)
	state.source("https://b/")
	return state
}

// contract: platform.windows.document.go-runs-what-the-history-allows
func TestGoRunsWhatTheHistoryAllows(t *testing.T) {
	type want struct {
		step historyStep
		ok   bool
	}
	cases := []struct {
		name           string
		state          *documentState
		action, offset int
		want           want
	}{
		{"back without a history", newDocumentState(), 0, 0, want{}},
		{"forward without a history", newDocumentState(), 1, 0, want{}},
		{"reload without an address", newDocumentState(), 2, 0, want{}},
		{"stop", newDocumentState(), 3, 0, want{historyStep{kind: stepStop}, true}},
		{"entry without a history", newDocumentState(), 4, -1, want{}},
		{"back", inTheMiddle(), 0, 0, want{historyStep{kind: stepBack}, true}},
		{"forward", inTheMiddle(), 1, 0, want{historyStep{kind: stepForward}, true}},
		{"reload", inTheMiddle(), 2, 0, want{historyStep{kind: stepReload}, true}},
		{"entry before", inTheMiddle(), 4, -1, want{historyStep{kind: stepEntry, offset: -1}, true}},
		{"entry after", inTheMiddle(), 4, 1, want{historyStep{kind: stepEntry, offset: 1}, true}},
		{"entry past the end", inTheMiddle(), 4, 2, want{}},
		{"entry before the start", inTheMiddle(), 4, -2, want{}},
		{"the current entry", inTheMiddle(), 4, 0, want{}},
		{"an unknown action", inTheMiddle(), 5, 0, want{}},
	}
	for _, c := range cases {
		step, ok := c.state.step(c.action, c.offset)
		if (want{step, ok}) != c.want {
			t.Errorf("%s: step %+v %v, want %+v", c.name, step, ok, c.want)
		}
	}
	if script := (historyStep{kind: stepEntry, offset: -2}).script(); script != "history.go(-2)" {
		t.Errorf("the script of an entry is %q", script)
	}
}

// contract: platform.windows.document.interaction-state-is-the-host-history
func TestTheInteractionStateIsTheKeptHistory(t *testing.T) {
	if empty := newDocumentState().interactionState(); empty != "" {
		t.Fatalf("the interactionState before the first entry is %q", empty)
	}
	decoded, err := base64.StdEncoding.DecodeString(inTheMiddle().interactionState())
	if err != nil {
		t.Fatalf("the interactionState is not base64: %v", err)
	}
	var value map[string]any
	if err := json.Unmarshal(decoded, &value); err != nil {
		t.Fatalf("the interactionState is not JSON: %v", err)
	}
	entry := func(url, title string) map[string]any { return map[string]any{"url": url, "title": title} }
	want := map[string]any{"entries": []any{entry("https://a/", "A"), entry("https://b/", "B"), entry("https://c/", "C")}, "index": 1.0}
	if !reflect.DeepEqual(value, want) {
		t.Fatalf("the interactionState %v, want %v", value, want)
	}
}

// contract: platform.windows.document.restore-loads-the-host-history
func TestARestoreTakesTheKeptHistoryAndMovesByHostVisits(t *testing.T) {
	saved := inTheMiddle().interactionState()
	state := newDocumentState()
	if url, refusal := state.restore(saved); url != "https://b/" || refusal != "" {
		t.Fatalf("the restore gave %q %q", url, refusal)
	}
	restored := stateOf(t, state)
	if !reflect.DeepEqual(restored["history"], stateOf(t, inTheMiddle())["history"]) || restored["canGoBack"] != true ||
		restored["canGoForward"] != true {
		t.Fatalf("the restored state %v", restored)
	}
	if _, refusal := state.restore(saved); refusal != "the document region has already loaded a document" {
		t.Fatalf("a second restore gave %q", refusal)
	}
	state.history("https://b/", "B", false, false)
	if after := stateOf(t, state); after["history"].(map[string]any)["index"] != 1.0 || after["canGoBack"] != true ||
		after["canGoForward"] != true {
		t.Fatalf("the load of the restored entry gave %v", after)
	}
	state.source("https://b/")
	for _, c := range []struct {
		action, offset int
		want           historyStep
		ok             bool
	}{
		{0, 0, historyStep{kind: stepVisit, target: 0}, true},
		{1, 0, historyStep{kind: stepVisit, target: 2}, true},
		{4, 1, historyStep{kind: stepVisit, target: 2}, true},
		{4, -1, historyStep{kind: stepVisit, target: 0}, true},
		{4, 2, historyStep{}, false},
		{2, 0, historyStep{kind: stepReload}, true},
	} {
		if step, ok := state.step(c.action, c.offset); step != c.want || ok != c.ok {
			t.Errorf("action %d offset %d: step %+v %v, want %+v %v", c.action, c.offset, step, ok, c.want, c.ok)
		}
	}
	if url, ok := state.visit(0); url != "https://a/" || !ok {
		t.Fatalf("the visit of the first entry gave %q %v", url, ok)
	}
	if _, ok := state.visit(3); ok {
		t.Fatal("a visit outside the history")
	}
	state.history("https://a/", "A", true, false)
	visited := stateOf(t, state)
	history := visited["history"].(map[string]any)
	if history["index"] != 0.0 || len(history["entries"].([]any)) != 3 || visited["canGoBack"] != false ||
		visited["canGoForward"] != true {
		t.Fatalf("the visited state %v", visited)
	}
	state.history("https://d/", "D", true, false)
	entry := func(url, title string) map[string]any { return map[string]any{"url": url, "title": title} }
	want := map[string]any{"entries": []any{entry("https://a/", "A"), entry("https://d/", "D")}, "index": 1.0}
	if got := stateOf(t, state); !reflect.DeepEqual(got["history"], want) || got["canGoForward"] != false {
		t.Fatalf("a new address gave %v", got)
	}
}

// contract: platform.windows.document.restore-loads-the-host-history
func TestARestoreRefusesALoadedStateAndAHistoryItCannotLoad(t *testing.T) {
	loaded := newDocumentState()
	loaded.started(1)
	if _, refusal := loaded.restore(inTheMiddle().interactionState()); refusal != "the document region has already loaded a document" {
		t.Fatalf("a loaded state gave %q", refusal)
	}
	for _, text := range []string{"", "not base64!", "YQ", "YWJj\n", "YW Jj"} {
		if _, refusal := newDocumentState().restore(text); refusal != "the interactionState is not base64" {
			t.Errorf("%q gave %q", text, refusal)
		}
	}
	for _, value := range []string{
		`"not a history"`, `{"entries":[],"index":0}`, `{"entries":[{"url":"https://a/","title":"A"}],"index":1}`,
		`{"entries":[{"url":"https://a/","title":"A"}],"index":-1}`, `{"entries":[{"url":"https://a/","title":"A"}]}`,
		`{"entries":[{"url":"javascript:alert(1)","title":""}],"index":0}`, `{"entries":[{"title":"A"}],"index":0}`, `{`,
	} {
		state := newDocumentState()
		if _, refusal := state.restore(base64.StdEncoding.EncodeToString([]byte(value))); refusal != "the web view refused the interactionState" {
			t.Errorf("%s gave %q", value, refusal)
		}
		if history := stateOf(t, state)["history"]; !reflect.DeepEqual(history, map[string]any{"entries": []any{}, "index": -1.0}) {
			t.Errorf("%s changed the history to %v", value, history)
		}
	}
}

// contract: platform.windows.document.zoom-is-a-finite-positive-factor
func TestZoomIsAFinitePositiveFactor(t *testing.T) {
	if factor, ok := zoomFactor(1.5); !ok || factor != 1.5 {
		t.Fatalf("the factor 1.5 gave %v %v", factor, ok)
	}
	for _, refused := range []float64{0, -1, math.NaN(), math.Inf(1)} {
		if _, ok := zoomFactor(refused); ok {
			t.Errorf("the factor %v was taken", refused)
		}
	}
}
