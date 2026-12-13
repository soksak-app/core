package workbench

import (
	"encoding/json"
	"maps"
	"os"
	"reflect"
	"strings"
	"testing"

	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The mygo replay of the shared cases of the events of a spec surface (docs/spec/cases/spec-events.json, F2190): a press reads the drafts
// that its params name at the press, the drawn tree holds none of them, and a select gives its value under its valueName.

type specEventCases struct {
	Cases []struct {
		Name   string          `json:"name"`
		Spec   json.RawMessage `json:"spec"`
		State  json.RawMessage `json:"state"`
		Drafts []struct{ Name, Item, Value string }
		Event  struct {
			Name, Item, Event string
			Value             *string
		} `json:"event"`
		Call struct {
			Command string         `json:"command"`
			Params  map[string]any `json:"params"`
		} `json:"call"`
	} `json:"cases"`
	Refusals []struct {
		Name  string          `json:"name"`
		Spec  json.RawMessage `json:"spec"`
		Error string          `json:"error"`
	} `json:"refusals"`
	Fields []struct {
		Name  string          `json:"name"`
		Spec  json.RawMessage `json:"spec"`
		Steps []struct {
			State  json.RawMessage `json:"state"`
			Type   *string         `json:"type"`
			Commit string          `json:"commit"`
			Call   map[string]any  `json:"call"`
			Text   string          `json:"text"`
		} `json:"steps"`
	} `json:"fields"`
}

func specEventsOf(nodes []SpecDrawn) []map[string]SpecCall {
	var events []map[string]SpecCall
	for _, node := range nodes {
		events = append(append(events, node.Events), specEventsOf(node.Children)...)
	}
	return events
}

func TestSpecEventsCases(t *testing.T) {
	data, err := os.ReadFile("../../../docs/spec/cases/spec-events.json")
	if err != nil {
		t.Fatal(err)
	}
	var file specEventCases
	if err := json.Unmarshal(data, &file); err != nil {
		t.Fatal(err)
	}
	for _, each := range file.Cases {
		t.Run(each.Name, func(t *testing.T) {
			surface, err := NewSpecSurface("probe", "tab-1", each.Spec, sok.DefaultUICaps)
			if err != nil {
				t.Fatal(err)
			}
			state, err := json.Marshal(map[string]any{"surface": "tab-1", "revision": 1, "state": each.State, "lists": map[string]any{}})
			if err != nil {
				t.Fatal(err)
			}
			surface.Offer("ui.state", state, func(_ SpecReply, err error) {
				if err != nil {
					t.Error(err)
				}
			})
			surface.Frame()
			for _, draft := range each.Drafts {
				surface.SetDraft(draft.Name, draft.Item, draft.Value)
			}
			held, err := json.Marshal(specEventsOf(surface.Tree()))
			if err != nil {
				t.Fatal(err)
			}
			for _, draft := range each.Drafts {
				if strings.Contains(string(held), draft.Value) {
					t.Errorf("the tree holds the draft %s", draft.Value)
				}
			}
			call, ok := surface.Press(each.Event.Name, each.Event.Item, each.Event.Event)
			if !ok {
				t.Fatal("the event runs nothing")
			}
			params := map[string]any{}
			maps.Copy(params, call.Params)
			if each.Event.Value != nil {
				// The drawn part of a select gives its params at the press, which stand over those of the slot (specPress).
				maps.Copy(params, specSelect(*surface.drawnOf(each.Event.Name, each.Event.Item))(*each.Event.Value))
			}
			if call.Command != each.Call.Command || !reflect.DeepEqual(params, each.Call.Params) {
				t.Errorf("the event runs %s %v, want %s %v", call.Command, params, each.Call.Command, each.Call.Params)
			}
		})
	}
	for _, each := range file.Refusals {
		t.Run(each.Name, func(t *testing.T) {
			if _, err := NewSpecSurface("probe", "tab-1", each.Spec, sok.DefaultUICaps); err == nil || err.Error() != each.Error {
				t.Errorf("the spec is refused with %v, want %s", err, each.Error)
			}
		})
	}
	for _, each := range file.Fields {
		t.Run(each.Name, func(t *testing.T) {
			surface, err := NewSpecSurface("probe", "tab-1", each.Spec, sok.DefaultUICaps)
			if err != nil {
				t.Fatal(err)
			}
			expose := surface.spec.Expose
			revision := 0
			for i, step := range each.Steps {
				if step.State != nil {
					revision++
					state, err := json.Marshal(map[string]any{"surface": "tab-1", "revision": revision, "state": step.State, "lists": map[string]any{}})
					if err != nil {
						t.Fatal(err)
					}
					surface.Offer("ui.state", state, func(_ SpecReply, err error) {
						if err != nil {
							t.Errorf("step %d: %v", i, err)
						}
					})
					surface.Frame()
				}
				if step.Type != nil {
					surface.SetDraft(expose, "", *step.Type)
				}
				if step.Commit != "" {
					call, ok := surface.Commit(expose, "", step.Commit, false)
					if ok != (step.Call != nil) || ok && !reflect.DeepEqual(call.Params, step.Call) {
						t.Errorf("step %d commits %v (%v), want %v", i, call.Params, ok, step.Call)
					}
					if ok && step.Commit == "enter" {
						surface.Committed(expose, "")
					}
				}
				if got := surface.Tree()[0].Draft; got != step.Text {
					t.Errorf("step %d shows %q, want %q", i, got, step.Text)
				}
			}
		})
	}
}
