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
