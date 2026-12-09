//go:build windows

package windows

import (
	"encoding/json"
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
