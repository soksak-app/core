package workbench_test

import (
	"context"
	"encoding/json"
	"os"
	"reflect"
	"strings"
	"testing"

	workbench "github.com/soksak-app/core/packages/workbench-mygo/src"
)

// dataFileCase is the shared case of the data files (docs/spec/cases/page-wire/view-calls-data-file.json,
// docs/spec/native-surfaces.md#data-files), which each workbench replays: the page and the two native workbenches answer the same view
// calls with the same host calls and the same replies.
type dataFileCase struct {
	Steps []struct {
		Call *struct {
			Name    string         `json:"name"`
			Payload map[string]any `json:"payload"`
		} `json:"call"`
		Reply *struct {
			Result any    `json:"result"`
			Error  string `json:"error"`
		} `json:"reply"`
		Notice *struct {
			Event   string         `json:"event"`
			Payload map[string]any `json:"payload"`
		} `json:"notice"`
	} `json:"steps"`
}

// dataFileCall is one view call of the case: the host calls that it makes with their answers, and the reply of the view.
type dataFileCall struct {
	notice  map[string]any
	calls   []map[string]any
	names   []string
	answers []dataFileAnswer
	reply   map[string]any
}

type dataFileAnswer struct {
	result any
	err    string
}

// dataFileCalls reads the view calls of the shared case name, with the surface and the plugin of the case, which the replay replaces by the
// surface and the plugin of the view.
func dataFileCalls(t *testing.T, name string) (string, string, []dataFileCall) {
	t.Helper()
	text, err := os.ReadFile("../../../docs/spec/cases/page-wire/" + name + ".json")
	if err != nil {
		t.Fatal(err)
	}
	var shared dataFileCase
	if err := json.Unmarshal(text, &shared); err != nil {
		t.Fatal(err)
	}
	surface, plugin := "", ""
	var calls []dataFileCall
	for i, step := range shared.Steps {
		switch {
		case step.Notice != nil && step.Notice.Event == "view-call":
			surface, _ = step.Notice.Payload["surface"].(string)
			plugin, _ = step.Notice.Payload["plugin"].(string)
			calls = append(calls, dataFileCall{notice: step.Notice.Payload})
		case step.Call != nil && len(calls) > 0 && calls[len(calls)-1].reply == nil:
			current := &calls[len(calls)-1]
			if step.Call.Name == "viewReply" {
				current.reply = step.Call.Payload
				continue
			}
			answer := shared.Steps[i+1].Reply
			if answer == nil {
				t.Fatalf("the host call %s of the case has no answer", step.Call.Name)
			}
			current.names = append(current.names, step.Call.Name)
			current.calls = append(current.calls, step.Call.Payload)
			current.answers = append(current.answers, dataFileAnswer{answer.Result, answer.Error})
		}
	}
	if surface == "" || len(calls) == 0 {
		t.Fatal("the case has no view call")
	}
	return surface, plugin, calls
}

// dataFileHostError is the refusal of a host call, whose text the reply of the view carries.
type dataFileHostError string

func (e dataFileHostError) Error() string { return string(e) }

// tabFilesDocument is installedDocument whose plugin textprobe declares surface.unload, so its view keeps tab files
// (docs/spec/native-surfaces.md#data-files).
func tabFilesDocument() string {
	return strings.Replace(installedDocument, `"surface": {"menu"`, `"surface": {"unload": {"format": 1, "maxBytes": 1024}, "menu"`, 1)
}

// Each view call of the shared case of the data files reaches the host as its host call with the surface of the view, and the view gets
// the answer of the host, or the refusal of the workbench before any host call (docs/spec/native-surfaces.md#data-files).
func TestEachSharedDataFileCallReachesTheHost(t *testing.T) {
	replayDataFileCase(t, "view-calls-data-file", installedDocument)
}

// A view of a plugin that declares surface.unload reaches the tab files of its surface with tab true, as the page does.
func TestEachSharedTabFileCallReachesTheHost(t *testing.T) {
	replayDataFileCase(t, "view-calls-data-file-tab", tabFilesDocument())
}

