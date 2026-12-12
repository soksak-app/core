package tests

// Replays every case of the plugin UI protocol table (docs/spec/cases/plugin-ui-protocol.json) through the UI
// protocol reader of sok, and compares its vocabulary and caps with docs/spec/plugin-ui.json.

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"runtime"
	"testing"

	"github.com/soksak-app/core/packages/sok/go/src"
)

type uiProtocolCase struct {
	Name     string          `json:"name"`
	Before   json.RawMessage `json:"before"`
	Command  string          `json:"command"`
	Params   json.RawMessage `json:"params"`
	MaxBytes int             `json:"maxBytes"`
	Reply    *struct {
		Outcome string `json:"outcome"`
		Current int64  `json:"current"`
	} `json:"reply"`
	After   json.RawMessage `json:"after"`
	Refusal *struct {
		Reason string `json:"reason"`
		Text   string `json:"text"`
	} `json:"refusal"`
}

type uiProtocolCases struct {
	Caps struct {
		Nodes      int `json:"nodes"`
		StateBytes int `json:"stateBytes"`
		PatchOps   int `json:"patchOps"`
		WindowRows int `json:"windowRows"`
	} `json:"caps"`
	Cases []uiProtocolCase `json:"cases"`
}

func readSpecFile(t *testing.T, parts ...string) []byte {
	t.Helper()
	_, here, _, _ := runtime.Caller(0)
	path := filepath.Join(append([]string{filepath.Dir(here), "..", "..", "..", "..", "docs", "spec"}, parts...)...)
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return data
}

func decodeAny(t *testing.T, data []byte) any {
	t.Helper()
	var value any
	if err := json.Unmarshal(data, &value); err != nil {
		t.Fatal(err)
	}
	return value
}

// surfaceOf builds a surface state from its JSON form {revision, state, lists, inert}.
func surfaceOf(t *testing.T, data []byte) *sok.UISurface {
	t.Helper()
	object := decodeAny(t, data).(map[string]any)
	surface := sok.NewUISurface()
	surface.Revision = int64(object["revision"].(float64))
	surface.State = object["state"].(map[string]any)
	surface.Inert = object["inert"].(bool)
	for name, raw := range object["lists"].(map[string]any) {
		window := raw.(map[string]any)
		held := &sok.UIWindow{Length: int(window["length"].(float64)), From: int(window["from"].(float64)), Rows: []sok.UIRow{}}
		for _, row := range window["rows"].([]any) {
			r := row.(map[string]any)
			held.Rows = append(held.Rows, sok.UIRow{Key: r["key"].(string), Value: r["value"]})
		}
		surface.Lists[name] = held
	}
	return surface
}

// genericOf converts a surface state back to its JSON form with float64 numbers.
func genericOf(surface *sok.UISurface) any {
	lists := map[string]any{}
	for name, window := range surface.Lists {
		rows := []any{}
		for _, row := range window.Rows {
			rows = append(rows, map[string]any{"key": row.Key, "value": row.Value})
		}
		lists[name] = map[string]any{"length": float64(window.Length), "from": float64(window.From), "rows": rows}
	}
	state := surface.State
	if state == nil {
		state = map[string]any{}
	}
	return map[string]any{"revision": float64(surface.Revision), "state": state, "lists": lists, "inert": surface.Inert}
}

func sameSurface(t *testing.T, name, moment string, surface *sok.UISurface, want []byte) {
	t.Helper()
	got := genericOf(surface)
	expected := decodeAny(t, want)
	if !reflect.DeepEqual(got, expected) {
		g, _ := json.Marshal(got)
		t.Errorf("%s: surface %s is %s, want %s", name, moment, g, want)
	}
}

// contract: sok.ui-protocol.replays-the-cases
func TestUIProtocolReadsTheCaseTable(t *testing.T) {
	var table uiProtocolCases
	if err := json.Unmarshal(readSpecFile(t, "cases", "plugin-ui-protocol.json"), &table); err != nil {
		t.Fatal(err)
	}
	if len(table.Cases) == 0 {
		t.Fatal("the plugin UI protocol case table holds no case")
	}
	caps := sok.UICaps{Nodes: table.Caps.Nodes, StateBytes: table.Caps.StateBytes, PatchOps: table.Caps.PatchOps, WindowRows: table.Caps.WindowRows}
	for _, c := range table.Cases {
		surface := surfaceOf(t, c.Before)
		params := decodeAny(t, c.Params)
		reply, undo, err := sok.ApplyUIMessage(surface, c.Command, params, caps, c.MaxBytes)
		if c.Refusal != nil {
			refusal, ok := err.(*sok.UIRefusal)
			if !ok {
				t.Errorf("%s: got %+v, %v, want the refusal %s", c.Name, reply, err, c.Refusal.Text)
				continue
			}
			if refusal.Reason != c.Refusal.Reason || refusal.Text != c.Refusal.Text || refusal.Error() != c.Refusal.Text {
				t.Errorf("%s: refusal %s %q, want %s %q", c.Name, refusal.Reason, refusal.Text, c.Refusal.Reason, c.Refusal.Text)
			}
			sameSurface(t, c.Name, "after the refusal", surface, c.Before)
			continue
		}
		if err != nil {
			t.Errorf("%s: refused %v", c.Name, err)
			continue
		}
		if c.Reply == nil || reply.Outcome != c.Reply.Outcome || reply.Current != c.Reply.Current {
			t.Errorf("%s: reply %+v, want %+v", c.Name, reply, c.Reply)
		}
		sameSurface(t, c.Name, "after the message", surface, c.After)
		undo()
		sameSurface(t, c.Name, "after undo", surface, c.Before)
	}
}

// contract: sok.ui-protocol.holds-the-values-of-the-spec
func TestUIProtocolHoldsTheValuesOfThePluginUISpec(t *testing.T) {
	var values struct {
		Vocabulary string `json:"vocabulary"`
		Caps       struct {
			Nodes      int `json:"nodes"`
			StateBytes int `json:"stateBytes"`
			PatchOps   int `json:"patchOps"`
			WindowRows int `json:"windowRows"`
		} `json:"caps"`
	}
	if err := json.Unmarshal(readSpecFile(t, "plugin-ui.json"), &values); err != nil {
		t.Fatal(err)
	}
	if values.Vocabulary != sok.UIVocabulary {
		t.Errorf("vocabulary %q, want %q", sok.UIVocabulary, values.Vocabulary)
	}
	want := sok.UICaps{Nodes: values.Caps.Nodes, StateBytes: values.Caps.StateBytes, PatchOps: values.Caps.PatchOps, WindowRows: values.Caps.WindowRows}
	if sok.DefaultUICaps != want {
		t.Errorf("caps %+v, want %+v", sok.DefaultUICaps, want)
	}
}