// A view of a plugin that declares no surface.unload keeps no tab files, as the page refuses them.
func TestASharedTabFileCallOfAPluginWithoutTabStateIsRefused(t *testing.T) {
	replayDataFileCase(t, "view-calls-data-file-tab-refused", installedDocument)
}

// replayDataFileCase replays the view calls of the shared case name on the view of textprobe in a shell with the plugins of document.
func replayDataFileCase(t *testing.T, name, document string) {
	t.Helper()
	caseSurface, casePlugin, calls := dataFileCalls(t, name)
	type received struct {
		name    string
		payload map[string]any
	}
	var got []received
	var answers []dataFileAnswer
	host := func(name string) workbench.HostCall {
		return func(_ context.Context, argument json.RawMessage) (any, error) {
			var payload map[string]any
			if err := json.Unmarshal(argument, &payload); err != nil {
				return nil, err
			}
			got = append(got, received{name, payload})
			if len(answers) == 0 {
				return nil, dataFileHostError("the case has no answer for " + name)
			}
			answer := answers[0]
			answers = answers[1:]
			if answer.err != "" {
				return nil, dataFileHostError(answer.err)
			}
			return answer.result, nil
		}
	}
	stored := &surfaceHost{window: workbench.WindowView{Visible: true, Scale: 2, Width: 1200, Height: 800}}
	stored.extra = map[string]workbench.HostCall{
		"dataFileAppend": host("dataFileAppend"),
		"dataFileRead":   host("dataFileRead"),
		"dataFileRemove": host("dataFileRemove"),
	}
	f := surfaceShellOn(t, document, stored)
	f.followCalls()
	f.settle()
	surface := pluginSurface(t, stored, "textprobe")
	swap := func(payload map[string]any) map[string]any {
		out := map[string]any{}
		for key, value := range payload {
			if value == caseSurface {
				value = surface
			}
			out[key] = value
		}
		return out
	}
	for _, call := range calls {
		command, _ := call.notice["command"].(string)
		id := call.notice["id"]
		got = nil
		answers = append([]dataFileAnswer(nil), call.answers...)
		before := len(stored.replies)
		f.shell.Event("view-call", []any{map[string]any{"surface": surface, "plugin": "textprobe", "generation": 1, "id": id, "command": command, "params": call.notice["params"]}})
		f.settle()
		if len(got) != len(call.calls) {
			t.Fatalf("call %v %s made the host calls %v, want %v %v", id, command, got, call.names, call.calls)
		}
		for i, want := range call.calls {
			if got[i].name != call.names[i] || !reflect.DeepEqual(got[i].payload, swap(want)) {
				t.Fatalf("call %v %s made %s %v, want %s %v", id, command, got[i].name, got[i].payload, call.names[i], swap(want))
			}
		}
		if len(stored.replies) != before+1 {
			t.Fatalf("call %v %s has %d replies", id, command, len(stored.replies)-before)
		}
		reply := stored.replies[len(stored.replies)-1]
		if reply["surface"] != surface || reply["generation"] != float64(1) || reply["id"] != id {
			t.Fatalf("call %v %s replied %v", id, command, reply)
		}
		want := call.reply
		if wantError, ok := want["error"].(map[string]any); ok {
			gotError, _ := reply["error"].(map[string]any)
			message, _ := wantError["message"].(string)
			message = strings.ReplaceAll(message, "plugin "+casePlugin+" ", "plugin textprobe ")
			if gotError["message"] != message || gotError["code"] != wantError["code"] {
				t.Fatalf("call %v %s replied the error %v, want %v", id, command, reply["error"], wantError)
			}
			continue
		}
		if reply["error"] != nil || !reflect.DeepEqual(reply["result"], want["result"]) {
			t.Fatalf("call %v %s replied %v %v, want %v", id, command, reply["result"], reply["error"], want["result"])
		}
	}
}
